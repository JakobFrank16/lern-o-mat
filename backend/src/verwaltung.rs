//! Zugang ohne Einladungslink, eigenes Profil, Gruppen und Freigaben.
use crate::auth::{Admin, Nutzer, name_pruefen, passwort_hash, passwort_pruefen};
use crate::db::{als_json, aus_json, jetzt};
use crate::freigabe::{mitglieder_festhalten, neu_dabei, teil, zugang};
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::*;
use rusqlite::params;

type Leer = R<StatusCode>;
const OK: Leer = Ok(StatusCode::NO_CONTENT);
/// Mehr offene Anfragen nimmt der Server nicht an, sonst füllt jemand die Liste mit Unsinn.
const OFFEN: i64 = 60;
const JE_STUNDE: i64 = 20;

fn doppelt<T>(r: rusqlite::Result<T>, meldung: &str) -> R<T> {
    match r {
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => Err(Fehler(StatusCode::CONFLICT, meldung.into())),
        r => Ok(r?),
    }
}

// ── Zugangsanfragen ───────────────────────────────────────────────────────

pub async fn registrieren(State(m): State<Mitte>, Json(a): Json<Registrierung>) -> Leer {
    let name = name_pruefen(&a.name)?;
    passwort_pruefen(&a.passwort)?;
    let email = a.email.trim().to_lowercase();
    if email.len() > 200 || email.parse::<lettre::Address>().is_err() { return Err(Fehler::eingabe("Diese E-Mail-Adresse stimmt nicht.")); }
    let profil = profil_pruefen(a.profil)?;
    let nachricht: String = a.nachricht.trim().chars().take(300).collect();
    if m.db.zahl("SELECT count(*) FROM nutzer WHERE status = 'wartet'", [])? >= OFFEN || m.db.zahl("SELECT count(*) FROM nutzer WHERE status = 'wartet' AND seit > ?", [jetzt() - 3600])? >= JE_STUNDE {
        return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, "Gerade gibt es zu viele Anfragen. Versuche es später noch einmal.".into()));
    }
    let hash = passwort_hash(&m, a.passwort).await?;
    // Gibt es die Adresse schon, läuft alles genauso ab, auch der Name ist danach vergeben: Sonst ließe sich herausfinden, wer ein Konto hat.
    // Die Anfrage bekommt dann keine Adresse, und nur der Admin erfährt, warum.
    let (email, nachricht) = if m.db.zahl("SELECT count(*) FROM nutzer WHERE email = ? COLLATE NOCASE", [&email])? > 0 {
        (None, format!("Achtung: {email} gehört schon zu einem anderen Konto. {nachricht}").trim().to_string())
    } else { (Some(email), nachricht) };
    doppelt(m.db.tu("INSERT INTO nutzer (name, passwort, admin, seit, status, email, nachricht, profil) VALUES (?, ?, 0, ?, 'wartet', ?, ?, ?)",
        params![name, hash, jetzt(), email, nachricht, als_json(&profil)]), "Diesen Namen gibt es schon. Nimm einen anderen.")?;
    if let Some(p) = &m.post { p.an_admin("Neue Zugangsanfrage", &format!("{name} möchte Zugang zum Lern-O-Mat. In der App unter Profil, Verwaltung kannst du die Anfrage annehmen oder ablehnen.")); }
    OK
}

pub async fn entscheide(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(e): Json<Entscheidung>) -> Leer {
    let email: String = m.db.eins("SELECT coalesce(email, '') FROM nutzer WHERE id = ? AND status = 'wartet'", [id], |r| r.get(0))?.ok_or_else(Fehler::fehlt)?;
    if e.annehmen {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        t.execute("UPDATE nutzer SET status = 'aktiv', nachricht = '' WHERE id = ?", [id])?;
        for g in &e.gruppen { t.execute("INSERT OR IGNORE INTO gruppen_nutzer SELECT id, ? FROM gruppen WHERE id = ?", [id, *g])?; }
        t.commit()?;
    } else {
        m.db.tu("DELETE FROM nutzer WHERE id = ? AND status = 'wartet'", [id])?;
    }
    if let Some(p) = &m.post {
        p.sende(&email, "Dein Zugang zum Lern-O-Mat", if e.annehmen { "Deine Anfrage wurde angenommen. Du kannst dich jetzt mit deinem Namen und deinem Passwort anmelden." } else { "Deine Anfrage wurde leider abgelehnt. Deine Angaben sind gelöscht." });
    }
    OK
}

/// Sperrt sofort, auch wer gerade angemeldet ist. Lernstand und Gruppen bleiben für später.
pub async fn sperre(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(gesperrt): Json<bool>) -> Leer {
    let (neu, alt) = if gesperrt { ("gesperrt", "aktiv") } else { ("aktiv", "gesperrt") };
    if m.db.tu("UPDATE nutzer SET status = ? WHERE id = ? AND status = ? AND NOT admin", params![neu, id, alt])? == 0 { return Err(Fehler::eingabe("Das geht bei diesem Konto nicht.")); }
    if gesperrt { m.db.tu("DELETE FROM sitzungen WHERE nutzer = ?", [id])?; }
    OK
}

// ── Profil ────────────────────────────────────────────────────────────────

fn profil_pruefen(mut p: Profil) -> R<Profil> {
    if !LAENDER.contains(&p.land.as_str()) || !SCHULARTEN.contains(&p.schulart.as_str()) || p.klasse.is_some_and(|k| !(5..=13).contains(&k)) { return Err(Fehler::eingabe("Wähle Bundesland, Schulart und Klasse aus der Liste.")); }
    if p.noten.as_ref().is_some_and(|n| !n.gueltig()) { return Err(Fehler::eingabe("Prüfe den Notenschlüssel: Jede Note braucht einen Namen, und die Prozente werden von oben nach unten kleiner.")); }
    p.thema = p.thema.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    Ok(p)
}

pub fn profil_von(m: &Mitte, nutzer: i64) -> R<Profil> { Ok(m.db.eins("SELECT profil FROM nutzer WHERE id = ?", [nutzer], |r| r.get::<_, String>(0))?.map(|p| aus_json(&p)).unwrap_or_default()) }

pub async fn profil(State(m): State<Mitte>, n: Nutzer) -> R<Json<Profil>> { Ok(Json(profil_von(&m, n.0.id)?)) }

pub async fn profil_setzen(State(m): State<Mitte>, n: Nutzer, Json(p): Json<Profil>) -> Leer {
    m.db.tu("UPDATE nutzer SET profil = ? WHERE id = ?", params![als_json(&profil_pruefen(p)?), n.0.id])?;
    OK
}

// ── Gruppen ───────────────────────────────────────────────────────────────

fn gruppenname(s: &str) -> R<String> {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if (1..=60).contains(&s.chars().count()) { Ok(s) } else { Err(Fehler::eingabe("Der Name der Gruppe braucht 1 bis 60 Zeichen.")) }
}
const GIBT_ES: &str = "Eine Gruppe mit diesem Namen gibt es schon.";

pub async fn gruppen(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Gruppe>>> {
    Ok(Json(m.db.alle("SELECT id, name, (SELECT json_group_array(nutzer) FROM gruppen_nutzer WHERE gruppe = g.id) FROM gruppen g ORDER BY name", [], |r| Ok(Gruppe { id: r.get(0)?, name: r.get(1)?, nutzer: aus_json(&r.get::<_, String>(2)?) }))?))
}

pub async fn gruppe_neu(State(m): State<Mitte>, _: Admin, Json(name): Json<String>) -> R<Json<i64>> {
    Ok(Json(doppelt(m.db.neu("INSERT INTO gruppen (name, erstellt) VALUES (?, ?)", params![gruppenname(&name)?, jetzt()]), GIBT_ES)?))
}

pub async fn gruppe_umbenennen(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(name): Json<String>) -> Leer {
    if doppelt(m.db.tu("UPDATE gruppen SET name = ? WHERE id = ?", params![gruppenname(&name)?, id]), GIBT_ES)? == 0 { return Err(Fehler::fehlt()); }
    OK
}

pub async fn gruppe_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    m.db.tu("DELETE FROM gruppen WHERE id = ?", [id])?;
    OK
}

/// Ersetzt die Mitglieder.
pub async fn gruppe_nutzer(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(nutzer): Json<Vec<i64>>) -> Leer {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    if t.query_row("SELECT count(*) FROM gruppen WHERE id = ?", [id], |r| r.get::<_, i64>(0))? == 0 { return Err(Fehler::fehlt()); }
    t.execute("DELETE FROM gruppen_nutzer WHERE gruppe = ?", [id])?;
    for n in &nutzer { t.execute("INSERT OR IGNORE INTO gruppen_nutzer SELECT ?, id FROM nutzer WHERE id = ? AND NOT admin AND status != 'wartet'", [id, *n])?; }
    t.commit()?;
    OK
}

// ── Freigaben ─────────────────────────────────────────────────────────────

/// Alle Wege, auf denen jemand Material sieht; zurückgenommene Freigaben an Gruppen stehen zum Nachsehen hinten.
pub async fn freigaben(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Freigabe>>> {
    let mut alle = m.db.alle("SELECT f.id, z.id, coalesce(p.titel, z.titel), f.art, f.probe, g.id, coalesce(g.name, f.ziel), f.erstellt, f.zurueck,
        (SELECT json_group_array(n.name ORDER BY n.name) FROM freigabe_nutzer x JOIN nutzer n ON n.id = x.nutzer WHERE x.freigabe = f.id), f.bearbeitet,
        (SELECT group_concat(DISTINCT coalesce(q.name, h.name)) FROM freigabe_herkunft h LEFT JOIN gruppen q ON q.id = h.gruppe WHERE h.freigabe = f.id)
        FROM freigaben f LEFT JOIN gruppen g ON g.id = f.gruppe JOIN lernzettel z ON z.id = f.zettel LEFT JOIN probearbeiten p ON p.id = f.probe
        WHERE f.zurueck IS NULL OR f.id IN (SELECT id FROM freigaben WHERE zurueck IS NOT NULL ORDER BY zurueck DESC LIMIT 100) ORDER BY f.zurueck IS NOT NULL, f.zurueck DESC, f.id DESC", [],
        |r| { let art: String = r.get(3)?; let ganz = art == "alles"; Ok(Freigabe { weg: if ganz { FreigabeWeg::Personen } else { FreigabeWeg::Gruppe }, id: r.get(0)?, zettel: r.get(1)?, titel: r.get(2)?, art: (!ganz).then(|| teil(&art)), probe: r.get(4)?, gruppe: r.get(5)?,
            ziel: if ganz { r.get::<_, Option<String>>(11)?.map_or("Einzelne Personen".into(), |g| format!("Ausgewählt über {}", g.replace(',', ", "))) } else { r.get(6)? }, bearbeitet: r.get(10)?,
            personen: if r.get::<_, Option<i64>>(8)?.is_some() { vec![] } else { aus_json(&r.get::<_, String>(9)?) }, erstellt: r.get(7)?, zurueck: r.get(8)? }) })?;
    let breit = |weg, r: &rusqlite::Row| Ok(Freigabe { weg, id: r.get(0)?, zettel: r.get(1)?, titel: r.get(2)?, art: None, probe: None, gruppe: None,
        ziel: if weg == FreigabeWeg::Alle { "Alle Konten".into() } else { format!("Link {}", r.get::<_, i64>(0)?) }, personen: aus_json(&r.get::<_, String>(3)?), erstellt: None, bearbeitet: None, zurueck: None });
    alle.extend(m.db.alle("SELECT l.link, z.id, z.titel, (SELECT json_group_array(n.name ORDER BY n.name) FROM link_nutzer x JOIN nutzer n ON n.id = x.nutzer WHERE x.link = l.link AND n.status = 'aktiv')
        FROM link_zettel l JOIN lernzettel z ON z.id = l.zettel ORDER BY l.link DESC, z.titel", [], |r| breit(FreigabeWeg::Link, r))?);
    alle.extend(m.db.alle("SELECT z.id, z.id, z.titel, (SELECT json_group_array(name ORDER BY name) FROM nutzer WHERE status = 'aktiv' AND NOT admin) FROM lernzettel z WHERE z.freigegeben ORDER BY z.titel", [], |r| breit(FreigabeWeg::Alle, r))?);
    Ok(Json(alle))
}

/// Einzelne Teile für eine Gruppe. Es gilt für die Mitglieder, die sie jetzt hat.
pub async fn freigabe_neu(State(m): State<Mitte>, _: Admin, Json(f): Json<NeueFreigabe>) -> Leer {
    let art = match f.art { Teil::Lesen => "lesen", Teil::Quiz => "quiz", Teil::Probe => "probe" };
    if (f.art == Teil::Probe) != f.probe.is_some() { return Err(Fehler::eingabe("Wähle genau eine Probearbeit.")); }
    let da = m.db.zahl("SELECT EXISTS (SELECT 1 FROM gruppen WHERE id = ?1) AND EXISTS (SELECT 1 FROM lernzettel WHERE id = ?2) AND (?3 IS NULL OR EXISTS (SELECT 1 FROM probearbeiten WHERE id = ?3 AND zettel = ?2 AND pfad IS NULL AND nutzer IS NULL))", params![f.gruppe, f.zettel, f.probe])?;
    if da == 0 { return Err(Fehler::fehlt()); }
    // Schon freigegeben: nichts zu tun.
    let am = jetzt();
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    let vorher = zugang(&t, f.zettel)?;
    if t.execute("INSERT OR IGNORE INTO freigaben (gruppe, ziel, art, zettel, probe, erstellt) SELECT id, name, ?, ?, ?, ? FROM gruppen WHERE id = ?", params![art, f.zettel, f.probe, am, f.gruppe])? > 0 {
        let neu = t.last_insert_rowid();
        if mitglieder_festhalten(&t, neu, f.gruppe, am)? == 0 { return Err(Fehler::eingabe("In dieser Gruppe ist noch niemand. Nimm zuerst Personen auf.")); }
    }
    let fotos = neu_dabei(&t, f.zettel, &vorher)?;
    t.commit()?;
    crate::abschrift::fotos_weg(&m, &fotos);
    OK
}

pub async fn freigabe_zurueck(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> Leer {
    m.db.tu("UPDATE freigaben SET zurueck = ? WHERE id = ? AND zurueck IS NULL", [jetzt(), id])?;
    OK
}

pub async fn link_zettel_weg(State(m): State<Mitte>, _: Admin, Path((link, zettel)): Path<(i64, i64)>) -> Leer {
    m.db.tu("DELETE FROM link_zettel WHERE link = ? AND zettel = ?", [link, zettel])?;
    OK
}
