//! Der Durchgang durch eine Station des Lernpfads: öffnen, jede Antwort festhalten, abschließen. Wer unterbricht, macht später dort weiter.
use crate::auth::Nutzer;
use crate::db::{als_json, aus_json, heute};
use crate::pfad::{Fortgang, Material, pfad_ganz, pfad_roh};
use crate::{Fehler, Mitte, R, api, lernen, runde, stand};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::lernpfad::{self, Schritt, StationsArt};
use gemeinsam::*;
use rusqlite::params;
use std::hash::{DefaultHasher, Hash, Hasher};

/// So viele Sekunden zählt ein Stück höchstens. Wer das Handy weglegt, lernt gerade nicht.
const HOECHSTENS_SEKUNDEN: u32 = 180;

/// Die Wiederholung von heute gehört zum Pfad, nicht zu der Einheit, bei der sie gerade steht.
fn platz(o: StationsOrt) -> u32 { if o.art == StationsArt::Heute { 0 } else { o.einheit } }

fn lade(m: &Mitte, pfad: i64, o: StationsOrt) -> R<Option<(Durchgang, String, String)>> {
    Ok(m.db.eins("SELECT stand, marke, tag FROM durchgaenge WHERE pfad = ? AND einheit = ? AND art = ?", params![pfad, platz(o), o.art.kuerzel()], |r| Ok((aus_json(&r.get::<_, String>(0)?), r.get(1)?, r.get(2)?)))?)
}

/// Eine Übung aus einem offenen Durchgang der Person.
pub fn uebung(m: &Mitte, n: &Nutzer, pfad: i64, o: StationsOrt, stelle: usize) -> R<Uebung> {
    pfad_roh(m, n, pfad)?;
    lade(m, pfad, o)?.ok_or_else(weg)?.0.stuecke.into_iter().nth(stelle).and_then(|s| s.uebung).ok_or_else(Fehler::fehlt)
}

/// Alles, woraus die Durchgänge eines Pfads entstehen.
pub fn stoff<'a>(m: &Mitte, material: &'a Material) -> R<Vec<Kapitelstoff<'a>>> {
    material.kapitel.iter().map(|(z, k)| {
        let vorrat = m.db.alle("SELECT id, aufgabe FROM quizfragen WHERE kapitel = ? ORDER BY id", [k.id], |r| Ok((r.get(0)?, aus_json(&r.get::<_, String>(1)?))))?;
        Ok(Kapitelstoff { id: k.id, inhalt: &k.inhalt, streng: runde::streng(m, *z)?, vorrat })
    }).collect()
}

/// Was in einer Station drankommt. `schritte`: alle Schritte des Pfads.
pub fn stuecke(s: &Station, schritte: &[Schritt], stoff: &[Kapitelstoff], ziel: u8, w: &mut Wuerfel) -> Vec<Stueck> {
    let eigene: Vec<Schritt> = s.schritte.iter().filter_map(|r| schritte.iter().find(|x| x.schritt == *r).cloned()).collect();
    let alte = [&s.auffrischen[..], if eigene.is_empty() { &s.fragen[..] } else { &[] }].concat();
    baue(&eigene, &alte, stoff, lernpfad::stufe_zum_ziel(ziel), w)
}

/// Öffnet eine Station. Ein angefangener Durchgang geht weiter, solange sich der Lernzettel nicht geändert hat.
pub async fn oeffne(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(o): Json<StationsOrt>) -> R<Json<Durchgang>> {
    let p = pfad_ganz(&m, &n, pfad_roh(&m, &n, id)?)?;
    let s = p.einheiten.iter().flat_map(|x| &x.stationen).find(|s| s.einheit == o.einheit && s.art == o.art).ok_or_else(Fehler::fehlt)?;
    if s.stand == StationsStand::Gesperrt { return Err(Fehler(StatusCode::CONFLICT, "Diese Station ist noch gesperrt.".into())); }
    if o.art == StationsArt::Aufgaben { return Err(Fehler::eingabe("Die Probearbeit öffnest du über den Lernpfad.")); }
    let roh = pfad_roh(&m, &n, id)?;
    let l = Fortgang::lade(&m, &n, &roh)?;
    let schritte: Vec<Schritt> = s.schritte.iter().filter_map(|r| l.schritte.iter().find(|x| x.schritt == *r).cloned()).collect();

    let mut h = DefaultHasher::new();
    // Was hier dran war, steht fest. Alte Fragen dürfen sich inzwischen ändern.
    for (_, k) in &l.material.kapitel { if schritte.is_empty() || schritte.iter().any(|s| s.schritt.zettel == k.id) { (k.id, &k.inhalt.erklaerschritte, &k.inhalt.begriffe, als_json(&k.inhalt.fragen)).hash(&mut h); } }
    (roh.ziel, als_json(&s.schritte)).hash(&mut h);
    let (marke, tag) = (format!("{:x}", h.finish()), heute().to_string());
    if let Some((d, m_alt, t_alt)) = lade(&m, id, o)? && m_alt == marke && (o.art != StationsArt::Heute || t_alt == tag) { return Ok(Json(d)); }

    let d = Durchgang { stuecke: stuecke(s, &l.schritte, &stoff(&m, &l.material)?, roh.ziel, &mut Wuerfel(rand::random())), sekunden: 0 };
    if d.stuecke.is_empty() { return Err(Fehler(StatusCode::CONFLICT, "Hier gibt es gerade nichts zu üben.".into())); }
    m.db.tu("INSERT OR REPLACE INTO durchgaenge (pfad, einheit, art, tag, marke, stand) VALUES (?, ?, ?, ?, ?, ?)", params![id, platz(o), o.art.kuerzel(), tag, marke, als_json(&d)])?;
    Ok(Json(d))
}

fn weg() -> Fehler { Fehler(StatusCode::CONFLICT, "Dieser Durchgang ist nicht mehr offen. Öffne die Station noch einmal.".into()) }

/// Hält eine Antwort fest. Ausgewertet wird sie hier noch einmal, die App hat ihr Ergebnis schon gezeigt.
pub async fn antworte(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(a): Json<StueckAntwort>) -> R<StatusCode> {
    pfad_roh(&m, &n, id)?;
    if a.antwort.chars().count() > 4000 { return Err(Fehler::eingabe("Die Antwort ist zu lang.")); }
    let o = StationsOrt { einheit: a.einheit, art: a.art };
    let (stueck, wertung, neu) = {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        let wo = params![id, platz(o), o.art.kuerzel()];
        let mut d: Durchgang = match t.query_row("SELECT stand FROM durchgaenge WHERE pfad = ? AND einheit = ? AND art = ?", wo, |r| r.get::<_, String>(0)) { Ok(s) => aus_json(&s), Err(rusqlite::Error::QueryReturnedNoRows) => return Err(weg()), Err(e) => return Err(e.into()) };
        let neu = d.stuecke.get(a.stelle).is_some_and(|s| s.erst.is_none());
        let wertung = d.antworte(a.stelle, &a.antwort).ok_or_else(weg)?;
        d.sekunden += a.sekunden.min(HOECHSTENS_SEKUNDEN);
        t.execute("UPDATE durchgaenge SET stand = ? WHERE pfad = ? AND einheit = ? AND art = ?", params![als_json(&d), id, platz(o), o.art.kuerzel()])?;
        t.commit()?;
        (d.stuecke.swap_remove(a.stelle), wertung, neu)
    };
    let Some(u) = stueck.uebung else { return Ok(StatusCode::NO_CONTENT) };
    let Some(zettel) = m.db.eins("SELECT ganz FROM zettel WHERE id = ?", [u.aufgabe.kapitel], |r| r.get::<_, i64>(0))? else { return Err(weg()) };
    if !api::zettel_kurz(&m, &n, zettel)?.quiz { return Err(Fehler::fehlt()); }
    // Für den Lernstand zählt der erste Versuch. Der Karteikasten merkt sich auch, wenn es später stimmt.
    if neu { stand::merke(&m, n.0.id, "pfad", 0, &[stand::Neu { kapitel: u.aufgabe.kapitel, frage: u.schluessel, art: u.aufgabe.art(), stufe: u.aufgabe.stufe.clamp(1, 3), anteil: wertung.anteil }])?; }
    if let Some(f) = u.frage && (neu || wertung.stimmt()) { api::karte_beantwortet(&m, n.0.id, f, |k| k.nach_antwort(wertung.stimmt(), heute()))?; }
    lernen::benutzt(&m, n.0.id, &[zettel])?;
    Ok(StatusCode::NO_CONTENT)
}

/// Schließt einen Durchgang ab. Sind noch Fehler offen und zu wenig war auf Anhieb richtig, bleibt er liegen. Bei Wiederholungen zählt der beste Versuch.
pub async fn schliesse(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(o): Json<StationsOrt>) -> R<Json<Abschluss>> {
    let p = pfad_ganz(&m, &n, pfad_roh(&m, &n, id)?)?;
    let (d, ..) = lade(&m, id, o)?.ok_or_else(weg)?;
    if d.naechstes().is_some() { return Err(Fehler(StatusCode::CONFLICT, "Hier fehlen noch Antworten. Öffne die Station noch einmal.".into())); }
    let fehler = d.fehler().len() as u32;
    // Was heute fällig ist, soll am Ende auch sitzen.
    let sterne = if o.art == StationsArt::Heute && fehler > 0 { 0 } else { d.sterne() };
    let aus = Abschluss { sterne, xp: d.xp(), punkte: d.punkte(), sekunden: d.sekunden, fehler };
    if sterne == 0 { return Ok(Json(aus)); }
    if o.art != StationsArt::Heute {
        // Wer Geschafftes wiederholt, verschiebt damit nicht den Tag, an dem es fertig war.
        let schon = p.einheiten.iter().flat_map(|e| &e.stationen).any(|s| s.einheit == o.einheit && s.art == o.art && s.stand == StationsStand::Geschafft);
        let am = if schon { String::new() } else { heute().to_string() };
        m.db.tu("INSERT INTO stationen (pfad, einheit, art, sterne, am) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET sterne = max(sterne, excluded.sterne)", params![id, o.einheit, o.art.kuerzel(), sterne, am])?;
        for r in d.schritte() { m.db.tu("INSERT INTO gelesen (pfad, zettel, schritt, sterne) VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET sterne = max(sterne, excluded.sterne)", params![id, r.zettel, r.schritt, sterne])?; }
    }
    m.db.tu("DELETE FROM durchgaenge WHERE pfad = ? AND einheit = ? AND art = ?", params![id, platz(o), o.art.kuerzel()])?;
    Ok(Json(aus))
}

/// Alle angefangenen Durchgänge eines Pfads: Einheit, Art, Tag und Stand.
pub fn angefangen(m: &Mitte, pfad: i64) -> R<Vec<(u32, StationsArt, String, Durchgang)>> {
    Ok(m.db.alle("SELECT einheit, art, tag, stand FROM durchgaenge WHERE pfad = ?", [pfad], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get::<_, String>(3)?)))?
        .into_iter().filter_map(|(e, a, tag, d)| Some((e, StationsArt::aus(&a)?, tag, aus_json(&d)))).collect())
}
