//! Schnittstelle: Vorhaben (Erstellen), Zettel, Üben, Probearbeiten.
use crate::auth::{Admin, Nutzer};
use crate::db::{als_json, aus_json, heute, jetzt};
use crate::{export, Fehler, ki, lernen, pfad, Mitte, R};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use gemeinsam::lernpfad::{FrageRef, Kartenstand};
use gemeinsam::*;
use rusqlite::{Row, params};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

type Leer = R<StatusCode>;
const OK: Leer = Ok(StatusCode::NO_CONTENT);

// ── Vorhaben ──────────────────────────────────────────────────────────────

fn phase_text(p: Phase) -> String { als_json(&p).trim_matches('"').to_string() }
fn phase_aus(s: &str) -> Phase { serde_json::from_value(s.into()).unwrap_or(Phase::Fertig) }

pub fn vorhaben_roh(m: &Mitte, id: i64) -> R<Option<(Phase, NeuesVorhaben, Vec<Thema>)>> {
    let r = m.db.eins("SELECT phase, angaben, themen FROM vorhaben WHERE id = ?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    r.map(|(p, a, t)| Ok((phase_aus(&p), serde_json::from_str(&a).map_err(|_| Fehler::intern("Vorhaben unlesbar"))?, aus_json(&t)))).transpose()
}

pub fn setze_phase(m: &Mitte, id: i64, p: Phase) -> R<()> {
    m.db.tu("UPDATE vorhaben SET phase = ? WHERE id = ?", params![phase_text(p), id])?;
    Ok(())
}

/// Abgelesene Seiten eines Vorhabens: Nummer, Text, Fach, Werk.
pub fn texte(m: &Mitte, id: i64) -> R<Vec<(i64, String, String, String)>> {
    Ok(m.db.alle("SELECT s.id, s.text, s.fach, s.werk FROM seiten s JOIN vorhaben_seiten v ON v.seite = s.id WHERE v.vorhaben = ? AND s.text IS NOT NULL ORDER BY s.id", [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?)
}

pub fn namen(m: &Mitte, werk: &str) -> R<Vec<String>> {
    if werk.is_empty() { return Ok(vec![]); }
    Ok(m.db.eins("SELECT namen FROM werke WHERE titel = ?", [werk], |r| r.get::<_, String>(0))?.map(|s| aus_json(&s)).unwrap_or_default())
}

pub fn bestaetigt(m: &Mitte) -> R<HashSet<String>> {
    Ok(m.db.alle("SELECT wort FROM bestaetigt", [], |r| r.get(0))?.into_iter().collect())
}

fn erwarte(m: &Mitte, id: i64, phase: Phase) -> R<(NeuesVorhaben, Vec<Thema>)> {
    let (p, a, t) = vorhaben_roh(m, id)?.ok_or_else(Fehler::fehlt)?;
    if p == phase { Ok((a, t)) } else { Err(Fehler(StatusCode::CONFLICT, "Das Vorhaben ist schon weiter. Lade die Seite neu.".into())) }
}

/// Seite, Werk und Vorschläge der KI (gelesenes Wort → gemeintes Wort).
type SeiteRoh = (Seite, String, BTreeMap<String, String>);

fn seite_aus(r: &Row) -> rusqlite::Result<SeiteRoh> {
    Ok((Seite { id: r.get(0)?, fach: r.get(1)?, nummer: 0, text: r.get(3)?, fehler: r.get(4)?, stellen: vec![], korrekturen: aus_json(&r.get::<_, String>(5)?), erstellt: r.get(6)? }, r.get(2)?, aus_json(&r.get::<_, String>(7)?)))
}
const SEITE: &str = "s.id, s.fach, s.werk, s.text, s.fehler, s.korrekturen, s.erstellt, s.ki_vorschlaege";

fn pruefe_seiten(m: &Mitte, roh: Vec<SeiteRoh>, pruefen: bool) -> R<Vec<Seite>> {
    let gut = bestaetigt(m)?;
    let mut werke = BTreeMap::new();
    roh.into_iter().enumerate().map(|(i, (mut s, werk, ki))| {
        s.nummer = i as u32 + 1;
        if pruefen && let Some(t) = &s.text {
            if !werke.contains_key(&werk) { werke.insert(werk.clone(), namen(m, &werk)?); }
            s.stellen = m.pruefer.pruefe(t, &s.fach, &werke[&werk], &gut);
            // Die KI hilft nur bei unklaren Stellen; übernommen wird ihr Vorschlag erst durch Antippen.
            for st in s.stellen.iter_mut().filter(|st| !st.formel && st.art != StellenArt::Vorschlag) {
                let Some(v) = ki.get(&t[st.von..st.bis]) else { continue };
                st.vorschlaege.retain(|x| x != v);
                st.vorschlaege.insert(0, v.clone());
                st.art = StellenArt::Mehrdeutig;
            }
        }
        Ok(s)
    }).collect()
}

fn vorhaben_ganz(m: &Mitte, id: i64) -> R<Vorhaben> {
    let (phase, angaben, themen) = vorhaben_roh(m, id)?.ok_or_else(Fehler::fehlt)?;
    let roh = m.db.alle(&format!("SELECT {SEITE} FROM seiten s JOIN vorhaben_seiten v ON v.seite = s.id WHERE v.vorhaben = ? ORDER BY s.id"), [id], seite_aus)?;
    let seiten = pruefe_seiten(m, roh, phase == Phase::Pruefen)?;
    let meldung: String = m.db.eins("SELECT fortschritt FROM auftraege WHERE vorhaben = ? AND status IN ('laeuft', 'wartet') AND fortschritt != '' ORDER BY status, id LIMIT 1", [id], |r| r.get(0))?.unwrap_or_default();
    let schritt = match phase {
        Phase::Lesen | Phase::Hochladen => {
            let fertig = seiten.iter().filter(|s| s.text.is_some() || s.fehler.is_some()).count();
            let warum = if meldung.is_empty() { String::new() } else { format!(" · {meldung}") };
            format!("{fertig} von {} Seiten abgelesen{warum}", seiten.len())
        }
        _ => meldung,
    };
    let fehler = m.db.alle("SELECT art, ziel, coalesce(fehler, '') FROM auftraege WHERE vorhaben = ? AND status = 'fehler' AND art NOT IN ('lesen', 'bebildern', 'hilfen') ORDER BY id", [id], |r| {
        let (art, ziel, f): (String, i64, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        let was = match art.as_str() { "zettel" | "recherche" => themen.get(ziel as usize).map_or("Lernzettel".into(), |t| format!("„{}“", t.titel)), "zuordnen" => "Themen".into(), _ => "Probearbeit".into() };
        Ok(format!("{was}: {f}"))
    })?;
    let kapitel = m.db.alle("SELECT thema FROM zettel WHERE vorhaben = ? ORDER BY id", [id], |r| r.get(0))?;
    let zettel = m.db.eins("SELECT id FROM lernzettel WHERE vorhaben = ?", [id], |r| r.get(0))?;
    let pfad = if angaben.pfad.is_some() { pfad_zu(m, id)? } else { None };
    let erstellt = m.db.zahl("SELECT erstellt FROM vorhaben WHERE id = ?", [id])?;
    let offen = m.db.zahl("SELECT count(*) FROM auftraege WHERE vorhaben = ? AND status IN ('wartet', 'laeuft')", [id])? > 0;
    Ok(Vorhaben { id, angaben, phase, seiten, themen, schritt, fehler, kapitel, zettel, pfad, offen, erstellt, anfrage: crate::anfragen::zu_vorhaben(m, id)? })
}

fn pfad_zu(m: &Mitte, vorhaben: i64) -> R<Option<i64>> {
    Ok(m.db.eins("SELECT p.id FROM pfade p JOIN lernzettel z ON z.id = p.auto WHERE z.vorhaben = ? AND p.nutzer = (SELECT id FROM nutzer WHERE admin ORDER BY id LIMIT 1)", [vorhaben], |r| r.get(0))?)
}

/// Trägt den gewünschten Termin beim Lernpfad des neuen Zettels ein. Kamen Kapitel erst beim zweiten Versuch dazu, werden sie ergänzt.
pub fn pfad_anlegen(m: &Mitte, vorhaben: i64, p: &PfadWunsch) -> R<()> {
    let Some((zettel, admin)) = m.db.eins("SELECT z.id, n.id FROM lernzettel z, nutzer n WHERE z.vorhaben = ? AND n.admin ORDER BY n.id LIMIT 1", [vorhaben], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? else { return Ok(()) };
    pfad::mit_wunsch(m, admin, zettel, p)
}

pub async fn vorhaben_liste(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Vorhaben>>> {
    let ids = m.db.alle("SELECT id FROM vorhaben WHERE phase != 'fertig' OR erstellt > ? ORDER BY id DESC LIMIT 20", [jetzt() - 86400], |r| r.get(0))?;
    // Für die Übersicht reicht der Stand ohne Texte.
    Ok(Json(ids.into_iter().map(|i| vorhaben_ganz(&m, i).map(|mut v| { for s in &mut v.seiten { s.text = s.text.take().map(|_| String::new()); s.stellen.clear(); } v })).collect::<R<_>>()?))
}

pub async fn vorhaben_neu(State(m): State<Mitte>, _: Admin, Json(a): Json<NeuesVorhaben>) -> R<Json<Vorhaben>> {
    let id = vorhaben_anlegen(&m, a, false).await?;
    Ok(Json(vorhaben_ganz(&m, id)?))
}

/// `fotos_folgen`: Auch mit Internet erst auf die Fotos warten.
pub async fn vorhaben_anlegen(m: &Mitte, mut a: NeuesVorhaben, fotos_folgen: bool) -> R<i64> {
    a.fach = a.fach.trim().chars().take(40).collect();
    a.werk = a.werk.trim().chars().take(120).collect();
    a.themen = a.themen.iter().map(|t| t.trim().chars().take(200).collect::<String>()).filter(|t| !t.is_empty()).collect();
    if a.fach.is_empty() || !(5..=13).contains(&a.klasse) { return Err(Fehler::eingabe("Wähle Fach und Klasse.")); }
    if !LAENDER.contains(&a.land.as_str()) || !SCHULARTEN.contains(&a.schulart.as_str()) { return Err(Fehler::eingabe("Wähle Bundesland und Schulart.")); }
    if a.internet && a.themen.is_empty() { return Err(Fehler::eingabe("Gib mindestens ein Thema an. Ohne Thema weiß die App nicht, wonach sie suchen soll.")); }
    if let Some(p) = &mut a.pfad { pfad::wunsch_pruefen(p)?; }
    if a.themen.len() > 40 { return Err(Fehler::eingabe("Höchstens 40 Themen auf einmal.")); }
    if !a.werk.is_empty() && namen(m, &a.werk)?.is_empty() && let Some(n) = ki::schlage_nach(m, &a.werk).await {
        m.db.tu("INSERT OR REPLACE INTO werke VALUES (?, ?)", params![a.werk, als_json(&n)])?;
    }
    let themen: Vec<Thema> = a.themen.iter().map(|t| Thema { titel: t.clone(), seiten: vec![] }).collect();
    let id = m.db.neu("INSERT INTO vorhaben (angaben, phase, themen, erstellt) VALUES (?, ?, ?, ?)", params![als_json(&a), phase_text(Phase::Hochladen), als_json(&themen), jetzt()])?;
    for s in &a.seiten { m.db.tu("INSERT OR IGNORE INTO vorhaben_seiten SELECT ?, id FROM seiten WHERE id = ? AND text IS NOT NULL", [id, *s])?; }
    // Mit Internet braucht es keine Fotos: gleich schreiben, mit Aufschrieben vorher zuordnen.
    if a.internet && !fotos_folgen { if texte(m, id)?.is_empty() { ki::erstellen_starten(m, id)?; } else { ki::zuordnung_starten(m, id)?; } }
    Ok(id)
}

pub async fn vorhaben_eins(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<Vorhaben>> { Ok(Json(vorhaben_ganz(&m, id)?)) }

pub fn ist_jpeg(b: &[u8]) -> R<()> {
    if !b.starts_with(&[0xFF, 0xD8, 0xFF]) { return Err(Fehler::eingabe("Das Foto hat ein falsches Format.")); }
    if b.len() > 5_000_000 { return Err(Fehler::eingabe("Das Foto ist zu groß.")); }
    Ok(())
}

pub async fn foto(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, bild: Bytes) -> R<Json<i64>> { Ok(Json(foto_dazu(&m, id, &bild).await?)) }

pub async fn foto_dazu(m: &Mitte, id: i64, bild: &[u8]) -> R<i64> {
    let (a, _) = erwarte(m, id, Phase::Hochladen)?;
    ist_jpeg(bild)?;
    let seite = m.db.neu("INSERT INTO seiten (fach, werk, erstellt) VALUES (?, ?, ?)", params![a.fach, a.werk, jetzt()])?;
    tokio::fs::write(m.fotos().join(format!("{seite}.jpg")), bild).await.map_err(|_| Fehler::intern("Foto speichern"))?;
    m.db.tu("INSERT INTO vorhaben_seiten VALUES (?, ?)", [id, seite])?;
    ki::beauftrage(m, "lesen", Some(id), seite)?;
    Ok(seite)
}

pub async fn hochgeladen(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    erwarte(&m, id, Phase::Hochladen)?;
    let seiten = m.db.zahl("SELECT count(*) FROM vorhaben_seiten WHERE vorhaben = ?", [id])?;
    if seiten == 0 { return Err(Fehler::eingabe("Füge Fotos deiner Aufschriebe hinzu. Ohne Aufschriebe geht es nur mit Internet.")); }
    setze_phase(&m, id, Phase::Lesen)?;
    ki::weiter(&m, id)?;
    OK
}

/// Text geprüft: Themen suchen oder zuordnen.
pub async fn geprueft(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    erwarte(&m, id, Phase::Pruefen)?;
    if texte(&m, id)?.is_empty() && vorhaben_roh(&m, id)?.is_some_and(|v| v.2.is_empty()) { return Err(Fehler::eingabe("Es gibt noch keinen lesbaren Text und keine Themen.")); }
    ki::zuordnung_starten(&m, id)?;
    OK
}

pub async fn themen_fertig(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(themen): Json<Vec<Thema>>) -> Leer {
    erwarte(&m, id, Phase::Themen)?;
    let eigene: HashSet<i64> = texte(&m, id)?.iter().map(|t| t.0).collect();
    let themen: Vec<Thema> = themen.into_iter().map(|t| Thema { titel: t.titel.trim().chars().take(200).collect(), seiten: t.seiten.into_iter().filter(|s| eigene.contains(s)).collect() }).filter(|t| !t.titel.is_empty()).collect();
    if themen.is_empty() || themen.len() > 40 { return Err(Fehler::eingabe("Es braucht 1 bis 40 Themen.")); }
    m.db.tu("UPDATE vorhaben SET themen = ? WHERE id = ?", params![als_json(&themen), id])?;
    ki::erstellen_starten(&m, id)?;
    OK
}

/// Gescheiterte Aufträge noch einmal versuchen.
pub async fn nochmal(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    let (phase, ..) = vorhaben_roh(&m, id)?.ok_or_else(Fehler::fehlt)?;
    let arten = m.db.alle("SELECT DISTINCT art FROM auftraege WHERE vorhaben = ? AND status = 'fehler'", [id], |r| r.get::<_, String>(0))?;
    m.db.tu("UPDATE seiten SET fehler = NULL WHERE text IS NULL AND id IN (SELECT ziel FROM auftraege WHERE vorhaben = ? AND art = 'lesen' AND status = 'fehler')", [id])?;
    m.db.tu("UPDATE auftraege SET status = 'wartet', fehler = NULL WHERE vorhaben = ? AND status = 'fehler'", [id])?;
    if phase == Phase::Pruefen && arten.iter().any(|a| a == "lesen") { setze_phase(&m, id, Phase::Lesen)?; }
    if phase == Phase::Themen && arten.iter().any(|a| a == "zuordnen") { setze_phase(&m, id, Phase::Zuordnen)?; }
    if phase == Phase::Fertig && arten.iter().any(|a| a == "zettel" || a == "recherche") { setze_phase(&m, id, Phase::Erstellen)?; }
    m.neues.notify_one();
    OK
}

fn foto_weg(m: &Mitte, seite: i64) { let _ = std::fs::remove_file(m.fotos().join(format!("{seite}.jpg"))); }

/// Abbrechen: Mit dem Vorhaben gehen seine Aufträge, der laufende hört auf (`ki::abgebrochen`). Fertige Kapitel bleiben als Lernzettel.
pub async fn vorhaben_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    // Ungelesene Seiten gehören nur zu diesem Vorhaben; abgelesener Text bleibt im Ordner.
    for s in m.db.alle("SELECT s.id FROM seiten s JOIN vorhaben_seiten v ON v.seite = s.id WHERE v.vorhaben = ? AND s.text IS NULL", [id], |r| r.get::<_, i64>(0))? {
        foto_weg(&m, s);
        m.db.tu("DELETE FROM seiten WHERE id = ?", [s])?;
    }
    m.db.tu("DELETE FROM vorhaben WHERE id = ?", [id])?;
    OK
}

pub async fn themenliste(State(m): State<Mitte>, _: Admin, bild: Bytes) -> R<Json<i64>> {
    ist_jpeg(&bild)?;
    // Erst das Foto, dann der wartende Auftrag, damit er es sicher vorfindet.
    let id = m.db.neu("INSERT INTO auftraege (art, status, erstellt) VALUES ('themenliste', 'neu', ?)", [jetzt()])?;
    tokio::fs::write(m.fotos().join(format!("t{id}.jpg")), &bild).await.map_err(|_| Fehler::intern("Foto speichern"))?;
    m.db.tu("UPDATE auftraege SET status = 'wartet' WHERE id = ?", [id])?;
    m.neues.notify_one();
    Ok(Json(id))
}

/// None, solange die KI noch liest.
pub async fn themenliste_stand(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<Option<Vec<String>>>> {
    let (status, fehler, ergebnis) = m.db.eins("SELECT status, coalesce(fehler, ''), coalesce(ergebnis, '[]') FROM auftraege WHERE id = ? AND art = 'themenliste'", [id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.ok_or_else(Fehler::fehlt)?;
    match status.as_str() { "fertig" => Ok(Json(Some(aus_json(&ergebnis)))), "fehler" => Err(Fehler::eingabe(&fehler)), _ => Ok(Json(None)) }
}

// ── Aufschriebe ───────────────────────────────────────────────────────────

pub async fn seiten(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Seite>>> {
    let roh = m.db.alle(&format!("SELECT {SEITE} FROM seiten s WHERE s.text IS NOT NULL ORDER BY s.fach, s.id"), [], seite_aus)?;
    let mut alle = pruefe_seiten(&m, roh, false)?;
    let mut je_fach = BTreeMap::<String, u32>::new();
    for s in &mut alle { let n = je_fach.entry(s.fach.clone()).or_default(); *n += 1; s.nummer = *n; }
    Ok(Json(alle))
}

#[derive(Deserialize)]
pub struct NeuerText { text: String }

pub async fn seite_aendern(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(t): Json<NeuerText>) -> R<Json<Seite>> {
    if t.text.len() > 100_000 { return Err(Fehler::eingabe("Der Text ist zu lang.")); }
    m.db.tu("UPDATE seiten SET text = ?, fehler = NULL WHERE id = ?", params![t.text, id])?;
    let roh = m.db.alle(&format!("SELECT {SEITE} FROM seiten s WHERE s.id = ?"), [id], seite_aus)?;
    pruefe_seiten(&m, roh, true)?.pop().map(Json).ok_or_else(Fehler::fehlt)
}

pub async fn seite_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    foto_weg(&m, id);
    m.db.tu("DELETE FROM auftraege WHERE art = 'lesen' AND ziel = ? AND status != 'laeuft'", [id])?;
    m.db.tu("DELETE FROM seiten WHERE id = ?", [id])?;
    OK
}

#[derive(Deserialize)]
pub struct Wort { wort: String, formel: bool }

/// „Stimmt so“: Wort oder Formel gilt künftig als richtig.
pub async fn stimmt(State(m): State<Mitte>, _: Admin, Json(w): Json<Wort>) -> Leer {
    let s = if w.formel { crate::pruefung::formel_schluessel(&w.wort) } else { w.wort.replace('’', "'") };
    m.db.tu("INSERT OR IGNORE INTO bestaetigt VALUES (?)", [s.trim()])?;
    OK
}

#[derive(Deserialize)]
pub struct Titel { titel: String }

pub async fn werk(State(m): State<Mitte>, _: Admin, Query(q): Query<Titel>) -> R<Json<Vec<String>>> { Ok(Json(namen(&m, q.titel.trim())?)) }

pub async fn werk_setzen(State(m): State<Mitte>, _: Admin, Query(q): Query<Titel>, Json(n): Json<Vec<String>>) -> Leer {
    let n: Vec<String> = n.iter().map(|x| x.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|x| !x.is_empty()).take(1000).collect();
    m.db.tu("INSERT OR REPLACE INTO werke VALUES (?, ?)", params![q.titel.trim(), als_json(&n)])?;
    OK
}

pub async fn ki_status(State(m): State<Mitte>, _: Admin) -> R<Json<KiStatus>> {
    let mut anbieter = vec![];
    for a in m.ki.cloud.iter().chain(&m.ki.lokal) { anbieter.push(KiAnbieter { name: a.name().into(), modell: a.modell.clone(), meldung: m.ki.da(a).await.err().unwrap_or_default() }); }
    let wartend = m.db.zahl("SELECT count(*) FROM auftraege WHERE status IN ('wartet', 'laeuft')", [])? as u32;
    let verbrauch = m.db.alle("SELECT zweck, anbieter, count(*), sum(ergebnis != 'gut'), sum(eingabe), sum(ausgabe) FROM ki_protokoll WHERE am > ? GROUP BY zweck, anbieter ORDER BY sum(eingabe + ausgabe) DESC", [jetzt() - 30 * 86400],
        |r| Ok(KiVerbrauch { zweck: r.get(0)?, anbieter: r.get(1)?, anfragen: r.get(2)?, fehler: r.get(3)?, eingabe: r.get(4)?, ausgabe: r.get(5)? }))?;
    Ok(Json(KiStatus { anbieter, wartend, heute: m.ki.heute_verbraucht(), grenze: m.ki.tagesgrenze, hefte_cloud: m.ki.hefte_in_cloud && m.ki.cloud.is_some(), verbrauch }))
}

/// Alle dürfen wissen, wohin ihre Fragen gehen.
pub async fn ki_hinweis(State(m): State<Mitte>, n: Nutzer) -> Json<KiHinweis> { Json(KiHinweis { cloud: m.ki.cloud.as_ref().map(|c| c.name().into()), zuerst_eigener: n.0.admin && m.ki.admin_zuerst_eigen() }) }

// ── Zettel ────────────────────────────────────────────────────────────────

/// `z` ist der Lernzettel, `?1` die Person. Alles daran sehen der Admin, bei „für alle“ jeder, wer einen Link dafür benutzt hat und wem der ganze Zettel freigegeben ist.
macro_rules! voll { () => { "z.freigegeben OR EXISTS (SELECT 1 FROM nutzer a WHERE a.id = ?1 AND a.admin) OR EXISTS (SELECT 1 FROM link_nutzer n JOIN link_zettel l ON l.link = n.link WHERE n.nutzer = ?1 AND l.zettel = z.id)
    OR EXISTS (SELECT 1 FROM freigaben f JOIN freigabe_nutzer e ON e.freigabe = f.id WHERE e.nutzer = ?1 AND f.zettel = z.id AND f.zurueck IS NULL AND f.art = 'alles')" } }
/// Einzelne Teile. Es zählen die festgehaltenen Empfänger, nicht wer gerade in der Gruppe ist. Zurückgenommenes gilt ab der nächsten Anfrage nicht mehr.
macro_rules! einzeln { () => { "EXISTS (SELECT 1 FROM freigaben f JOIN freigabe_nutzer e ON e.freigabe = f.id WHERE e.nutzer = ?1 AND f.zettel = z.id AND f.zurueck IS NULL" } }
const VOLL: &str = concat!("(", voll!(), ")");
/// Mindestens ein Teil ist sichtbar.
pub const SICHTBAR: &str = concat!("(", voll!(), " OR ", einzeln!(), "))");
const LESEN: &str = concat!("(", voll!(), " OR ", einzeln!(), " AND f.art = 'lesen'))");
const QUIZ: &str = concat!("(", voll!(), " OR ", einzeln!(), " AND f.art = 'quiz'))");
/// Darf die Person die Probearbeit mit diesem Kürzel in der Abfrage sehen?
pub fn probe_sichtbar(p: &str) -> String { format!("({VOLL} OR {} AND f.art = 'probe' AND f.probe = {p}.id))", einzeln!()) }
/// Dasselbe auch für die zusammengesetzte Arbeit (`p`) eines Lernpfads: Dafür müssen alle ihre Quellen sichtbar sein. Ältere kennen nur den Pfad.
pub fn arbeit_sichtbar() -> String {
    format!("CASE WHEN p.pfad IS NULL THEN {} WHEN p.quellen = '[]' THEN NOT EXISTS (SELECT 1 FROM pfade x, json_each(x.zettel) j JOIN zettel k ON k.id = j.value JOIN lernzettel z ON z.id = k.ganz WHERE x.id = p.pfad AND NOT {VOLL})
        ELSE NOT EXISTS (SELECT 1 FROM json_each(p.quellen) j LEFT JOIN probearbeiten q ON q.id = j.value LEFT JOIN lernzettel z ON z.id = q.zettel WHERE q.id IS NULL OR NOT {}) END", probe_sichtbar("p"), probe_sichtbar("q"))
}

fn kurz() -> String {
    format!("z.id, z.titel, z.fach, z.klasse, z.freigegeben, z.erstellt, (SELECT json_group_array(k.thema ORDER BY k.id) FROM zettel k WHERE k.ganz = z.id),
        (SELECT coalesce(sum(json_array_length(k.inhalt, '$.fragen')), 0) FROM zettel k WHERE k.ganz = z.id), {LESEN}, {QUIZ}")
}
fn kurz_aus(r: &Row) -> rusqlite::Result<ZettelKurz> {
    let quiz: bool = r.get(9)?;
    Ok(ZettelKurz { id: r.get(0)?, titel: r.get(1)?, fach: r.get(2)?, klasse: r.get(3)?, freigegeben: r.get(4)?, erstellt: r.get(5)?, kapitel: aus_json(&r.get::<_, String>(6)?), fragen: if quiz { r.get(7)? } else { 0 }, freigabe: None, lesen: r.get(8)?, quiz })
}

/// Der Lernzettel, wenn die Person wenigstens einen Teil davon sehen darf.
pub fn zettel_kurz(m: &Mitte, n: &Nutzer, id: i64) -> R<ZettelKurz> {
    m.db.eins(&format!("SELECT {} FROM lernzettel z WHERE z.id = ?2 AND {SICHTBAR}", kurz()), [n.0.id, id], kurz_aus)?.ok_or_else(Fehler::fehlt)
}

/// Nur die Teile, die für die Person freigegeben sind.
pub fn kapitel_fuer(m: &Mitte, k: &ZettelKurz) -> R<Vec<Kapitel>> {
    let mut alle = kapitel(m, k.id)?;
    for x in &mut alle {
        if !k.lesen { x.inhalt = Inhalt { fragen: std::mem::take(&mut x.inhalt.fragen), ..Default::default() }; }
        if !k.quiz { x.inhalt.fragen.clear(); }
    }
    Ok(alle)
}

pub fn kapitel(m: &Mitte, id: i64) -> R<Vec<Kapitel>> {
    Ok(m.db.alle("SELECT id, thema, aus_aufschrieben, inhalt FROM zettel WHERE ganz = ? ORDER BY id", [id],
        |r| Ok(Kapitel { id: r.get(0)?, thema: r.get(1)?, aus_aufschrieben: r.get(2)?, inhalt: aus_json(&r.get::<_, String>(3)?) }))?)
}

/// Alle Lernzettel, von denen die Person etwas sehen darf, nach Fach geordnet.
/// Lernzettel zu diesen Kapiteln, die die Person lesen und üben darf.
pub fn zettel_mit_quiz(m: &Mitte, n: &Nutzer, kapitel: &[i64]) -> R<Vec<ZettelKurz>> {
    Ok(m.db.alle(&format!("SELECT {} FROM lernzettel z WHERE z.id IN (SELECT k.ganz FROM zettel k JOIN json_each(?2) j ON j.value = k.id) AND {LESEN} AND {QUIZ} ORDER BY z.id", kurz()), params![n.0.id, als_json(&kapitel)], kurz_aus)?)
}

pub fn sichtbare(m: &Mitte, n: &Nutzer) -> R<Vec<ZettelKurz>> {
    Ok(m.db.alle(&format!("SELECT {} FROM lernzettel z WHERE {SICHTBAR} ORDER BY z.fach, z.id DESC", kurz()), [n.0.id], kurz_aus)?)
}

/// Wie viele Probearbeiten für die Person freigegeben sind.
pub fn sichtbare_proben(m: &Mitte, nutzer: i64) -> R<u32> {
    Ok(m.db.zahl(&format!("SELECT count(*) FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel WHERE p.pfad IS NULL AND p.gesamt AND {}", probe_sichtbar("p")), [nutzer])? as u32)
}

pub async fn zettel_liste(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<ZettelKurz>>> {
    let mut l = sichtbare(&m, &n)?;
    if n.0.admin { let mut s = crate::freigabe::staende(&m)?; for z in &mut l { z.freigabe = Some(s.remove(&z.id).unwrap_or_default()); } }
    Ok(Json(l))
}

pub fn karten(m: &Mitte, nutzer: i64) -> R<BTreeMap<FrageRef, Kartenstand>> {
    Ok(m.db.alle("SELECT zettel, frage, fach, zuletzt FROM karten WHERE nutzer = ?", [nutzer], |r| {
        Ok((FrageRef { zettel: r.get(0)?, frage: r.get(1)? }, Kartenstand { fach: r.get(2)?, zuletzt: r.get::<_, String>(3)?.parse().ok() }))
    })?.into_iter().collect())
}

pub async fn zettel_eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Zettel>> {
    let kurz = zettel_kurz(&m, &n, id)?;
    let kapitel = kapitel_fuer(&m, &kurz)?;
    let k = karten(&m, n.0.id)?;
    let fach = |f: &FrageRef| k.get(f).map(|k| k.fach);
    let mut reihenfolge: Vec<FrageRef> = kapitel.iter().flat_map(|k| k.inhalt.fragen.iter().map(|f| FrageRef { zettel: k.id, frage: f.id })).collect();
    let schwierig: Vec<FrageRef> = reihenfolge.iter().copied().filter(|f| fach(f) == Some(0)).collect();
    // Schwieriges, dann Neues, dann Bekanntes.
    reihenfolge.sort_by_key(|f| match fach(f) { Some(0) => 0, None => 1, Some(x) => 1 + x });
    let quiz = m.db.alle("SELECT richtig, gesamt, am FROM quiz WHERE nutzer = ? AND zettel = ? ORDER BY id DESC LIMIT 5", [n.0.id, id], |r| Ok(QuizErgebnis { richtig: r.get(0)?, gesamt: r.get(1)?, am: r.get(2)? }))?;
    let mut probearbeiten = vec![];
    for (pid, titel, gesamt, aufgaben, schwer) in m.db.alle(&format!("SELECT p.id, p.titel, p.gesamt, p.aufgaben, p.schwer FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel WHERE z.id = ?2 AND p.pfad IS NULL AND {} ORDER BY p.gesamt DESC, p.schwer, p.id DESC", probe_sichtbar("p")), [n.0.id, id],
        |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get::<_, bool>(2)?, r.get::<_, String>(3)?, r.get::<_, bool>(4)?)))? {
        let aufgaben: Vec<Aufgabe> = aus_json(&aufgaben);
        let b = m.db.alle("SELECT id, abgegeben, punkte, am FROM bearbeitungen WHERE probearbeit = ? AND nutzer = ? ORDER BY id DESC", [pid, n.0.id],
            |r| Ok(BearbeitungKurz { id: r.get(0)?, abgegeben: r.get(1)?, note: note_aus(&aus_json::<Vec<Option<f64>>>(&r.get::<_, String>(2)?), &aufgaben), am: r.get(3)? }))?;
        // Arbeiten der alten Art nur noch für die, die sie schon angefangen haben.
        if gesamt || !b.is_empty() { probearbeiten.push(ProbearbeitKurz { id: pid, titel, alt: !gesamt, schwer, bearbeitungen: b }); }
    }
    let in_arbeit = m.db.zahl("SELECT count(*) FROM auftraege WHERE status IN ('wartet', 'laeuft') AND (art = 'probearbeit' AND ziel = ?1 OR art IN ('bebildern', 'hilfen') AND ziel IN (SELECT id FROM zettel WHERE ganz = ?1))", [id])? as u32;
    let beginn = m.db.zahl("SELECT coalesce((SELECT am FROM neustart WHERE nutzer = ?1 AND zettel = ?2), seit) FROM nutzer WHERE id = ?1", [n.0.id, id])?;
    // Je Kapitel der letzte Auftrag, einen Tag lang.
    let anpassungen = if n.0.admin { m.db.alle("SELECT a.ziel, a.art, a.status, a.fehler, a.fortschritt FROM auftraege a WHERE a.id IN (SELECT max(b.id) FROM auftraege b JOIN zettel z ON z.id = b.ziel WHERE z.ganz = ? AND b.art IN ('ausfuehrlicher', 'kuerzer') AND (b.erstellt > ? OR b.status IN ('wartet', 'laeuft')) GROUP BY b.ziel) ORDER BY a.ziel", [id, jetzt() - 86_400], |r| {
        let status: String = r.get(2)?;
        Ok(Anpassung { kapitel: r.get(0)?, mehr: r.get::<_, String>(1)? == "ausfuehrlicher", laeuft: matches!(status.as_str(), "wartet" | "laeuft"), fehler: r.get::<_, Option<String>>(3)?.unwrap_or_default(), fortschritt: r.get(4)? })
    })? } else { vec![] };
    Ok(Json(Zettel { kurz, kapitel, reihenfolge, schwierig, quiz, probearbeiten, in_arbeit, beginn, anpassungen }))
}

/// Stichpunkte eines Kapitels ausführlicher oder kürzer schreiben lassen.
pub async fn laenge(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(l): Json<Laenge>) -> Leer {
    let i: Inhalt = m.db.eins("SELECT inhalt FROM zettel WHERE id = ?", [id], |r| r.get::<_, String>(0))?.map(|s| aus_json(&s)).ok_or_else(Fehler::fehlt)?;
    if i.kernpunkte.is_empty() { return Err(Fehler::eingabe("Hier gibt es keine Stichpunkte.")); }
    if m.db.zahl("SELECT count(*) FROM auftraege WHERE art IN ('ausfuehrlicher', 'kuerzer') AND ziel = ? AND status IN ('wartet', 'laeuft')", [id])? > 0 { return Err(Fehler::eingabe("Daran schreibt die KI schon.")); }
    ki::beauftrage(&m, if l.mehr { "ausfuehrlicher" } else { "kuerzer" }, None, id)?;
    OK
}

/// Lässt die Grafiken und Beispiele aller Themen neu zeichnen, etwa bei älteren Zetteln.
pub async fn grafiken_neu(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    let kapitel = m.db.alle("SELECT id FROM zettel WHERE ganz = ?", [id], |r| r.get::<_, i64>(0))?;
    if kapitel.is_empty() { return Err(Fehler::fehlt()); }
    if m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'bebildern' AND ziel IN (SELECT id FROM zettel WHERE ganz = ?) AND status IN ('wartet', 'laeuft')", [id])? > 0 { return Err(Fehler::eingabe("Die Grafiken werden schon gezeichnet.")); }
    for k in kapitel { ki::beauftrage(&m, "bebildern", None, k)?; }
    OK
}

/// Entfernt eine unpassende Grafik oder ein Beispiel.
pub async fn zusatz_weg(State(m): State<Mitte>, _: Admin, Path((id, art, schritt)): Path<(i64, String, usize)>) -> Leer {
    let mut i: Inhalt = m.db.eins("SELECT inhalt FROM zettel WHERE id = ?", [id], |r| r.get::<_, String>(0))?.map(|s| aus_json(&s)).ok_or_else(Fehler::fehlt)?;
    match art.as_str() {
        "grafik" => i.abbildungen.retain(|a| a.schritt != schritt),
        "beispiel" => i.beispiele.retain(|b| b.schritt != schritt),
        "uebersicht" => i.grafik = Grafik::default(),
        _ => return Err(Fehler::fehlt()),
    }
    crate::bearbeiten::speichere(&m, id, None, &i)?;
    OK
}

#[derive(Deserialize)]
pub struct NeuerTitel { titel: String }

pub async fn umbenennen(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(t): Json<NeuerTitel>) -> Leer {
    let titel: String = t.titel.trim().chars().take(120).collect();
    if titel.is_empty() { return Err(Fehler::eingabe("Gib einen Titel ein.")); }
    m.db.tu("UPDATE lernzettel SET titel = ? WHERE id = ?", params![titel, id])?;
    OK
}

#[derive(Deserialize)]
pub struct FuerAlle { freigegeben: bool }

pub async fn freigeben(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(f): Json<FuerAlle>) -> Leer {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    let vorher = crate::freigabe::zugang(&t, id)?;
    t.execute("UPDATE lernzettel SET freigegeben = ? WHERE id = ?", params![f.freigegeben, id])?;
    let fotos = crate::freigabe::neu_dabei(&t, id, &vorher)?;
    t.commit()?;
    crate::abschrift::fotos_weg(&m, &fotos);
    OK
}

pub async fn zettel_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    m.db.tu("DELETE FROM auftraege WHERE status != 'laeuft' AND (art = 'probearbeit' AND ziel = ?1 OR art IN ('bebildern', 'hilfen') AND ziel IN (SELECT id FROM zettel WHERE ganz = ?1))", [id])?;
    m.db.tu("DELETE FROM lernzettel WHERE id = ?", [id])?;
    OK
}

pub async fn export(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<impl IntoResponse> {
    let k = zettel_kurz(&m, &n, id)?;
    if !k.lesen { return Err(Fehler::fehlt()); }
    Ok(([(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"Lernzettel_{}.html\"", dateiname(&k.titel)))], export::html(&k, &kapitel_fuer(&m, &k)?)))
}

fn dateiname(titel: &str) -> String {
    titel.replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('Ä', "Ae").replace('Ö', "Oe").replace('Ü', "Ue").replace('ß', "ss")
        .chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(60).collect()
}

// ── Üben ──────────────────────────────────────────────────────────────────

pub async fn antwort(State(m): State<Mitte>, n: Nutzer, Json(a): Json<Antwort>) -> Leer {
    let (ganz, inhalt) = m.db.eins("SELECT ganz, inhalt FROM zettel WHERE id = ?", [a.frage.zettel], |r| Ok((r.get::<_, i64>(0)?, aus_json::<Inhalt>(&r.get::<_, String>(1)?))))?.ok_or_else(Fehler::fehlt)?;
    if !zettel_kurz(&m, &n, ganz)?.quiz { return Err(Fehler::fehlt()); }
    if !inhalt.fragen.iter().any(|f| f.id == a.frage.frage) { return Err(Fehler::fehlt()); }
    let alt = karten(&m, n.0.id)?.get(&a.frage).copied().unwrap_or_default();
    if a.bewertung.is_some_and(|b| !(1..=4).contains(&b)) { return Err(Fehler::eingabe("Ungültige Bewertung.")); }
    let neu = match a.bewertung { Some(b) => alt.nach_bewertung(b, heute()), None => alt.nach_antwort(a.richtig, heute()) };
    m.db.tu("INSERT OR REPLACE INTO karten VALUES (?, ?, ?, ?, ?)", params![n.0.id, a.frage.zettel, a.frage.frage, neu.fach, heute().to_string()])?;
    lernen::benutzt(&m, n.0.id, &[ganz])?;
    OK
}

/// Eigener Stand zu allen sichtbaren Lernzetteln.
pub async fn fortschritt(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<ZettelStand>>> {
    Ok(Json(sichtbare(&m, &n)?.into_iter().map(|z| stand_zu(&m, &n, z)).collect::<R<_>>()?))
}

pub fn stand_zu(m: &Mitte, n: &Nutzer, z: ZettelKurz) -> R<ZettelStand> {
    let k = karten(m, n.0.id)?;
    let da: Vec<Kartenstand> = kapitel_fuer(m, &z)?.iter().flat_map(|c| c.inhalt.fragen.iter().filter_map(|f| k.get(&FrageRef { zettel: c.id, frage: f.id }).copied()).collect::<Vec<_>>()).collect();
    let zahl = |f: &dyn Fn(&Kartenstand) -> bool| da.iter().filter(|x| f(x)).count() as u32;
    let noten = m.db.alle(&format!("SELECT b.id, b.abgegeben, b.punkte, b.am, p.aufgaben FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit JOIN lernzettel z ON z.id = p.zettel WHERE z.id = ?2 AND b.nutzer = ?1 AND b.abgegeben AND p.pfad IS NULL AND {} ORDER BY b.id DESC LIMIT 5", probe_sichtbar("p")), [n.0.id, z.id],
        |r| Ok(BearbeitungKurz { id: r.get(0)?, abgegeben: r.get(1)?, note: note_aus(&aus_json::<Vec<Option<f64>>>(&r.get::<_, String>(2)?), &aus_json::<Vec<Aufgabe>>(&r.get::<_, String>(4)?)), am: r.get(3)? }))?;
    Ok(ZettelStand { gewusst: zahl(&|x| x.fach > 0), sicher: zahl(&|x| x.fach >= 3), faellig: zahl(&|x| x.faellig(heute())), id: z.id, titel: z.titel, fach: z.fach, fragen: z.fragen, noten })
}

#[derive(Deserialize)]
pub struct Quiz { richtig: u32, gesamt: u32 }

pub async fn quiz(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(q): Json<Quiz>) -> Leer {
    if !zettel_kurz(&m, &n, id)?.quiz { return Err(Fehler::fehlt()); }
    if q.gesamt == 0 || q.gesamt > 1000 || q.richtig > q.gesamt { return Err(Fehler::eingabe("Ungültiges Ergebnis.")); }
    m.db.tu("INSERT INTO quiz (nutzer, zettel, richtig, gesamt, am) VALUES (?, ?, ?, ?, ?)", params![n.0.id, id, q.richtig, q.gesamt, jetzt()])?;
    lernen::benutzt(&m, n.0.id, &[id])?;
    OK
}

// ── Probearbeiten ─────────────────────────────────────────────────────────

pub async fn probearbeit_neu(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    if m.db.zahl("SELECT count(*) FROM lernzettel WHERE id = ?", [id])? == 0 { return Err(Fehler::fehlt()); }
    if m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'probearbeit' AND ziel = ? AND status IN ('wartet', 'laeuft')", [id])? > 0 { return Err(Fehler::eingabe("Es wird schon eine Probearbeit geschrieben.")); }
    ki::beauftrage(&m, "probearbeit", None, id)?;
    OK
}

/// Note erst, wenn zu jeder Aufgabe Punkte eingetragen sind.
fn note_aus(punkte: &[Option<f64>], aufgaben: &[Aufgabe]) -> Option<f64> {
    if punkte.len() != aufgaben.len() { return None; }
    let hat: Option<f64> = punkte.iter().copied().sum();
    note(hat?, aufgaben.iter().map(|a| f64::from(a.punkte)).sum())
}

pub fn bearbeitung(m: &Mitte, n: &Nutzer, id: i64) -> R<Bearbeitung> {
    let mut b = m.db.eins(&format!("SELECT b.id, p.zettel, p.titel, z.klasse, p.schwer, p.minuten, p.aufgaben, b.antworten, b.punkte, b.abgegeben, b.feedback,
        (SELECT status FROM auftraege WHERE art = 'korrektur' AND ziel = b.id ORDER BY id DESC LIMIT 1)
        FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit JOIN lernzettel z ON z.id = p.zettel WHERE b.id = ?2 AND b.nutzer = ?1 AND {}", arbeit_sichtbar()), [n.0.id, id], |r| {
        Ok(Bearbeitung { id: r.get(0)?, zettel: r.get(1)?, thema: r.get(2)?, klasse: r.get(3)?, schwer: r.get(4)?, minuten: r.get(5)?, aufgaben: aus_json(&r.get::<_, String>(6)?),
            antworten: aus_json(&r.get::<_, String>(7)?), punkte: aus_json(&r.get::<_, String>(8)?), abgegeben: r.get(9)?, note: None,
            korrektur: match (r.get::<_, Option<String>>(10)?, r.get::<_, Option<String>>(11)?.as_deref()) { (Some(_), _) => Korrektur::Fertig, (_, Some("wartet" | "laeuft")) => Korrektur::Wartet, (_, Some("fehler")) => Korrektur::Fehler, _ => Korrektur::Keine },
            feedback: r.get::<_, Option<String>>(10)?.map(|f| aus_json(&f)).unwrap_or_default() })
    })?.ok_or_else(Fehler::fehlt)?;
    b.note = note_aus(&b.punkte, &b.aufgaben);
    if !b.abgegeben { for a in &mut b.aufgaben { a.loesung.clear(); } }
    Ok(b)
}

/// Öffnet die angefangene Arbeit oder beginnt eine neue.
pub async fn probearbeit_start(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> { beginne(&m, &n, id) }

pub fn beginne(m: &Mitte, n: &Nutzer, id: i64) -> R<Json<Bearbeitung>> {
    let aufgaben = m.db.eins(&format!("SELECT p.aufgaben FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel WHERE p.id = ?2 AND (p.pfad IS NULL OR p.pfad IN (SELECT id FROM pfade WHERE nutzer = ?1)) AND {}", arbeit_sichtbar()), [n.0.id, id], |r| r.get::<_, String>(0))?.ok_or_else(Fehler::fehlt)?;
    let b = match m.db.eins("SELECT id FROM bearbeitungen WHERE probearbeit = ? AND nutzer = ? AND NOT abgegeben", [id, n.0.id], |r| r.get(0))? {
        Some(b) => b,
        None => {
            let zahl = aus_json::<Vec<Aufgabe>>(&aufgaben).len();
            m.db.neu("INSERT INTO bearbeitungen (probearbeit, nutzer, antworten, punkte, am) VALUES (?, ?, ?, ?, ?)", params![id, n.0.id, als_json(&vec![""; zahl]), als_json(&vec![None::<f64>; zahl]), jetzt()])?
        }
    };
    Ok(Json(bearbeitung(m, n, b)?))
}

pub async fn bearbeitung_eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> { Ok(Json(bearbeitung(&m, &n, id)?)) }

/// Die Aufgaben als PDF mit Platz zum Schreiben, nie mit Lösungen.
pub async fn probe_pdf(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<impl IntoResponse> {
    let b = bearbeitung(&m, &n, id)?;
    let fach: String = m.db.eins("SELECT fach FROM lernzettel WHERE id = ?", [b.zettel], |r| r.get(0))?.ok_or_else(Fehler::fehlt)?;
    let name = dateiname(&b.thema);
    let datei = tokio::task::spawn_blocking(move || crate::pdf::probearbeit(&b, &fach, ki::rechnet(&fach))).await.map_err(|_| Fehler::intern("PDF"))?.map_err(|e| { eprintln!("PDF: {e}"); Fehler::intern("PDF") })?;
    Ok(([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"Probearbeit_{name}.pdf\""))], datei))
}

pub async fn antworten(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(a): Json<Vec<String>>) -> Leer {
    let b = bearbeitung(&m, &n, id)?;
    if b.abgegeben { return Err(Fehler(StatusCode::CONFLICT, "Diese Arbeit ist schon abgegeben.".into())); }
    if a.len() != b.aufgaben.len() || a.iter().map(String::len).sum::<usize>() > 200_000 { return Err(Fehler::eingabe("Die Antworten passen nicht zur Arbeit.")); }
    m.db.tu("UPDATE bearbeitungen SET antworten = ? WHERE id = ? AND NOT abgegeben", params![als_json(&a), id])?;
    OK
}

pub async fn abgeben(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> {
    bearbeitung(&m, &n, id)?;
    if m.db.tu("UPDATE bearbeitungen SET abgegeben = 1, am = ? WHERE id = ? AND NOT abgegeben", [jetzt(), id])? > 0 && m.ki.eingerichtet() && darf_bewerten(&m, &n) { ki::beauftrage(&m, "korrektur", None, id)?; m.chat.notify_one(); }
    Ok(Json(bearbeitung(&m, &n, id)?))
}

/// So viele Arbeiten bewertet die KI je Mitschüler in 24 Stunden, sonst verbraucht eine Person das Kontingent aller.
const BEWERTUNGEN: usize = 20;

fn darf_bewerten(m: &Mitte, n: &Nutzer) -> bool { n.0.admin || m.zaehler.nimm(n.0.id, "korrektur", &[(86400, BEWERTUNGEN)]).is_ok() }

/// Lässt eine abgegebene Arbeit von der KI bewerten, etwa ältere oder nach einem Fehler.
pub async fn korrektur(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> {
    let b = bearbeitung(&m, &n, id)?;
    if !b.abgegeben { return Err(Fehler::eingabe("Gib die Arbeit zuerst ab.")); }
    if matches!(b.korrektur, Korrektur::Keine | Korrektur::Fehler) {
        if !darf_bewerten(&m, &n) { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, format!("Die KI hat heute schon {BEWERTUNGEN} Arbeiten von dir bewertet. Morgen geht es weiter."))); }
        ki::beauftrage(&m, "korrektur", None, id)?;
        m.chat.notify_one();
    }
    Ok(Json(bearbeitung(&m, &n, id)?))
}

pub async fn punkte(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(p): Json<Vec<Option<f64>>>) -> R<Json<Bearbeitung>> {
    let b = bearbeitung(&m, &n, id)?;
    if !b.abgegeben { return Err(Fehler::eingabe("Gib die Arbeit zuerst ab.")); }
    if p.len() != b.aufgaben.len() || p.iter().zip(&b.aufgaben).any(|(p, a)| p.is_some_and(|p| !(0.0..=f64::from(a.punkte)).contains(&p))) { return Err(Fehler::eingabe("Trage höchstens die erreichbaren Punkte ein.")); }
    m.db.tu("UPDATE bearbeitungen SET punkte = ? WHERE id = ?", params![als_json(&p), id])?;
    Ok(Json(bearbeitung(&m, &n, id)?))
}
