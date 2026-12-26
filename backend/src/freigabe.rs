//! Freigabe eines ganzen Lernzettels an Personen und Personengruppen.
//!
//! Gespeichert werden immer die Personen, nie die Gruppe als solche: Wer später in eine Gruppe kommt oder sie verlässt, ändert damit keine bestehende Freigabe.
//! Aus welcher Gruppe jemand kam, steht nur zum Nachsehen in `freigabe_herkunft`. Die Rechte prüft `api.rs` allein über `freigabe_nutzer`.
use crate::auth::Admin;
use crate::db::jetzt;
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::*;
use rusqlite::{Connection, params};
use std::collections::{BTreeMap, BTreeSet};

type Leer = R<StatusCode>;

pub fn teil(s: &str) -> Teil { match s { "lesen" => Teil::Lesen, "quiz" => Teil::Quiz, _ => Teil::Probe } }

/// Hält die jetzigen Mitglieder einer Gruppe als Empfänger fest. Liefert, wie viele es sind.
pub fn mitglieder_festhalten(c: &Connection, freigabe: i64, gruppe: i64, am: i64) -> rusqlite::Result<usize> {
    let n = c.execute("INSERT OR IGNORE INTO freigabe_nutzer (freigabe, nutzer, einzeln, seit) SELECT ?, nutzer, 0, ? FROM gruppen_nutzer WHERE gruppe = ?", [freigabe, am, gruppe])?;
    c.execute("INSERT OR IGNORE INTO freigabe_herkunft (freigabe, nutzer, gruppe, name) SELECT ?, x.nutzer, g.id, g.name FROM gruppen_nutzer x JOIN gruppen g ON g.id = x.gruppe WHERE g.id = ?", [freigabe, gruppe])?;
    Ok(n)
}

/// Wer den Lernzettel oder einen Teil davon gerade sieht, auf welchem Weg auch immer. Ohne den Admin.
pub fn zugang(c: &Connection, zettel: i64) -> rusqlite::Result<BTreeSet<i64>> {
    c.prepare(&format!("SELECT wer.id FROM nutzer wer, lernzettel z WHERE NOT wer.admin AND z.id = ?1 AND {}", crate::api::SICHTBAR.replace("?1", "wer.id")))?.query_map([zettel], |r| r.get(0))?.collect()
}

/// Wer den Lernzettel neu bekommt, fängt bei null an, auch wenn er ihn früher schon einmal hatte. Wer ihn durchgehend sieht, behält seinen Stand.
/// `vorher`: der `zugang` vor der Änderung. Liefert Fotos, die nach dem Abschluss mit `abschrift::fotos_weg` zu löschen sind.
pub fn neu_dabei(c: &Connection, zettel: i64, vorher: &BTreeSet<i64>) -> rusqlite::Result<Vec<i64>> {
    let mut fotos = vec![];
    for n in zugang(c, zettel)?.difference(vorher) {
        fotos.extend(crate::lernen::von_vorn(c, *n, zettel)?);
        crate::anfragen::jetzt_frei(c, *n, zettel)?;
    }
    Ok(fotos)
}

/// Status aller Lernzettel für die Übersicht des Admins. Nicht freigegebene fehlen.
pub fn staende(m: &Mitte) -> R<BTreeMap<i64, FreigabeStand>> {
    let mut alle: BTreeMap<i64, FreigabeStand> = BTreeMap::new();
    for z in m.db.alle("SELECT id FROM lernzettel WHERE freigegeben", [], |r| r.get(0))? { alle.entry(z).or_default().alle = true; }
    for (z, n) in m.db.alle("SELECT a.zettel, count(DISTINCT a.nutzer) FROM (SELECT f.zettel, x.nutzer FROM freigaben f JOIN freigabe_nutzer x ON x.freigabe = f.id WHERE f.zurueck IS NULL
        UNION ALL SELECT l.zettel, n.nutzer FROM link_zettel l JOIN link_nutzer n ON n.link = l.link) a JOIN nutzer u ON u.id = a.nutzer AND NOT u.admin GROUP BY a.zettel", [], |r| Ok((r.get(0)?, r.get(1)?)))? { alle.entry(z).or_default().personen = n; }
    // Nur wenn alle über Gruppen ausgewählt wurden, zählt die Übersicht Gruppen.
    for (z, n) in m.db.alle("SELECT f.zettel, count(DISTINCT coalesce(g.name, h.name)) FROM freigaben f JOIN freigabe_nutzer x ON x.freigabe = f.id LEFT JOIN freigabe_herkunft h ON h.freigabe = x.freigabe AND h.nutzer = x.nutzer LEFT JOIN gruppen g ON g.id = h.gruppe
        WHERE f.zurueck IS NULL GROUP BY f.zettel HAVING max(x.einzeln) = 0", [], |r| Ok((r.get(0)?, r.get(1)?)))? { alle.entry(z).or_default().gruppen = n; }
    for z in m.db.alle("SELECT DISTINCT zettel FROM link_zettel", [], |r| r.get(0))? { let s = alle.entry(z).or_default(); s.link = true; s.gruppen = 0; }
    Ok(alle)
}

/// Wer den Lernzettel sieht, seit wann und warum.
pub async fn zeige(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<ZettelFreigabe>> {
    let (titel, alle): (String, bool) = m.db.eins("SELECT titel, freigegeben FROM lernzettel WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?)))?.ok_or_else(Fehler::fehlt)?;
    let mut wer: BTreeMap<i64, Empfaenger> = BTreeMap::new();
    let neu = |id: i64, name: String| Empfaenger { id, name, seit: None, einzeln: false, gruppen: vec![], link: None, teile: vec![] };
    let mut ganz: BTreeSet<i64> = BTreeSet::new();
    for (n, name, art, seit, einzeln) in m.db.alle("SELECT n.id, n.name, f.art, x.seit, x.einzeln FROM freigaben f JOIN freigabe_nutzer x ON x.freigabe = f.id JOIN nutzer n ON n.id = x.nutzer WHERE f.zettel = ? AND f.zurueck IS NULL AND NOT n.admin", [id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, bool>(4)?)))? {
        let e = wer.entry(n).or_insert_with(|| neu(n, name));
        e.seit = Some(e.seit.map_or(seit, |s| s.min(seit)));
        e.einzeln |= einzeln;
        if art == "alles" { ganz.insert(n); } else if !e.teile.contains(&teil(&art)) { e.teile.push(teil(&art)); }
    }
    for (n, g) in m.db.alle("SELECT DISTINCT h.nutzer, coalesce(g.name, h.name) FROM freigabe_herkunft h JOIN freigaben f ON f.id = h.freigabe LEFT JOIN gruppen g ON g.id = h.gruppe WHERE f.zettel = ? AND f.zurueck IS NULL ORDER BY 2", [id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? { if let Some(e) = wer.get_mut(&n) { e.gruppen.push(g); } }
    for (n, name, link) in m.db.alle("SELECT n.id, n.name, l.link FROM link_zettel l JOIN link_nutzer x ON x.link = l.link JOIN nutzer n ON n.id = x.nutzer WHERE l.zettel = ? AND NOT n.admin", [id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? { wer.entry(n).or_insert_with(|| neu(n, name)).link = Some(link); ganz.insert(n); }
    if alle {
        for (n, name) in m.db.alle("SELECT id, name FROM nutzer WHERE NOT admin AND status != 'wartet'", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? { wer.entry(n).or_insert_with(|| neu(n, name)); ganz.insert(n); }
    }
    for n in ganz { if let Some(e) = wer.get_mut(&n) { e.teile.clear(); } }
    let mut empfaenger: Vec<_> = wer.into_values().collect();
    empfaenger.sort_by_key(|e| e.name.to_lowercase());
    let (erstellt, bearbeitet) = m.db.eins("SELECT min(erstellt), max(bearbeitet) FROM freigaben WHERE zettel = ? AND zurueck IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?)))?.unwrap_or_default();
    Ok(Json(ZettelFreigabe { titel, alle, links: m.db.alle("SELECT link FROM link_zettel WHERE zettel = ? ORDER BY link", [id], |r| r.get(0))?, erstellt, bearbeitet, empfaenger, stand: staende(&m)?.remove(&id).unwrap_or_default() }))
}

/// Alles andere, worüber jemand den Zettel sieht: einzelne Teile an Gruppen, Links und „für alle“. Liefert, ob es etwas gab.
fn andere_wege_beenden(c: &Connection, zettel: i64, am: i64) -> rusqlite::Result<bool> {
    let teile = c.execute("UPDATE freigaben SET zurueck = ? WHERE zettel = ? AND zurueck IS NULL AND art != 'alles'", [am, zettel])?;
    let links = c.execute("DELETE FROM link_zettel WHERE zettel = ?", [zettel])?;
    let alle = c.execute("UPDATE lernzettel SET freigegeben = 0 WHERE id = ? AND freigegeben", [zettel])?;
    Ok(teile + links + alle > 0)
}

/// Gibt den ganzen Lernzettel genau diesen Personen frei, neu oder als Änderung. Danach sieht ihn sonst niemand mehr.
pub async fn setze(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(w): Json<FreigabeWahl>) -> Leer {
    // Als Menge: Wer einzeln und über Gruppen ausgewählt ist, zählt einmal.
    let personen: BTreeSet<i64> = w.personen.iter().copied().collect();
    if personen.is_empty() { return Err(Fehler::eingabe("Wähle mindestens eine Person.")); }
    let am = jetzt();
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    if t.query_row("SELECT count(*) FROM lernzettel WHERE id = ?", [id], |r| r.get::<_, i64>(0))? == 0 { return Err(Fehler::fehlt()); }
    for p in &personen {
        if t.query_row("SELECT count(*) FROM nutzer WHERE id = ? AND NOT admin AND status != 'wartet'", [p], |r| r.get::<_, i64>(0))? == 0 { return Err(Fehler::eingabe("Ein ausgewähltes Konto gibt es nicht mehr. Öffne die Auswahl neu.")); }
    }
    let vorher = zugang(&t, id)?;
    let da: Option<i64> = t.query_row("SELECT max(id) FROM freigaben WHERE zettel = ? AND art = 'alles' AND zurueck IS NULL", [id], |r| r.get(0))?;
    let (freigabe, mut geaendert) = match da {
        Some(f) => (f, false),
        None => {
            // Löst diese Freigabe Teile ab, bleibt deren Datum stehen, und sie gilt als bearbeitet.
            let alt: Option<i64> = t.query_row("SELECT min(erstellt) FROM freigaben WHERE zettel = ? AND zurueck IS NULL", [id], |r| r.get(0))?;
            t.execute("INSERT INTO freigaben (ziel, art, zettel, erstellt) VALUES ('', 'alles', ?, ?)", [id, alt.unwrap_or(am)])?;
            (t.last_insert_rowid(), alt.is_some())
        }
    };
    let bisher: BTreeSet<i64> = t.prepare("SELECT nutzer FROM freigabe_nutzer WHERE freigabe = ?")?.query_map([freigabe], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for p in bisher.difference(&personen) { t.execute("DELETE FROM freigabe_nutzer WHERE freigabe = ? AND nutzer = ?", [freigabe, *p])?; geaendert = true; }
    for p in personen.difference(&bisher) {
        geaendert |= da.is_some();
        let seit: Option<i64> = t.query_row("SELECT min(x.seit) FROM freigabe_nutzer x JOIN freigaben f ON f.id = x.freigabe WHERE f.zettel = ? AND f.zurueck IS NULL AND x.nutzer = ?", [id, *p], |r| r.get(0))?;
        t.execute("INSERT INTO freigabe_nutzer (freigabe, nutzer, einzeln, seit) VALUES (?, ?, 0, ?)", [freigabe, *p, seit.unwrap_or(am)])?;
        // Herkunft: aus abgelösten Teilen und aus den gerade gewählten Gruppen, nach dem Stand von jetzt.
        t.execute("INSERT OR IGNORE INTO freigabe_herkunft (freigabe, nutzer, gruppe, name) SELECT ?1, h.nutzer, h.gruppe, h.name FROM freigabe_herkunft h JOIN freigaben f ON f.id = h.freigabe WHERE f.zettel = ?2 AND f.zurueck IS NULL AND h.nutzer = ?3", [freigabe, id, *p])?;
        for g in &w.gruppen { t.execute("INSERT OR IGNORE INTO freigabe_herkunft (freigabe, nutzer, gruppe, name) SELECT ?, x.nutzer, g.id, g.name FROM gruppen_nutzer x JOIN gruppen g ON g.id = x.gruppe WHERE g.id = ? AND x.nutzer = ?", [freigabe, *g, *p])?; }
        t.execute("UPDATE freigabe_nutzer SET einzeln = ?3 OR NOT EXISTS (SELECT 1 FROM freigabe_herkunft WHERE freigabe = ?1 AND nutzer = ?2) WHERE freigabe = ?1 AND nutzer = ?2", params![freigabe, p, w.einzeln.contains(p)])?;
    }
    geaendert |= andere_wege_beenden(&t, id, am)? && da.is_some();
    if geaendert { t.execute("UPDATE freigaben SET bearbeitet = ? WHERE id = ?", [am, freigabe])?; }
    let fotos = neu_dabei(&t, id, &vorher)?;
    t.commit()?;
    crate::abschrift::fotos_weg(&m, &fotos);
    Ok(StatusCode::NO_CONTENT)
}

/// Nimmt alles zurück. Der Zettel bleibt. Was die Personen damit gemacht haben, verschwindet erst, wenn sie ihn neu bekommen.
pub async fn beende(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    let am = jetzt();
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    if t.query_row("SELECT count(*) FROM lernzettel WHERE id = ?", [id], |r| r.get::<_, i64>(0))? == 0 { return Err(Fehler::fehlt()); }
    t.execute("UPDATE freigaben SET zurueck = ? WHERE zettel = ? AND zurueck IS NULL AND art = 'alles'", [am, id])?;
    andere_wege_beenden(&t, id, am)?;
    t.commit()?;
    Ok(StatusCode::NO_CONTENT)
}
