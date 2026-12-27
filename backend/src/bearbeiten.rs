//! Material von Hand ändern: Kapitel, Fragen, Probearbeiten. Es gibt je ein Original, Änderungen gelten sofort für alle.
use crate::auth::{Admin, Nutzer};
use crate::db::{als_json, aus_json, jetzt};
use crate::{Fehler, Mitte, R, api, ki};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::*;
use rusqlite::params;

type Leer = R<StatusCode>;
const OK: Leer = Ok(StatusCode::NO_CONTENT);
/// So viele frühere Fassungen bleiben je Kapitel.
const FASSUNGEN: i64 = 20;

fn lade(m: &Mitte, id: i64) -> R<(String, Inhalt)> {
    m.db.eins("SELECT thema, inhalt FROM zettel WHERE id = ?", [id], |r| Ok((r.get(0)?, aus_json(&r.get::<_, String>(1)?))))?.ok_or_else(Fehler::fehlt)
}

/// Speichert ein Kapitel und hebt die bisherige Fassung auf.
pub fn speichere(m: &Mitte, id: i64, thema: Option<&str>, neu: &Inhalt) -> R<()> {
    let (thema_alt, alt) = lade(m, id)?;
    let thema = thema.unwrap_or(&thema_alt);
    if thema == thema_alt && *neu == alt { return Ok(()); }
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    t.execute("INSERT INTO versionen (kapitel, thema, inhalt, am) SELECT id, thema, inhalt, ? FROM zettel WHERE id = ?", [jetzt(), id])?;
    t.execute("DELETE FROM versionen WHERE kapitel = ?1 AND id NOT IN (SELECT id FROM versionen WHERE kapitel = ?1 ORDER BY id DESC LIMIT ?2)", [id, FASSUNGEN])?;
    t.execute("UPDATE zettel SET thema = ?, inhalt = ? WHERE id = ?", params![thema, als_json(neu), id])?;
    // Tipps zu geänderten Fragen passen nicht mehr.
    for f in &alt.fragen { if !neu.fragen.contains(f) { t.execute("DELETE FROM hilfen WHERE kapitel = ? AND frage = ?", [id, i64::from(f.id)])?; } }
    t.commit()?;
    drop(c);
    if neu.fragen.iter().any(|f| !alt.fragen.contains(f)) { ki::beauftrage(m, "hilfen", None, id)?; }
    Ok(())
}

fn zeilen(v: Vec<String>) -> Vec<String> { v.into_iter().map(|z| z.trim().to_string()).filter(|z| !z.is_empty()).collect() }

pub async fn kapitel(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(k): Json<KapitelText>) -> Leer {
    let (_, alt) = lade(&m, id)?;
    if als_json(&k).len() > 200_000 { return Err(Fehler::eingabe("Das Kapitel ist zu lang.")); }
    let thema: String = k.thema.trim().chars().take(200).collect();
    let schritte = zeilen(k.erklaerschritte);
    if thema.is_empty() || k.ueberblick.trim().is_empty() || schritte.is_empty() { return Err(Fehler::eingabe("Thema, Überblick und mindestens ein Erklärschritt dürfen nicht leer sein.")); }
    // Grafiken und Beispiele wandern mit ihrem Schritt. Bei gleicher Anzahl wurde nur der Text geändert.
    let wohin = |s: usize| schritte.iter().position(|x| Some(x) == alt.erklaerschritte.get(s)).or_else(|| (schritte.len() == alt.erklaerschritte.len()).then_some(s));
    let abbildungen = alt.abbildungen.iter().filter_map(|a| Some(Abbildung { schritt: wohin(a.schritt)?, ..a.clone() })).collect();
    let muster = alt.muster.iter().map(|d| Darstellung { schritt: wohin(d.schritt).unwrap_or(0), ..d.clone() }).collect();
    let beispiele = alt.beispiele.iter().filter_map(|b| Some(Beispiel { schritt: wohin(b.schritt)?, ..b.clone() })).collect();
    // Neue Fragen bekommen eine nie benutzte Nummer, sonst erben sie den Lernstand einer gelöschten.
    let mut naechste = alt.fragen.iter().map(|f| f.id + 1).max().unwrap_or(0).max(m.db.zahl("SELECT coalesce(max(frage) + 1, 0) FROM karten WHERE zettel = ?", [id])? as u32)
        .max(m.db.zahl("SELECT coalesce(max(json_extract(f.value, '$.id')) + 1, 0) FROM versionen v, json_each(v.inhalt, '$.fragen') f WHERE v.kapitel = ?", [id])? as u32);
    let mut fragen = Vec::<Frage>::new();
    for mut f in k.fragen {
        f.stufe = f.stufe.clamp(1, 3);
        f.falsch = zeilen(f.falsch);
        if !f.brauchbar() { return Err(Fehler::eingabe(&format!("Die Frage „{}“ braucht eine richtige und mindestens zwei verschiedene falsche Antworten.", f.frage))); }
        if !alt.fragen.iter().any(|a| a.id == f.id) || fragen.iter().any(|x| x.id == f.id) { f.id = naechste; naechste += 1; }
        fragen.push(f);
    }
    let neu = Inhalt { ueberblick: k.ueberblick.trim().into(), kernpunkte: zeilen(k.kernpunkte), begriffe: zeilen(k.begriffe), erklaerschritte: schritte, hinweis: k.hinweis.trim().into(), fragen, abbildungen, beispiele, muster, ..alt };
    speichere(&m, id, Some(&thema), &neu)?;
    OK
}

pub async fn versionen(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<Vec<Version>>> {
    Ok(Json(m.db.alle("SELECT id, am, thema, inhalt FROM versionen WHERE kapitel = ? ORDER BY id DESC", [id],
        |r| Ok(Version { id: r.get(0)?, am: r.get(1)?, thema: r.get(2)?, anfang: aus_json::<Inhalt>(&r.get::<_, String>(3)?).ueberblick.chars().take(120).collect() }))?))
}

pub async fn zurueckholen(State(m): State<Mitte>, _: Admin, Path((id, version)): Path<(i64, i64)>) -> Leer {
    let (thema, inhalt) = m.db.eins("SELECT thema, inhalt FROM versionen WHERE id = ? AND kapitel = ?", [version, id], |r| Ok((r.get::<_, String>(0)?, aus_json::<Inhalt>(&r.get::<_, String>(1)?))))?.ok_or_else(Fehler::fehlt)?;
    speichere(&m, id, Some(&thema), &inhalt)?;
    OK
}

/// Tipps und Erklärung zu einer Quizfrage. Leer, solange die KI sie noch nicht geschrieben hat.
pub async fn hilfe(State(m): State<Mitte>, n: Nutzer, Path((id, frage)): Path<(i64, u32)>) -> R<Json<Hilfe>> {
    let ganz = m.db.eins("SELECT ganz FROM zettel WHERE id = ?", [id], |r| r.get(0))?.ok_or_else(Fehler::fehlt)?;
    if !api::zettel_kurz(&m, &n, ganz)?.quiz { return Err(Fehler::fehlt()); }
    Ok(Json(m.db.eins("SELECT inhalt FROM hilfen WHERE kapitel = ? AND frage = ?", params![id, frage], |r| r.get::<_, String>(0))?.map(|h| aus_json(&h)).unwrap_or_default()))
}

// ── Probearbeiten ─────────────────────────────────────────────────────────

/// Selbst bestellte Arbeiten sieht auch der Admin nicht.
fn lade_probe(m: &Mitte, id: i64) -> R<(String, Vec<Aufgabe>)> {
    m.db.eins("SELECT titel, aufgaben FROM probearbeiten WHERE id = ? AND pfad IS NULL AND nutzer IS NULL", [id], |r| Ok((r.get(0)?, aus_json(&r.get::<_, String>(1)?))))?.ok_or_else(Fehler::fehlt)
}

pub async fn probe(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<ProbearbeitText>> { let (titel, a) = lade_probe(&m, id)?; Ok(Json(ProbearbeitText { titel, aufgaben: a.iter().map(AufgabenText::aus).collect() })) }

pub async fn probe_aendern(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(p): Json<ProbearbeitText>) -> Leer {
    let (_, alt) = lade_probe(&m, id)?;
    let titel: String = p.titel.trim().chars().take(120).collect();
    if titel.is_empty() || p.aufgaben.len() != alt.len() { return Err(Fehler::eingabe("Die Arbeit braucht einen Titel und alle ihre Aufgaben.")); }
    let mut neu = alt.clone();
    let mut w = Wuerfel(rand::random());
    for (a, t) in neu.iter_mut().zip(&p.aufgaben) { t.uebernimm(a, &mut w).map_err(|f| Fehler::eingabe(&f))?; }
    // Antworten und Punkte gehören zu einer Aufgabe an ihrem Platz.
    let gleich = neu.iter().zip(&alt).all(|(a, b)| a.punkte == b.punkte && (a.form == b.form || a.form == Form::Frei));
    let zusammengesetzt = m.db.alle("SELECT p.id, p.aufgaben FROM probearbeiten p, json_each(p.quellen) j WHERE j.value = ?", [id], |r| Ok((r.get::<_, i64>(0)?, aus_json::<Vec<Aufgabe>>(&r.get::<_, String>(1)?))))?;
    let begonnen = m.db.zahl("SELECT count(*) FROM bearbeitungen WHERE probearbeit = ?1 OR probearbeit IN (SELECT p.id FROM probearbeiten p, json_each(p.quellen) j WHERE j.value = ?1)", [id])? > 0;
    if begonnen && !gleich { return Err(Fehler(StatusCode::CONFLICT, "Diese Arbeit hat schon jemand begonnen. Ändern lassen sich nur noch Texte und Erklärungen, nicht Punkte und Antworten zum Ankreuzen oder Zuordnen.".into())); }
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    t.execute("UPDATE probearbeiten SET titel = ?, aufgaben = ? WHERE id = ?", params![titel, als_json(&neu), id])?;
    for (z, mut aufgaben) in zusammengesetzt {
        // Mit anderer Anzahl setzt der Lernpfad seine Arbeit beim nächsten Öffnen neu zusammen.
        if !gleich { t.execute("DELETE FROM probearbeiten WHERE id = ?", [z])?; continue; }
        for a in &mut aufgaben { if let Some(i) = alt.iter().position(|x| x == a) { *a = neu[i].clone(); } }
        t.execute("UPDATE probearbeiten SET aufgaben = ? WHERE id = ?", params![als_json(&aufgaben), z])?;
    }
    t.commit()?;
    OK
}

/// Löscht die Arbeit und alle Bearbeitungen dazu.
pub async fn probe_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    m.db.tu("DELETE FROM probearbeiten WHERE id = ?1 AND pfad IS NULL AND nutzer IS NULL OR id IN (SELECT p.id FROM probearbeiten p, json_each(p.quellen) j WHERE j.value = ?1)", [id])?;
    OK
}
