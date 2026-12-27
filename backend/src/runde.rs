//! Das Quiz: Der Server wählt die Fragen, wertet jede Antwort aus und hebt alles auf. Lösungen verlassen ihn erst nach der Antwort.
use crate::auth::{Admin, Nutzer};
use crate::db::{als_json, aus_json, heute, jetzt};
use crate::{Fehler, Mitte, R, api, ki, lernen, stand};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::lernpfad::FrageRef;
use gemeinsam::*;
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet};

/// So viele freie Antworten liest die KI je Mitschüler in 24 Stunden, sonst verbraucht eine Person das Kontingent aller.
const FREIE_ANTWORTEN: usize = 60;
/// So viele Fragen hebt der Vorrat je Kapitel höchstens auf.
const VORRAT: i64 = 60;
/// So viele Quizrunden bleiben je Person.
const RUNDEN: i64 = 200;

fn wuerfel() -> Wuerfel { Wuerfel(rand::random()) }

/// Fremdsprachen: Da zählt jeder Buchstabe.
pub fn streng(m: &Mitte, zettel: i64) -> R<bool> { Ok(m.db.eins("SELECT fach FROM lernzettel WHERE id = ?", [zettel], |r| r.get::<_, String>(0))?.is_some_and(|f| ki::sprache(&f))) }

struct Moeglich { frage: RundenFrage, schluessel: String }

/// Unter diesem Namen merkt sich die App Antworten zu einer Aufgabe.
pub fn schluessel(f: &RundenFrage) -> String { match (f.quelle, f.vorrat) { _ if !f.schluessel.is_empty() => f.schluessel.clone(), (Some(q), _) => format!("f{}-{}", q.zettel, q.frage), (_, Some(v)) => format!("v{v}"), _ => String::new() } }

/// Die Aufgabe hinter `f{Kapitel}-{Frage}`, `v{Nummer}` oder `m{Kapitel}-…` (aus einer Darstellung), wie sie jetzt ist. Leer, wenn es sie nicht mehr gibt.
pub fn aufgabe_zu(m: &Mitte, schluessel: &str) -> R<Option<RundenFrage>> {
    let kapitel = |id: i64| m.db.eins("SELECT ganz, thema, inhalt FROM zettel WHERE id = ?", [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, aus_json::<Inhalt>(&r.get::<_, String>(2)?))));
    let (id, mut frage) = if let Some((k, f)) = schluessel.strip_prefix('f').and_then(|r| r.split_once('-')).and_then(|(k, f)| Some((k.parse::<i64>().ok()?, f.parse::<u32>().ok()?))) {
        let Some(f) = kapitel(k)?.and_then(|(.., i)| i.fragen.into_iter().find(|x| x.id == f)) else { return Ok(None) };
        (k, RundenFrage { aufgabe: aus_frage(&f), quelle: Some(FrageRef { zettel: k, frage: f.id }), ..Default::default() })
    } else if let Some(v) = schluessel.strip_prefix('v').and_then(|v| v.parse::<i64>().ok()) {
        let Some((k, a)) = m.db.eins("SELECT kapitel, aufgabe FROM quizfragen WHERE id = ?", [v], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? else { return Ok(None) };
        (k, RundenFrage { aufgabe: aus_json(&a), vorrat: Some(v), ..Default::default() })
    } else if let Some(k) = schluessel.strip_prefix('m').and_then(|r| r.split_once('-')?.0.parse::<i64>().ok()) {
        let Some((.., a)) = kapitel(k)?.and_then(|(.., i)| i.musteraufgaben(k).into_iter().find(|x| x.0 == schluessel)) else { return Ok(None) };
        (k, RundenFrage { aufgabe: a, schluessel: schluessel.into(), ..Default::default() })
    } else { return Ok(None) };
    let Some((ganz, thema, _)) = kapitel(id)? else { return Ok(None) };
    (frage.aufgabe.kapitel, frage.aufgabe.thema, frage.zettel) = (id, thema, ganz);
    Ok(Some(frage))
}

/// Übt eine einzelne Darstellung, ganz ohne KI.
pub async fn aus_darstellung(State(m): State<Mitte>, n: Nutzer, Path((id, nr)): Path<(i64, usize)>) -> R<Json<Runde>> {
    let (ganz, thema, inhalt) = m.db.eins("SELECT ganz, thema, inhalt FROM zettel WHERE id = ?", [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, aus_json::<Inhalt>(&r.get::<_, String>(2)?))))?.ok_or_else(Fehler::fehlt)?;
    let z = api::zettel_kurz(&m, &n, ganz)?;
    let d = inhalt.muster.get(nr).filter(|_| z.lesen && z.quiz).ok_or_else(Fehler::fehlt)?;
    let mut w = wuerfel();
    let mut fragen: Vec<RundenFrage> = gemeinsam::musteruebung::aus_muster(d).into_iter().map(|(name, mut aufgabe)| {
        (aufgabe.kapitel, aufgabe.thema) = (id, thema.clone());
        aufgabe.mische(&mut w);
        RundenFrage { aufgabe, zettel: ganz, schluessel: format!("m{id}-{name}"), ..Default::default() }
    }).collect();
    if fragen.is_empty() { return Err(Fehler::eingabe("Hier gibt es gerade nichts zu üben.")); }
    w.mische(&mut fragen);
    aus_fragen(&m, &n, if d.titel.is_empty() { &thema } else { &d.titel }, fragen)
}

/// Eine Runde aus genau diesen Fragen.
pub fn aus_fragen(m: &Mitte, n: &Nutzer, titel: &str, fragen: Vec<RundenFrage>) -> R<Json<Runde>> {
    let zettel: Vec<i64> = fragen.iter().map(|f| f.zettel).collect::<BTreeSet<_>>().into_iter().collect();
    let mut r = Runde { id: 0, titel: titel.into(), zettel, stufe: 1, anzahl: fragen.len() as u32, fragen, fertig: false, am: jetzt(), auswertung: None };
    r.id = speichere(m, n, &r, &[])?;
    lernen::benutzt(m, n.0.id, &r.zettel)?;
    Ok(Json(fuer_person(m, n, r)?))
}

/// Alle Fragen zu den gewählten Themen: die aus dem Lernzettel, der Vorrat mit den anderen Aufgabenarten und die aus den Darstellungen.
fn moegliche(m: &Mitte, zettel: &[i64], nur: &[i64]) -> R<Vec<Moeglich>> {
    let mut aus = vec![];
    for z in zettel {
        for k in api::kapitel(m, *z)? {
            if !nur.is_empty() && !nur.contains(&k.id) { continue; }
            let mut neu = |mut aufgabe: Aufgabe, quelle, vorrat, name: String| {
                (aufgabe.kapitel, aufgabe.thema) = (k.id, k.thema.clone());
                if aufgabe.brauchbar() { let frage = RundenFrage { aufgabe, zettel: *z, quelle, vorrat, schluessel: name, ..Default::default() }; aus.push(Moeglich { schluessel: schluessel(&frage), frage }); }
            };
            for f in k.inhalt.fragen.iter().filter(|f| f.brauchbar()) { neu(aus_frage(f), Some(FrageRef { zettel: k.id, frage: f.id }), None, String::new()); }
            for (id, a) in m.db.alle("SELECT id, aufgabe FROM quizfragen WHERE kapitel = ? ORDER BY id", [k.id], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))? { neu(aus_json(&a), None, Some(id), String::new()); }
            for (name, _, a) in k.inhalt.musteraufgaben(k.id) { neu(a, None, None, name); }
        }
    }
    Ok(aus)
}

/// Hängt die nächste Frage an, passend zu Stufe, Schwächen und dem, was schon dran war.
fn haenge_an(r: &mut Runde, da: &[Moeglich], gesehen: &BTreeMap<String, (i64, f64)>, koennen: &BTreeMap<i64, u8>, w: &mut Wuerfel) -> bool {
    let anfang = if r.stufe > 0 { r.stufe } else { let k: Vec<u32> = da.iter().filter_map(|x| koennen.get(&x.frage.aufgabe.kapitel)).map(|k| u32::from(*k)).collect(); match k.iter().sum::<u32>().checked_div(k.len() as u32) { Some(..50) => 1, Some(85..) => 3, _ => 2 } };
    // Was die KI noch liest, zählt für die Stufe nicht mit.
    let bisher: Vec<(u8, f64)> = r.fragen.iter().filter_map(|f| Some((f.aufgabe.stufe, f.punkte? / f64::from(f.aufgabe.punkte.max(1))))).collect();
    let stufe = if r.stufe > 0 { r.stufe } else { naechste_stufe(anfang, &bisher) };
    let kandidaten: Vec<Kandidat> = da.iter().map(|x| Kandidat { kapitel: x.frage.aufgabe.kapitel, stufe: x.frage.aufgabe.stufe, art: x.frage.aufgabe.art(), gesehen: gesehen.get(&x.schluessel).copied() }).collect();
    let schon: Vec<usize> = r.fragen.iter().filter_map(|f| { let s = schluessel(f); da.iter().position(|x| x.schluessel == s) }).collect();
    let Some(i) = waehle(&kandidaten, stufe, koennen, &schon, w) else { return false };
    let mut f = da[i].frage.clone();
    f.aufgabe.mische(w);
    r.fragen.push(f);
    true
}

/// Was die Person wann zuletzt wie beantwortet hat.
fn gesehen(m: &Mitte, nutzer: i64) -> R<BTreeMap<String, (i64, f64)>> {
    Ok(m.db.alle("SELECT frage, am, anteil FROM leistungen WHERE nutzer = ? AND quelle != 'probe' ORDER BY id", [nutzer], |r| Ok((r.get(0)?, ((jetzt() - r.get::<_, i64>(1)?) / 86400, r.get(2)?))))?.into_iter().collect())
}

/// Bestellt neue Fragen, wenn der Vorrat eines Kapitels für diese Person zur Neige geht. Höchstens einmal am Tag je Kapitel.
fn fuelle_vorrat(m: &Mitte, da: &[Moeglich], gesehen: &BTreeMap<String, (i64, f64)>) -> R<()> {
    for k in da.iter().map(|x| x.frage.aufgabe.kapitel).collect::<BTreeSet<_>>() {
        let frisch = da.iter().filter(|x| x.frage.aufgabe.kapitel == k && x.frage.vorrat.is_some() && !gesehen.contains_key(&x.schluessel)).count();
        if frisch >= 6 || m.db.zahl("SELECT count(*) FROM quizfragen WHERE kapitel = ?", [k])? >= VORRAT { continue; }
        // Fertige Aufträge bleiben einen Tag stehen, so lange kommt kein neuer.
        if m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'quizfragen' AND ziel = ?", [k])? == 0 { ki::beauftrage(m, "quizfragen", None, k)?; }
    }
    Ok(())
}

fn zeile(r: &rusqlite::Row) -> rusqlite::Result<Runde> {
    Ok(Runde { id: r.get(0)?, titel: r.get(1)?, zettel: aus_json(&r.get::<_, String>(2)?), stufe: r.get(3)?, anzahl: r.get(4)?, fragen: aus_json(&r.get::<_, String>(5)?), fertig: r.get(6)?, am: r.get(7)?, auswertung: None })
}
const RUNDE: &str = "SELECT id, titel, zettel, stufe, anzahl, fragen, fertig, am FROM runden";

/// Rechnet zusammen, was bewertet ist.
fn werte_aus(r: &Runde) -> QuizAuswertung {
    let fertig: Vec<(&RundenFrage, f64)> = r.fragen.iter().filter_map(|f| Some((f, f.punkte?))).collect();
    let (punkte, moeglich) = (fertig.iter().map(|x| x.1).sum(), fertig.iter().map(|x| x.0.aufgabe.punkte).sum::<u32>());
    let mut themen = Vec::<ThemaErgebnis>::new();
    for (f, p) in &fertig {
        let a = &f.aufgabe;
        match themen.iter_mut().find(|t| t.kapitel == a.kapitel) { Some(t) => { t.punkte += p; t.moeglich += a.punkte; } None => themen.push(ThemaErgebnis { kapitel: a.kapitel, zettel: f.zettel, thema: a.thema.clone(), punkte: *p, moeglich: a.punkte }) }
    }
    let arten = AufgabenArt::ALLE.into_iter().filter_map(|art| {
        let da: Vec<_> = fertig.iter().filter(|x| x.0.aufgabe.art() == art).collect();
        (!da.is_empty()).then(|| ArtStand { art, koennen: prozent(da.iter().map(|x| x.1).sum(), da.iter().map(|x| f64::from(x.0.aufgabe.punkte)).sum()), zahl: da.len() as u32 })
    }).collect();
    let richtig = fertig.iter().filter(|(f, p)| *p >= f64::from(f.aufgabe.punkte)).count() as u32;
    QuizAuswertung { punkte, moeglich, prozent: prozent(punkte, f64::from(moeglich)), richtig, falsch: fertig.len() as u32 - richtig, themen, arten, rat: vec![] }
}

/// So, wie die Person die Runde sehen darf.
fn fuer_person(m: &Mitte, n: &Nutzer, mut r: Runde) -> R<Runde> {
    if r.fertig { let mut a = werte_aus(&r); a.rat = stand::rat_zu(m, n, &a.themen)?; r.auswertung = Some(a); }
    for f in &mut r.fragen { if f.stand == FragenStand::Offen { f.aufgabe.ohne_loesung(); } }
    Ok(r)
}

pub fn letzte(m: &Mitte, n: &Nutzer, zahl: i64) -> R<Vec<Runde>> {
    Ok(m.db.alle(&format!("{RUNDE} WHERE nutzer = ? ORDER BY id DESC LIMIT ?"), [n.0.id, zahl], zeile)?.into_iter().map(|mut r| { if r.fertig { r.auswertung = Some(werte_aus(&r)); } r }).collect())
}

/// Das Quiz gehört der Person, und sie darf noch mit den Lernzetteln üben.
pub fn meine(m: &Mitte, n: &Nutzer, id: i64) -> R<Runde> {
    let r = m.db.eins(&format!("{RUNDE} WHERE id = ? AND nutzer = ?"), [id, n.0.id], zeile)?.ok_or_else(Fehler::fehlt)?;
    for z in &r.zettel { if !api::zettel_kurz(m, n, *z)?.quiz { return Err(Fehler::fehlt()); } }
    Ok(r)
}

/// Ändert eine Runde in einem Zug, damit zwei Antworten zugleich sich nicht überschreiben.
fn aendere<T>(m: &Mitte, id: i64, tu: impl FnOnce(&mut Runde) -> R<T>) -> R<T> {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    let mut r = t.query_row(&format!("{RUNDE} WHERE id = ?"), [id], zeile).map_err(|_| Fehler::fehlt())?;
    let aus = tu(&mut r)?;
    t.execute("UPDATE runden SET fragen = ?, fertig = ? WHERE id = ?", params![als_json(&r.fragen), r.fertig, id])?;
    t.commit()?;
    Ok(aus)
}

fn titel_von(z: &[ZettelKurz], kapitel: &[i64], da: &[Moeglich]) -> String {
    let thema = if let [k] = kapitel { da.iter().find(|x| x.frage.aufgabe.kapitel == *k).map(|x| x.frage.aufgabe.thema.clone()) } else { None };
    thema.unwrap_or_else(|| match z { [a] => a.titel.clone(), [a, b] => format!("{} und {}", a.titel, b.titel), [a, r @ ..] => format!("{} und {} weitere", a.titel, r.len()), [] => String::new() })
}

fn speichere(m: &Mitte, n: &Nutzer, r: &Runde, kapitel: &[i64]) -> R<i64> {
    let id = m.db.neu("INSERT INTO runden (nutzer, titel, zettel, kapitel, stufe, anzahl, fragen, am) VALUES (?, ?, ?, ?, ?, ?, ?, ?)", params![n.0.id, r.titel, als_json(&r.zettel), als_json(&kapitel), r.stufe, r.anzahl, als_json(&r.fragen), jetzt()])?;
    // Ein liegen gebliebenes Quiz macht dem neuen Platz.
    m.db.tu("DELETE FROM runden WHERE nutzer = ?1 AND id != ?2 AND (NOT fertig OR id NOT IN (SELECT id FROM runden WHERE nutzer = ?1 ORDER BY id DESC LIMIT ?3))", params![n.0.id, id, RUNDEN])?;
    Ok(id)
}

pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(w): Json<NeueRunde>) -> R<Json<Runde>> {
    if w.stufe > 3 || !(1..=30).contains(&w.anzahl) || w.zettel.is_empty() || w.zettel.len() > 20 || w.kapitel.len() > 60 { return Err(Fehler::eingabe("Wähle 1 bis 20 Lernzettel und höchstens 30 Fragen.")); }
    let mut z = vec![];
    for id in w.zettel.iter().collect::<BTreeSet<_>>() { let k = api::zettel_kurz(&m, &n, *id)?; if !k.quiz { return Err(Fehler::fehlt()); } z.push(k); }
    let ids: Vec<i64> = z.iter().map(|z| z.id).collect();
    let da = moegliche(&m, &ids, &w.kapitel)?;
    if da.is_empty() { return Err(Fehler::eingabe("Dazu gibt es noch keine Fragen.")); }
    let gesehen = gesehen(&m, n.0.id)?;
    let koennen = stand::koennen_je_kapitel(&stand::leistungen(&m, n.0.id)?);
    let mut r = Runde { id: 0, titel: titel_von(&z, &w.kapitel, &da), zettel: ids.clone(), stufe: w.stufe, anzahl: w.anzahl.min(da.len() as u32), fragen: vec![], fertig: false, am: jetzt(), auswertung: None };
    let mut wu = wuerfel();
    // Passt sich das Quiz an, hängt die nächste Frage von der Antwort ab.
    for _ in 0..if w.stufe == 0 { 1 } else { r.anzahl } { haenge_an(&mut r, &da, &gesehen, &koennen, &mut wu); }
    r.id = speichere(&m, &n, &r, &w.kapitel)?;
    if m.ki.eingerichtet() { fuelle_vorrat(&m, &da, &gesehen)?; }
    lernen::benutzt(&m, n.0.id, &ids)?;
    Ok(Json(fuer_person(&m, &n, r)?))
}

pub async fn eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Runde>> { Ok(Json(fuer_person(&m, &n, meine(&m, &n, id)?)?)) }

/// Nur was nicht ganz richtig war, noch einmal und neu gemischt.
pub async fn fehler(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Runde>> {
    let alt = meine(&m, &n, id)?;
    if !alt.fertig { return Err(Fehler::eingabe("Beantworte zuerst alle Fragen.")); }
    let mut w = wuerfel();
    let fragen: Vec<RundenFrage> = alt.fragen.into_iter().filter(|f| f.punkte.is_none_or(|p| p < f64::from(f.aufgabe.punkte))).map(|f| { let mut a = f.aufgabe; a.mische(&mut w); RundenFrage { aufgabe: a, zettel: f.zettel, quelle: f.quelle, vorrat: f.vorrat, schluessel: f.schluessel, ..Default::default() } }).collect();
    if fragen.is_empty() { return Err(Fehler::eingabe("Du hattest alles richtig.")); }
    let titel = if alt.titel.starts_with("Noch einmal: ") { alt.titel } else { format!("Noch einmal: {}", alt.titel) };
    let mut r = Runde { id: 0, titel, anzahl: fragen.len() as u32, fragen, fertig: false, am: jetzt(), auswertung: None, ..alt };
    r.stufe = r.stufe.max(1);
    r.id = speichere(&m, &n, &r, &[])?;
    Ok(Json(fuer_person(&m, &n, r)?))
}

/// Hält eine Bewertung im Lernstand fest. Fragen aus dem Lernzettel rücken auch im Lernpfad vor oder zurück.
fn verbuche(m: &Mitte, nutzer: i64, runde: i64, f: &RundenFrage) -> R<()> {
    let Some(p) = f.punkte else { return Ok(()) };
    let anteil = p / f64::from(f.aufgabe.punkte.max(1));
    stand::merke(m, nutzer, "quiz", runde, &[stand::Neu { kapitel: f.aufgabe.kapitel, frage: schluessel(f), art: f.aufgabe.art(), stufe: f.aufgabe.stufe, anteil }])?;
    if let Some(q) = f.quelle { api::karte_beantwortet(m, nutzer, q, |k| k.nach_antwort(anteil >= 1.0, heute()))?; }
    Ok(())
}

/// Ist die letzte Frage beantwortet und alles bewertet, wirkt sich das Ergebnis auf den Lernpfad aus.
fn abschluss(m: &Mitte, nutzer: i64, r: &Runde) -> R<()> {
    if !r.fertig || r.fragen.iter().any(|f| f.stand == FragenStand::Wartet) { return Ok(()); }
    let schwach: Vec<i64> = werte_aus(r).themen.iter().filter(|t| t.moeglich >= 2 && t.punkte < 0.5 * f64::from(t.moeglich)).map(|t| t.kapitel).collect();
    stand::passe_pfad_an(m, nutzer, &schwach)
}

pub async fn antwort(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(a): Json<QuizAntwort>) -> R<Json<Runde>> {
    if a.antwort.len() > 20_000 { return Err(Fehler::eingabe("Deine Antwort ist zu lang.")); }
    let vorher = meine(&m, &n, id)?;
    let f = vorher.fragen.get(a.stelle).ok_or_else(Fehler::fehlt)?;
    // Zweimal getippt oder zweites Fenster: Es gilt die erste Antwort.
    if f.stand != FragenStand::Offen { return Ok(Json(fuer_person(&m, &n, vorher)?)); }
    let geprueft = f.aufgabe.pruefe(&a.antwort, streng(&m, f.zettel)?);
    let da = if vorher.stufe == 0 && (vorher.fragen.len() as u32) < vorher.anzahl {
        let kapitel: Vec<i64> = m.db.eins("SELECT kapitel FROM runden WHERE id = ?", [id], |r| r.get::<_, String>(0))?.map(|k| aus_json(&k)).unwrap_or_default();
        Some((moegliche(&m, &vorher.zettel, &kapitel)?, gesehen(&m, n.0.id)?, stand::koennen_je_kapitel(&stand::leistungen(&m, n.0.id)?)))
    } else { None };
    let (r, neu) = aendere(&m, id, |r| {
        let Some(f) = r.fragen.get_mut(a.stelle).filter(|f| f.stand == FragenStand::Offen) else { return Ok((r.clone(), false)) };
        f.antwort = a.antwort.trim().to_string();
        match geprueft {
            Some(g) => { (f.stand, f.punkte) = (FragenStand::Fertig, Some(f.aufgabe.punkte_fuer(g.anteil))); f.rueckmeldung = Rueckmeldung { punkte: f.punkte, teile: g.teile, ..Default::default() }; }
            None => f.stand = FragenStand::Wartet,
        }
        if let Some((da, gesehen, koennen)) = &da && !haenge_an(r, da, gesehen, koennen, &mut wuerfel()) { r.anzahl = r.fragen.len() as u32; }
        r.fertig = r.fragen.len() as u32 >= r.anzahl && r.fragen.iter().all(|f| f.stand != FragenStand::Offen);
        Ok((r.clone(), true))
    })?;
    if neu {
        verbuche(&m, n.0.id, id, &r.fragen[a.stelle])?;
        if r.fragen[a.stelle].stand == FragenStand::Wartet { bitte_lesen(&m, &n, id)?; }
        abschluss(&m, n.0.id, &r)?;
        lernen::benutzt(&m, n.0.id, &r.zettel)?;
    }
    Ok(Json(fuer_person(&m, &n, r)?))
}

/// Schickt freie Antworten an die KI. Ist sie aus oder die Menge für heute verbraucht, schätzt die Person sich selbst ein.
fn bitte_lesen(m: &Mitte, n: &Nutzer, id: i64) -> R<()> {
    if !m.ki.eingerichtet() || !n.0.admin && m.zaehler.nimm(n.0.id, "quizkorrektur", &[(86400, FREIE_ANTWORTEN)]).is_err() { return Ok(()); }
    if m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'quizkorrektur' AND ziel = ? AND status = 'wartet'", [id])? == 0 { ki::beauftrage(m, "quizkorrektur", None, id)?; }
    m.chat.notify_one();
    Ok(())
}

/// Trägt die Bewertung einer wartenden Antwort ein. Hat die Person sie inzwischen selbst eingeschätzt, bleibt ihre.
pub fn bewertet(m: &Mitte, id: i64, stelle: usize, antwort: &str, rueckmeldung: Rueckmeldung, selbst: bool) -> R<()> {
    let r = aendere(m, id, |r| {
        let Some(f) = r.fragen.get_mut(stelle).filter(|f| f.stand == FragenStand::Wartet && f.antwort == antwort) else { return Ok(None) };
        (f.punkte, f.stand, f.selbst, f.rueckmeldung) = (rueckmeldung.punkte, FragenStand::Fertig, selbst, rueckmeldung);
        Ok(Some(r.clone()))
    })?;
    let Some(r) = r else { return Ok(()) };
    let nutzer = m.db.zahl("SELECT nutzer FROM runden WHERE id = ?", [id])?;
    verbuche(m, nutzer, id, &r.fragen[stelle])?;
    abschluss(m, nutzer, &r)
}

pub async fn selbst(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(e): Json<Einschaetzung>) -> R<Json<Runde>> {
    let r = meine(&m, &n, id)?;
    let f = r.fragen.get(e.stelle).ok_or_else(Fehler::fehlt)?;
    let zahl = f.aufgabe.erwartung.len().max(1);
    if f.stand == FragenStand::Offen || e.erfuellt.len() != zahl { return Err(Fehler::eingabe("Beantworte zuerst die Frage.")); }
    let erfuellt: Vec<f64> = e.erfuellt.iter().map(|x| f64::from(u8::from(*x))).collect();
    let punkte = f.aufgabe.punkte_fuer(erfuellt.iter().sum::<f64>() / zahl as f64);
    bewertet(&m, id, e.stelle, &f.antwort, Rueckmeldung { punkte: Some(punkte), erfuellt, ..Default::default() }, true)?;
    Ok(Json(fuer_person(&m, &n, meine(&m, &n, id)?)?))
}

// ── Vorrat von Hand ───────────────────────────────────────────────────────

pub async fn vorrat(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<Vec<VorratsFrage>>> {
    Ok(Json(m.db.alle("SELECT id, aufgabe FROM quizfragen WHERE kapitel = ? ORDER BY stufe, id", [id], |r| Ok(VorratsFrage { id: r.get(0)?, aufgabe: aus_json(&r.get::<_, String>(1)?) }))?))
}

/// Text, Erklärung, Stufe und Lösung ändern. Die Lösung steht in Zeilen wie bei `form_als_zeilen`.
pub async fn vorrat_aendern(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(t): Json<AufgabenText>) -> R<StatusCode> {
    let mut a: Aufgabe = m.db.eins("SELECT aufgabe FROM quizfragen WHERE id = ?", [id], |r| r.get::<_, String>(0))?.map(|a| aus_json(&a)).ok_or_else(Fehler::fehlt)?;
    t.uebernimm(&mut a, &mut wuerfel()).map_err(|f| Fehler::eingabe(&f))?;
    m.db.tu("UPDATE quizfragen SET aufgabe = ?, stufe = ? WHERE id = ?", params![als_json(&a), a.stufe, id])?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn vorrat_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<StatusCode> {
    m.db.tu("DELETE FROM quizfragen WHERE id = ?", [id])?;
    Ok(StatusCode::NO_CONTENT)
}

/// Neue Fragen zu einem Kapitel bestellen.
pub async fn vorrat_mehr(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<StatusCode> {
    if m.db.zahl("SELECT count(*) FROM zettel WHERE id = ?", [id])? == 0 { return Err(Fehler::fehlt()); }
    if m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'quizfragen' AND ziel = ? AND status IN ('wartet', 'laeuft')", [id])? > 0 { return Err(Fehler::eingabe("Daran schreibt die KI schon.")); }
    if m.db.zahl("SELECT count(*) FROM quizfragen WHERE kapitel = ?", [id])? >= VORRAT { return Err(Fehler::eingabe(&format!("Es gibt schon {VORRAT} Fragen. Lösche zuerst welche."))); }
    if m.ki.lokal.is_none() { return Err(Fehler::eingabe("Quizfragen schreibt nur der eigene KI-Rechner, und der ist nicht eingerichtet.")); }
    ki::beauftrage(&m, "quizfragen", None, id)?;
    Ok(StatusCode::NO_CONTENT)
}
