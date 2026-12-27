//! Der Bereich „Lernen“: Zu jedem Lernzettel gibt es Quiz und Probearbeiten. Einen Lernpfad plant jede Person selbst.
//! Wer `BEHALTEN_TAGE` lang nicht damit lernt, bei dem räumt die App Lernpfad und Kartenstand weg.
use crate::api;
use crate::pfad::{pfad_ganz, pfad_roh};
use crate::auth::Nutzer;
use crate::db::{als_json, heute, jetzt};
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::extract::{Path, State};
use gemeinsam::*;
use rusqlite::params;

pub const TAG: i64 = 86400;

/// Die Person lernt gerade mit diesen Lernzetteln: Ihre Frist beginnt von vorn.
pub fn benutzt(m: &Mitte, nutzer: i64, zettel: &[i64]) -> R<()> {
    for z in zettel { m.db.tu("INSERT INTO lernstoff (nutzer, zettel, benutzt) VALUES (?, ?, ?) ON CONFLICT DO UPDATE SET benutzt = excluded.benutzt, weg = 0", [nutzer, *z, jetzt()])?; }
    Ok(())
}

/// Der eigene Lernpfad zu einem ganzen Lernzettel; fehlt er, entsteht er. Nur aufrufen, wenn die Person ihn plant oder schon hat.
/// Ohne Termin plant er zehn Tage.
pub fn auto_pfad(m: &Mitte, nutzer: i64, zettel: i64, titel: &str) -> R<i64> {
    let kapitel = als_json(&m.db.alle("SELECT id FROM zettel WHERE ganz = ? ORDER BY id", [zettel], |r| r.get::<_, i64>(0))?);
    let such = || m.db.eins("SELECT id, zettel FROM pfade WHERE nutzer = ? AND auto = ?", [nutzer, zettel], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)));
    if such()?.is_none() {
        // Öffnet dieselbe Person zwei Fenster, legt nur eins den Pfad an.
        m.db.tu("INSERT OR IGNORE INTO pfade (nutzer, titel, datum, ziel, zettel, erstellt, auto, termin, benutzt) VALUES (?, ?, ?, 2, ?, ?, ?, 0, ?)",
            params![nutzer, titel, ohne_termin().to_string(), kapitel, jetzt(), zettel, jetzt()])?;
    }
    let (id, da) = such()?.ok_or_else(|| Fehler::intern("Lernpfad anlegen"))?;
    if da != kapitel {
        // Ein Thema kam später dazu.
        m.db.tu("UPDATE pfade SET zettel = ? WHERE id = ?", params![kapitel, id])?;
        m.db.tu("DELETE FROM etappen WHERE pfad = ?", [id])?;
    }
    Ok(id)
}

/// Ohne Termin plant ein Pfad zehn Tage.
pub fn ohne_termin() -> chrono::NaiveDate { heute() + chrono::Duration::days(OHNE_TERMIN_TAGE) }

/// Trägt Termin und Zielnote ein, ohne Datum fällt der Termin weg. Was heute zu wiederholen ist, wird neu berechnet.
pub fn setze_termin(m: &Mitte, pfad: i64, titel: &str, datum: Option<chrono::NaiveDate>, ziel: u8) -> R<()> {
    m.db.tu("UPDATE pfade SET titel = ?, datum = ?, ziel = ?, termin = ? WHERE id = ?", params![titel, datum.unwrap_or_else(ohne_termin).to_string(), ziel, datum.is_some(), pfad])?;
    m.db.tu("DELETE FROM etappen WHERE pfad = ?", [pfad])?;
    crate::termine::gleiche_ab(m, pfad)
}

/// Löscht Lernpfad und Kartenstände einer Person zu einem Lernzettel. Lernzettel, Probearbeiten, Quizrunden und der Lernstand je Thema bleiben.
pub fn raeume(m: &Mitte, nutzer: i64, zettel: i64) -> R<()> {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    t.execute("DELETE FROM pfade WHERE nutzer = ? AND auto = ?", [nutzer, zettel])?;
    t.execute("DELETE FROM karten WHERE nutzer = ? AND zettel IN (SELECT id FROM zettel WHERE ganz = ?)", [nutzer, zettel])?;
    t.execute("DELETE FROM quiz WHERE nutzer = ? AND zettel = ?", [nutzer, zettel])?;
    t.execute("INSERT INTO lernstoff (nutzer, zettel, benutzt, weg) VALUES (?, ?, ?, 1) ON CONFLICT DO UPDATE SET weg = 1", [nutzer, zettel, jetzt()])?;
    t.commit()?;
    Ok(())
}

/// Alles, was eine Person mit einem Lernzettel gemacht hat, endgültig löschen: Karten, Quiz, Lernpfad, Probearbeiten und Noten.
/// Arbeiten eines eigenen Lernpfads über mehrere Lernzettel bleiben, weil sie auch zu den anderen gehören. Liefert die Fotos dazu.
pub fn von_vorn(c: &rusqlite::Connection, nutzer: i64, zettel: i64) -> rusqlite::Result<Vec<i64>> {
    const KAPITEL: &str = "(SELECT id FROM zettel WHERE ganz = ?2)";
    // Der eigene Lernpfad und jeder andere, in dem nur dieser Lernzettel steckt.
    let pfade = format!("SELECT id FROM pfade WHERE nutzer = ?1 AND (auto = ?2 OR json_array_length(zettel) > 0 AND NOT EXISTS (SELECT 1 FROM json_each(pfade.zettel) WHERE value NOT IN {KAPITEL}))");
    let arbeiten = format!("SELECT b.id FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE b.nutzer = ?1 AND (p.zettel = ?2 AND p.pfad IS NULL AND json_array_length(p.mit) < 2 OR p.pfad IN ({pfade}))");
    let wer = [nutzer, zettel];
    let fotos = c.prepare(&format!("SELECT id FROM abschriften WHERE bearbeitung IN ({arbeiten})"))?.query_map(wer, |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    c.execute(&format!("DELETE FROM auftraege WHERE status != 'laeuft' AND (art = 'abschrift' AND ziel IN (SELECT id FROM abschriften WHERE bearbeitung IN ({arbeiten})) OR art = 'korrektur' AND ziel IN ({arbeiten}))"), wer)?;
    c.execute(&format!("DELETE FROM bearbeitungen WHERE id IN ({arbeiten})"), wer)?;
    // Termine gehen mit. Eine echte Note hat die Person selbst eingetragen, die bleibt.
    c.execute(&format!("DELETE FROM termine WHERE note = '' AND dran = '' AND pfad IN ({pfade})"), wer)?;
    c.execute(&format!("DELETE FROM pfade WHERE id IN ({pfade})"), wer)?;
    // In Pfaden über mehrere Lernzettel zählt nur dieser Teil neu, und der Plan entsteht neu. Gelerntes aus anderen Zetteln steht in `gelesen`.
    let andere = format!("SELECT p.id FROM pfade p WHERE p.nutzer = ?1 AND EXISTS (SELECT 1 FROM json_each(p.zettel) WHERE value IN {KAPITEL})");
    for tabelle in ["etappen", "stationen", "durchgaenge"] { c.execute(&format!("DELETE FROM {tabelle} WHERE pfad IN ({andere})"), wer)?; }
    c.execute(&format!("UPDATE pfade SET plan = '[]' WHERE id IN ({andere})"), wer)?;
    c.execute(&format!("DELETE FROM gelesen WHERE pfad IN ({andere}) AND zettel IN {KAPITEL}"), wer)?;
    c.execute(&format!("DELETE FROM karten WHERE nutzer = ?1 AND zettel IN {KAPITEL}"), wer)?;
    c.execute("DELETE FROM quiz WHERE nutzer = ? AND zettel = ?", wer)?;
    c.execute(&format!("DELETE FROM leistungen WHERE nutzer = ?1 AND kapitel IN {KAPITEL}"), wer)?;
    c.execute("DELETE FROM runden WHERE nutzer = ?1 AND EXISTS (SELECT 1 FROM json_each(runden.zettel) WHERE value = ?2)", wer)?;
    c.execute("DELETE FROM probearbeiten WHERE nutzer = ?1 AND zettel = ?2 AND json_array_length(mit) < 2", wer)?;
    c.execute("DELETE FROM lernstoff WHERE nutzer = ? AND zettel = ?", wer)?;
    // Auch der Lesestand auf dem Gerät gilt damit nicht mehr. Nie zweimal derselbe Zeitpunkt.
    c.execute("INSERT INTO neustart (nutzer, zettel, am) VALUES (?, ?, ?) ON CONFLICT DO UPDATE SET am = max(excluded.am, am + 1)", [nutzer, zettel, jetzt()])?;
    Ok(fotos)
}

/// Räumt weg, womit `BEHALTEN_TAGE` lang niemand gelernt hat. Vor einem eingetragenen Termin bleibt alles stehen.
pub fn aufraeumen(m: &Mitte) -> R<()> {
    let (alt, tag) = (jetzt() - BEHALTEN_TAGE * TAG, heute().to_string());
    let faellig = m.db.alle("SELECT l.nutzer, l.zettel FROM lernstoff l WHERE NOT l.weg AND l.benutzt < ? AND NOT EXISTS
        (SELECT 1 FROM pfade p, json_each(p.zettel) j JOIN zettel k ON k.id = j.value WHERE p.nutzer = l.nutzer AND k.ganz = l.zettel AND p.termin AND p.datum >= ?)", params![alt, tag], |r| Ok((r.get(0)?, r.get(1)?)))?;
    for (nutzer, zettel) in faellig { raeume(m, nutzer, zettel)?; }
    // Selbst angelegte Pfade über mehrere Lernzettel. Wer dazu eine Arbeit abgegeben hat, behält sie samt Note.
    m.db.tu("DELETE FROM pfade WHERE auto IS NULL AND benutzt < ? AND datum < ? AND NOT EXISTS (SELECT 1 FROM probearbeiten p JOIN bearbeitungen b ON b.probearbeit = p.id WHERE p.pfad = pfade.id AND b.abgegeben)", params![alt, tag])?;
    Ok(())
}

fn stoff(m: &Mitte, n: &Nutzer, z: ZettelKurz) -> R<LernStoff> {
    let weg = m.db.eins("SELECT weg FROM lernstoff WHERE nutzer = ? AND zettel = ?", [n.0.id, z.id], |r| r.get(0))?.unwrap_or(false);
    let planbar = z.lesen && z.quiz && z.fragen > 0;
    let mut pfad = None;
    if planbar && m.db.zahl("SELECT count(*) FROM pfade WHERE nutzer = ? AND auto = ?", [n.0.id, z.id])? > 0 {
        let id = auto_pfad(m, n.0.id, z.id, &z.titel)?;
        pfad = Some(pfad_ganz(m, n, pfad_roh(m, n, id)?)?.kurz);
    }
    Ok(LernStoff { klasse: z.klasse, weg, planbar, pfad, stand: api::stand_zu(m, n, z)? })
}

pub async fn liste(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<LernStoff>>> {
    Ok(Json(api::sichtbare(&m, &n)?.into_iter().map(|z| stoff(&m, &n, z)).collect::<R<_>>()?))
}

pub async fn eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<LernStoff>> {
    Ok(Json(stoff(&m, &n, api::zettel_kurz(&m, &n, id)?)?))
}
