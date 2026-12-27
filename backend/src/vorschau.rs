//! Vorschau der Nutzeransicht für den Admin.
//!
//! Niemand wird dabei angemeldet. Die Vorschau hat eine eigene Datenbank im Speicher mit einer künstlichen Testperson. Hinein kommen nur Material,
//! Gruppen und Freigaben des gewählten Kontos, nie sein Name, seine Gespräche, Antworten, Ergebnisse oder Einstellungen. Davor laufen dieselben Wege und
//! Rechteprüfungen wie sonst. Was man in der Vorschau tut, bleibt deshalb in dieser Kopie und verschwindet mit ihr.
use crate::auth::{self, Admin, Nutzer};
use crate::db::{Db, als_json, aus_json, heute, jetzt};
use crate::{Fehler, Innen, Mitte, R, anbieter, api, pruefung, quellen, wege};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use gemeinsam::*;
use rusqlite::types::Value;
use rusqlite::{Params, params, params_from_iter};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use tower::ServiceExt;

/// Nummer der Testperson in der Kopie.
const TESTPERSON: i64 = 1;
/// So lange ohne Anfrage, dann verschwindet die Vorschau.
const LEERLAUF: i64 = 2 * 3600;

pub struct Buehne { nr: String, m: Mitte, wege: Router, sitzung: String, zuletzt: AtomicI64 }
#[cfg(test)]
impl Buehne { pub fn db(&self) -> &Db { &self.m.db } }
impl Drop for Buehne { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.m.daten); } }

fn aktuelle(m: &Mitte) -> Option<Arc<Buehne>> { m.vorschau.lock().unwrap_or_else(|e| e.into_inner()).clone() }
fn setze(m: &Mitte, b: Option<Arc<Buehne>>) { *m.vorschau.lock().unwrap_or_else(|e| e.into_inner()) = b; }

/// Überträgt das Ergebnis einer Abfrage in die gleichnamige Tabelle der Kopie.
fn kopiere<P: Params>(von: &Db, nach: &Db, tabelle: &str, abfrage: &str, p: P) -> R<()> {
    let (spalten, zeilen) = {
        let c = von.sperre();
        let mut s = c.prepare(abfrage)?;
        let spalten: Vec<String> = s.column_names().map(String::from).collect();
        let zeilen = s.query_map(p, |r| (0..spalten.len()).map(|i| r.get::<_, Value>(i)).collect::<rusqlite::Result<Vec<_>>>())?.collect::<rusqlite::Result<Vec<_>>>()?;
        (spalten, zeilen)
    };
    let sql = format!("INSERT INTO {tabelle} ({}) VALUES ({})", spalten.join(", "), vec!["?"; spalten.len()].join(", "));
    for z in zeilen { nach.tu(&sql, params_from_iter(z))?; }
    Ok(())
}

/// Nur Material und Rechte. Alles Persönliche fehlt schon in den Abfragen, nicht erst in der Anzeige.
fn fuelle(m: &Mitte, neu: &Db, nutzer: i64) -> R<()> {
    let sichtbar = api::sichtbare(m, &als_nutzer(nutzer))?;
    let ids = als_json(&sichtbar.iter().map(|z| z.id).collect::<Vec<_>>());
    let k = |tabelle: &str, abfrage: &str| kopiere(&m.db, neu, tabelle, abfrage, params![nutzer, ids, TESTPERSON]);
    neu.tu("INSERT INTO nutzer (id, name, passwort, admin, seit) VALUES (?, 'Testperson', '', 0, ?)", params![TESTPERSON, jetzt()])?;
    k("gruppen", "SELECT id, name, erstellt FROM gruppen WHERE id IN (SELECT gruppe FROM gruppen_nutzer WHERE nutzer = ?1) AND ?2 != '' AND ?3")?;
    k("gruppen_nutzer", "SELECT gruppe, ?3 AS nutzer FROM gruppen_nutzer WHERE nutzer = ?1 AND ?2 != ''")?;
    k("lernzettel", "SELECT id, titel, fach, klasse, freigegeben, erstellt FROM lernzettel WHERE id IN (SELECT value FROM json_each(?2)) AND ?1 >= 0 AND ?3")?;
    k("zettel", "SELECT id, ganz, thema, fach, klasse, aus_aufschrieben, inhalt, freigegeben, erstellt FROM zettel WHERE ganz IN (SELECT value FROM json_each(?2)) AND ?1 >= 0 AND ?3")?;
    k("hilfen", "SELECT h.* FROM hilfen h JOIN zettel z ON z.id = h.kapitel WHERE z.ganz IN (SELECT value FROM json_each(?2)) AND ?1 >= 0 AND ?3")?;
    k("quizfragen", "SELECT q.* FROM quizfragen q JOIN zettel z ON z.id = q.kapitel WHERE z.ganz IN (SELECT value FROM json_each(?2)) AND ?1 >= 0 AND ?3")?;
    // Arbeiten eines Lernpfads und selbst bestellte gehören einer Person.
    k("probearbeiten", "SELECT id, zettel, titel, schwer, minuten, aufgaben, gesamt, stufe FROM probearbeiten WHERE pfad IS NULL AND nutzer IS NULL AND zettel IN (SELECT value FROM json_each(?2)) AND ?1 >= 0 AND ?3")?;
    let gilt = "f.zurueck IS NULL AND x.nutzer = ?1 AND f.zettel IN (SELECT value FROM json_each(?2)) AND (f.probe IS NULL OR f.probe IN (SELECT id FROM probearbeiten WHERE pfad IS NULL AND nutzer IS NULL)) AND ?3";
    k("freigaben", &format!("SELECT f.id, '' AS ziel, f.art, f.zettel, f.probe, f.erstellt FROM freigaben f JOIN freigabe_nutzer x ON x.freigabe = f.id WHERE {gilt}"))?;
    k("freigabe_nutzer", &format!("SELECT x.freigabe, ?3 AS nutzer, 0 AS einzeln, x.seit FROM freigaben f JOIN freigabe_nutzer x ON x.freigabe = f.id WHERE {gilt}"))?;
    // Links ohne ihr Geheimnis: Mit der Kopie lässt sich keiner einlösen.
    k("links", "SELECT id, 'vorschau-' || id AS hash, 'einladung' AS art, 0 AS bis, 1 AS hoechstens, 1 AS gesperrt FROM links WHERE id IN (SELECT link FROM link_nutzer WHERE nutzer = ?1) AND ?2 != '' AND ?3")?;
    k("link_nutzer", "SELECT link, ?3 AS nutzer FROM link_nutzer WHERE nutzer = ?1 AND ?2 != ''")?;
    k("link_zettel", "SELECT link, zettel FROM link_zettel WHERE link IN (SELECT link FROM link_nutzer WHERE nutzer = ?1) AND zettel IN (SELECT value FROM json_each(?2)) AND ?3")?;
    k("gestaltung", "SELECT * FROM gestaltung WHERE ?1 >= 0 AND ?2 != '' AND ?3")?;
    beispiele(m, neu, &sichtbar)
}

/// Künstliche Beispiele, damit Chat und Fortschritt nicht leer sind.
fn beispiele(m: &Mitte, neu: &Db, sichtbar: &[ZettelKurz]) -> R<()> {
    let c = neu.neu("INSERT INTO chats (nutzer, titel, am, oben) VALUES (?, 'Beispiel: Wie lerne ich am besten?', ?, 1)", [TESTPERSON, jetzt()])?;
    for (von_ki, text) in [(false, "Wie lerne ich am besten für eine Arbeit?"), (true, "Das ist ein **Beispiel** aus der Vorschau, kein echtes Gespräch.\n\n# So klappt es\n- Fang früh an, jeden Tag ein bisschen.\n- Frag dich selbst ab, zum Beispiel im Lernpfad.\n- Schreib am Ende eine Probearbeit.")] {
        neu.tu("INSERT INTO nachrichten (chat, von_ki, text, am) VALUES (?, ?, ?, ?)", params![c, von_ki, text, jetzt()])?;
    }
    if let Some(z) = sichtbar.iter().find(|z| z.quiz && z.fragen > 0) {
        let fragen: Vec<(i64, i64)> = api::kapitel(m, z.id)?.iter().flat_map(|k| k.inhalt.fragen.iter().map(|f| (k.id, i64::from(f.id)))).collect();
        for (i, (kapitel, frage)) in fragen.iter().take(fragen.len().div_ceil(2)).enumerate() {
            neu.tu("INSERT OR IGNORE INTO karten VALUES (?, ?, ?, ?, ?)", params![TESTPERSON, kapitel, frage, [1, 3, 2][i % 3], heute().to_string()])?;
        }
        // Ein paar Ergebnisse je Thema, vom schwachen bis zum sicheren.
        let mut themen: Vec<i64> = fragen.iter().map(|f| f.0).collect();
        themen.dedup();
        for (i, kapitel) in themen.iter().take(6).enumerate() {
            for (j, art) in ["auswahl", "zuordnen", "luecken", "wahr"].into_iter().enumerate() {
                let anteil = if (i + j) % 3 == 0 { 0.0 } else { 1.0 };
                neu.tu("INSERT INTO leistungen (nutzer, kapitel, frage, art, stufe, anteil, quelle, herkunft, am) VALUES (?, ?, ?, ?, 1, ?, 'quiz', 0, ?)", params![TESTPERSON, kapitel, format!("beispiel-{j}"), art, anteil, jetzt()])?;
            }
        }
        neu.tu("INSERT INTO quiz (nutzer, zettel, richtig, gesamt, am) VALUES (?, ?, 7, 10, ?)", [TESTPERSON, z.id, jetzt()])?;
    }
    Ok(())
}

fn als_nutzer(id: i64) -> Nutzer { Nutzer(Ich { id, name: String::new(), admin: false }) }

fn baue(m: &Mitte, nutzer: i64) -> R<Buehne> {
    let nr: String = auth::zufall().chars().filter(char::is_ascii_alphanumeric).take(20).collect();
    let db = Arc::new(Db::speicher()?);
    fuelle(m, &db, nutzer)?;
    let daten = m.daten.join("vorschau").join(&nr);
    std::fs::create_dir_all(daten.join("fotos")).map_err(|_| Fehler::intern("Vorschau anlegen"))?;
    let kopie: Mitte = Arc::new(Innen {
        ki: anbieter::Ki {
            client: Default::default(),
            // Nur damit die Seiten eine KI annehmen. Gefragt wird sie nie, denn hier laufen keine Aufträge: Die Antworten kommen aus `bediene`.
            lokal: Some(anbieter::Anbieter { art: anbieter::Art::Connector, url: String::new(), token: String::new(), geraet: String::new(), modell: String::new() }),
            cloud: None, hefte_in_cloud: false, claude_je_tag: 0, tagesgrenze: 0, plaetze: tokio::sync::Semaphore::new(1), leer_bis: Default::default(), db: db.clone(), vorrang: Default::default(), benutzt: Default::default(),
        },
        db, netz: quellen::Netz::neu(None), post: None, pruefer: pruefung::Pruefer::lade(std::path::Path::new("")), daten,
        neues: Default::default(), chat: Default::default(), bremse: Default::default(), zaehler: Default::default(), rechnen: tokio::sync::Semaphore::new(1),
        leerer_hash: String::new(), sicher: m.sicher, pause: m.pause, vorschau: Default::default(), koppler: Default::default(), sicherer: Default::default(), sichern: tokio::sync::Semaphore::new(1),
    });
    let sitzung = auth::beginne(&kopie, TESTPERSON)?;
    Ok(Buehne { nr, wege: wege(kopie.clone()), m: kopie, sitzung, zuletzt: AtomicI64::new(jetzt()) })
}

// ── Schnittstelle ─────────────────────────────────────────────────────────

/// Alle freigeschalteten Konten außer dem Admin, dazu ein neues ohne Freigaben.
pub async fn personen(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<VorschauPerson>>> {
    let mut l = m.db.alle("SELECT n.id, n.name, (SELECT json_group_array(g.name) FROM gruppen g JOIN gruppen_nutzer x ON x.gruppe = g.id WHERE x.nutzer = n.id) FROM nutzer n WHERE n.status = 'aktiv' AND NOT n.admin ORDER BY n.name", [],
        |r| Ok(VorschauPerson { id: r.get(0)?, name: r.get(1)?, gruppen: aus_json(&r.get::<_, String>(2)?), zettel: 0, quiz: 0, proben: 0 }))?;
    l.push(VorschauPerson { id: 0, name: "Neues Konto".into(), gruppen: vec![], zettel: 0, quiz: 0, proben: 0 });
    for p in &mut l {
        let z = api::sichtbare(&m, &als_nutzer(p.id))?;
        (p.zettel, p.quiz, p.proben) = (z.iter().filter(|z| z.lesen).count() as u32, z.iter().filter(|z| z.quiz && z.fragen > 0).count() as u32, api::sichtbare_proben(&m, p.id)?);
    }
    Ok(Json(l))
}

/// Öffnet die Vorschau mit den Rechten eines Kontos (0: ohne Freigaben). Es gibt immer nur eine.
pub async fn starte(State(m): State<Mitte>, _: Admin, Json(nutzer): Json<i64>) -> R<Json<VorschauStart>> {
    if nutzer != 0 && m.db.zahl("SELECT count(*) FROM nutzer WHERE id = ? AND status = 'aktiv' AND NOT admin", [nutzer])? == 0 { return Err(Fehler::fehlt()); }
    let b = Arc::new(baue(&m, nutzer)?);
    let nr = b.nr.clone();
    setze(&m, Some(b));
    let (m, meine) = (m.clone(), nr.clone());
    tokio::spawn(async move { loop {
        tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        match aktuelle(&m) { Some(b) if b.nr == meine => if b.zuletzt.load(Relaxed) < jetzt() - LEERLAUF { setze(&m, None); return }, _ => return }
    } });
    Ok(Json(VorschauStart { nr }))
}

/// Beendet genau diese Vorschau, nicht eine inzwischen neu geöffnete.
pub async fn beende(State(m): State<Mitte>, _: Admin, Json(nr): Json<String>) -> StatusCode {
    if aktuelle(&m).is_some_and(|b| b.nr == nr) { setze(&m, None); }
    StatusCode::NO_CONTENT
}

/// Reste nach einem Absturz.
pub fn aufraeumen(daten: &std::path::Path) { let _ = std::fs::remove_dir_all(daten.join("vorschau")); }

/// Reicht eine Anfrage aus der Vorschau an die Kopie weiter. Die Sitzung des Admins bleibt draußen, die der Testperson verlässt den Server nie.
pub async fn weiter(State(m): State<Mitte>, _: Admin, Path((nr, _)): Path<(String, String)>, mut anfrage: Request) -> R<Response> {
    let b = aktuelle(&m).filter(|b| b.nr == nr).ok_or_else(|| Fehler(StatusCode::GONE, "Diese Vorschau ist beendet. Öffne sie im Admin-Bereich neu.".into()))?;
    b.zuletzt.store(jetzt(), Relaxed);
    let ziel = anfrage.uri().path_and_query().and_then(|p| p.as_str().strip_prefix(&format!("/vorschau/{nr}"))).filter(|p| p.starts_with("/api/")).ok_or_else(Fehler::fehlt)?.to_string();
    if ["/api/anmelden", "/api/abmelden", "/api/link", "/api/registrieren"].iter().any(|w| ziel.starts_with(w)) { return Err(Fehler(StatusCode::FORBIDDEN, "Das geht in der Vorschau nicht.".into())); }
    // Welcher Dienst antwortet, soll dort stehen wie bei echten Konten.
    if ziel == "/api/ki/hinweis" { return Ok(api::ki_hinweis(State(m), als_nutzer(0)).await.into_response()); }
    if let Some(id) = ziel.strip_prefix("/api/bild/").and_then(|i| i.parse().ok()) { return Ok(crate::bilder::fuer_vorschau(&m, &b.m, &als_nutzer(TESTPERSON), id)?.into_response()); }
    let aendert = !matches!(*anfrage.method(), Method::GET | Method::HEAD);
    *anfrage.uri_mut() = ziel.parse::<Uri>().map_err(|_| Fehler::fehlt())?;
    anfrage.extensions_mut().clear();
    anfrage.headers_mut().insert(header::COOKIE, HeaderValue::from_str(&format!("sitzung={}", b.sitzung)).map_err(|_| Fehler::intern("Vorschau"))?);
    let mut r = b.wege.clone().oneshot(anfrage).await.unwrap_or_else(|e| match e {});
    r.headers_mut().remove(header::SET_COOKIE);
    if aendert { bediene(&b.m)?; }
    Ok(r)
}

fn beispiel_bewertung(a: &Aufgabe) -> Rueckmeldung {
    let erfuellt: Vec<f64> = (0..a.erwartung.len()).map(|i| if i % 3 == 2 { 0.0 } else { 1.0 }).collect();
    let anteil = if erfuellt.is_empty() { 0.7 } else { erfuellt.iter().sum::<f64>() / erfuellt.len() as f64 };
    Rueckmeldung { punkte: Some(a.punkte_fuer(anteil)), gut: "Beispiel: Das hast du richtig erklärt.".into(), fehlt: "Beispiel: Hier fehlt noch die Begründung.".into(), tipp: "Beispiel: Erkläre es jemandem laut.".into(), erfuellt, teile: vec![] }
}

/// Beantwortet sofort, worauf die Testperson wartet, mit festen Beispielen statt KI.
fn bediene(m: &Mitte) -> R<()> {
    m.db.tu("UPDATE nachrichten SET stand = 'fertig', text = ? WHERE stand = 'wartet'",
        ["Das ist eine **Beispielantwort** aus der Vorschau. Die KI wurde nicht gefragt.\n\n# So sieht eine Antwort aus\n- Hier steht ein wichtiger Punkt.\n- Hier steht noch einer.\n\n**Merke:** Wichtiges ist fett."])?;
    for (auftrag, id) in m.db.alle("SELECT id, ziel FROM auftraege WHERE art = 'korrektur' AND status = 'wartet'", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let aufgaben: Vec<Aufgabe> = m.db.eins("SELECT p.aufgaben FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE b.id = ?", [id], |r| r.get::<_, String>(0))?.map(|a| aus_json(&a)).unwrap_or_default();
        let antworten: Vec<String> = m.db.eins("SELECT antworten FROM bearbeitungen WHERE id = ?", [id], |r| r.get::<_, String>(0))?.map(|a| aus_json(&a)).unwrap_or_default();
        let mut feedback = crate::arbeit::selbst_ausgewertet(&aufgaben, &antworten, false);
        for (f, a) in feedback.iter_mut().zip(&aufgaben).filter(|(f, _)| **f == Rueckmeldung::default()) { *f = beispiel_bewertung(a); }
        m.db.tu("UPDATE bearbeitungen SET feedback = ?, punkte = ? WHERE id = ?", params![als_json(&feedback), als_json(&feedback.iter().map(|f| f.punkte).collect::<Vec<_>>()), id])?;
        crate::arbeit::verbuche(m, id)?;
        m.db.tu("UPDATE auftraege SET status = 'fertig' WHERE id = ?", [auftrag])?;
    }
    for (auftrag, id) in m.db.alle("SELECT id, ziel FROM auftraege WHERE art = 'quizkorrektur' AND status = 'wartet'", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let fragen: Vec<RundenFrage> = m.db.eins("SELECT fragen FROM runden WHERE id = ?", [id], |r| r.get::<_, String>(0))?.map(|f| aus_json(&f)).unwrap_or_default();
        for (i, f) in fragen.iter().enumerate().filter(|(_, f)| f.stand == FragenStand::Wartet) { crate::runde::bewertet(m, id, i, &f.antwort, beispiel_bewertung(&f.aufgabe), false)?; }
        m.db.tu("UPDATE auftraege SET status = 'fertig' WHERE id = ?", [auftrag])?;
    }
    // Eine bestellte Arbeit entsteht aus den Aufgaben, die es schon gibt.
    for (id, zettel) in m.db.alle("SELECT id, zettel FROM arbeitswuensche", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let da: Vec<Vec<Aufgabe>> = m.db.alle("SELECT aufgaben FROM probearbeiten WHERE nutzer IS NULL AND zettel IN (SELECT value FROM json_each(?)) GROUP BY zettel", [&zettel], |r| Ok(aus_json(&r.get::<_, String>(0)?)))?;
        let aufgaben = if da.is_empty() { vec![Aufgabe { text: "Beispiel: Erkläre das Thema in eigenen Worten.".into(), punkte: 4, loesung: "Beispiel".into(), ..Default::default() }] } else { ganze_arbeit(da) };
        m.db.tu("INSERT INTO probearbeiten (zettel, titel, schwer, minuten, aufgaben, gesamt, nutzer, mit, stufe) SELECT json_extract(zettel, '$[0]'), titel, 0, minuten, ?, 1, nutzer, zettel, stufe FROM arbeitswuensche WHERE id = ?", params![als_json(&aufgaben), id])?;
        m.db.tu("DELETE FROM arbeitswuensche WHERE id = ?", [id])?;
        m.db.tu("DELETE FROM auftraege WHERE art = 'eigenarbeit' AND ziel = ?", [id])?;
    }
    m.db.tu("UPDATE abschriften SET text = '{\"0\":\"Beispiel: So steht dein abgelesener Text hier.\"}' WHERE text IS NULL AND fehler IS NULL", [])?;
    Ok(())
}

// ── Gestaltung ────────────────────────────────────────────────────────────

pub async fn gestaltung(State(m): State<Mitte>, _: Nutzer) -> R<Json<Gestaltung>> {
    Ok(Json(m.db.eins("SELECT inhalt FROM gestaltung", [], |r| r.get::<_, String>(0))?.map(|g| aus_json::<Gestaltung>(&g)).unwrap_or_default().geprueft()))
}

/// Gilt sofort für alle normalen Konten, sobald sie die App das nächste Mal öffnen.
pub async fn gestaltung_setzen(State(m): State<Mitte>, _: Admin, Json(g): Json<Gestaltung>) -> R<Json<Gestaltung>> {
    let g = g.geprueft();
    m.db.tu("INSERT INTO gestaltung (id, inhalt, am) VALUES (1, ?, ?) ON CONFLICT DO UPDATE SET inhalt = excluded.inhalt, am = excluded.am", params![als_json(&g), jetzt()])?;
    Ok(Json(g))
}
