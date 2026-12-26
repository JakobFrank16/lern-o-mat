//! Konten, Sitzungen und Links (Einladung, erste Einrichtung, neues Passwort).
use crate::db::jetzt;
use crate::{Fehler, Mitte, R};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::{HeaderMap, StatusCode, header, request::Parts};
use axum::response::{AppendHeaders, IntoResponse};
use axum::Json;
use base64::Engine;
use gemeinsam::*;
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;

const TAG: i64 = 86400;
const SITZUNG: i64 = 90 * TAG;

pub fn zufall() -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

pub fn fingerabdruck(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Bremst Raten von Passwörtern: nach 8 Fehlversuchen je Name 5 Minuten Pause.
/// Gezählt wird vor dem Prüfen, sonst kämen viele gleichzeitige Versuche alle durch.
#[derive(Default)]
pub struct Bremse(Mutex<HashMap<String, (u32, i64)>>);

impl Bremse {
    fn versuch(&self, name: &str) -> bool {
        let mut m = self.0.lock().unwrap();
        m.retain(|_, v| v.1 > jetzt() - 300);
        // Erfundene Namen dürfen den Speicher nicht füllen; wer schon gesperrt ist, bleibt es.
        if m.len() >= 10_000 { m.retain(|_, v| v.0 >= 8); }
        let e = m.entry(name.into()).or_insert((0, 0));
        if e.0 >= 8 { return false; }
        *e = (e.0 + 1, jetzt());
        true
    }
    #[cfg(test)]
    pub fn vergiss(&self) { self.0.lock().unwrap().clear(); }
    fn gut(&self, name: &str) {
        self.0.lock().unwrap().remove(name);
    }
}

/// Zählt je Person, wie oft sie die KI beschäftigt. Nur Zeitpunkte und nur im Speicher.
/// Die Datenbank allein reicht nicht: Wer Gespräche löscht, hätte sonst wieder freie Fragen.
#[derive(Default)]
pub struct Zaehler(Mutex<HashMap<(i64, &'static str), Vec<i64>>>);

impl Zaehler {
    #[cfg(test)]
    pub fn vergiss(&self) { self.0.lock().unwrap().clear(); }
    /// Zählt einmal mit. `grenzen`: Sekunden und wie oft darin. Ist eine erreicht, zählt nichts, und ihre Sekunden kommen zurück.
    pub fn nimm(&self, nutzer: i64, was: &'static str, grenzen: &[(i64, usize)]) -> Result<(), i64> {
        let mut m = self.0.lock().unwrap();
        let v = m.entry((nutzer, was)).or_default();
        let t = jetzt();
        v.retain(|x| *x > t - TAG);
        if let Some(g) = grenzen.iter().find(|(dauer, zahl)| v.iter().filter(|x| **x > t - dauer).count() >= *zahl) { return Err(g.0); }
        v.push(t);
        Ok(())
    }
}

pub async fn passwort_hash(m: &Mitte, p: String) -> R<String> {
    // Argon2 braucht 19 MB je Lauf; höchstens zwei zugleich, der Server ist klein.
    let _platz = m.rechnen.acquire().await.unwrap();
    tokio::task::spawn_blocking(move || {
        let salz = SaltString::encode_b64(&rand::random::<[u8; 16]>()).map_err(|_| Fehler::intern("Salz"))?;
        Ok(Argon2::default().hash_password(p.as_bytes(), &salz).map_err(|_| Fehler::intern("Passwort"))?.to_string())
    }).await.map_err(|_| Fehler::intern("Passwort"))?
}

pub async fn passwort_stimmt(m: &Mitte, p: String, hash: String) -> bool {
    let _platz = m.rechnen.acquire().await.unwrap();
    tokio::task::spawn_blocking(move || PasswordHash::new(&hash).is_ok_and(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok())).await.unwrap_or(false)
}

fn cookie(m: &Mitte, wert: &str, dauer: i64) -> AppendHeaders<[(header::HeaderName, String); 1]> {
    let sicher = if m.sicher { "; Secure" } else { "" };
    AppendHeaders([(header::SET_COOKIE, format!("sitzung={wert}; Path=/; HttpOnly; SameSite=Lax; Max-Age={dauer}{sicher}"))])
}

pub fn sitzung_aus(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|t| t.trim().strip_prefix("sitzung=").map(fingerabdruck))
}

pub struct Nutzer(pub Ich);
pub struct Admin;

impl FromRequestParts<Mitte> for Nutzer {
    type Rejection = Fehler;
    async fn from_request_parts(p: &mut Parts, m: &Mitte) -> Result<Self, Fehler> {
        let hash = sitzung_aus(&p.headers).ok_or_else(Fehler::anmelden)?;
        m.db.eins("SELECT n.id, n.name, n.admin FROM sitzungen s JOIN nutzer n ON n.id = s.nutzer WHERE s.hash = ? AND s.bis > ? AND n.status = 'aktiv'", params![hash, jetzt()],
            |r| Ok(Ich { id: r.get(0)?, name: r.get(1)?, admin: r.get(2)? }))?.map(Nutzer).ok_or_else(Fehler::anmelden)
    }
}

impl FromRequestParts<Mitte> for Admin {
    type Rejection = Fehler;
    async fn from_request_parts(p: &mut Parts, m: &Mitte) -> Result<Self, Fehler> {
        let n = Nutzer::from_request_parts(p, m).await?;
        if n.0.admin { Ok(Admin) } else { Err(Fehler(StatusCode::FORBIDDEN, "Das darf nur der Admin.".into())) }
    }
}

pub fn beginne(m: &Mitte, nutzer: i64) -> R<String> {
    let token = zufall();
    m.db.tu("DELETE FROM sitzungen WHERE bis < ?", [jetzt()])?;
    m.db.tu("INSERT INTO sitzungen VALUES (?, ?, ?)", params![fingerabdruck(&token), nutzer, jetzt() + SITZUNG])?;
    Ok(token)
}

pub async fn ich(n: Nutzer) -> Json<Ich> {
    Json(n.0)
}

pub async fn anmelden(State(m): State<Mitte>, Json(a): Json<Anmeldung>) -> R<impl IntoResponse> {
    let falsch = || Fehler(StatusCode::UNAUTHORIZED, "Name oder Passwort stimmt nicht.".into());
    let name = a.name.trim().to_lowercase();
    // Länger ist kein Name, keine Adresse und kein Passwort.
    if name.len() > 200 || a.passwort.len() > 200 { return Err(falsch()); }
    if !m.bremse.versuch(&name) {
        return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, "Zu viele Versuche. Warte 5 Minuten.".into()));
    }
    let gefunden = m.db.eins("SELECT id, name, admin, passwort, status FROM nutzer WHERE name = ?1 OR email = ?1 COLLATE NOCASE ORDER BY name = ?1 DESC LIMIT 1", [a.name.trim()],
        |r| Ok(((Ich { id: r.get(0)?, name: r.get(1)?, admin: r.get(2)? }, r.get::<_, String>(4)?), r.get::<_, String>(3)?)))?;
    // Auch bei unbekanntem Namen rechnen, damit die Dauer nichts verrät.
    let (ich, hash) = gefunden.map_or_else(|| (None, m.leerer_hash.clone()), |(i, h)| (Some(i), h));
    let stimmt = passwort_stimmt(&m, a.passwort, hash).await;
    let Some((ich, status)) = ich.filter(|_| stimmt) else { return Err(falsch()); };
    // Offene Anfragen meldet nur der Name: Mit der Adresse ließe sich sonst prüfen, ob sie vorher schon bekannt war.
    if status == "wartet" && name.contains('@') { return Err(falsch()); }
    // Erst mit richtigem Passwort: So verrät die Meldung niemandem etwas über fremde Konten.
    match status.as_str() {
        "wartet" => return Err(Fehler(StatusCode::FORBIDDEN, "Deine Anfrage ist noch offen. Der Admin muss dich erst freischalten.".into())),
        "gesperrt" => return Err(Fehler(StatusCode::FORBIDDEN, "Dein Zugang ist gesperrt. Frag den Admin.".into())),
        _ => {}
    }
    crate::zweifaktor::verlange(&m, ich.id, &a.code)?;
    m.bremse.gut(&name);
    let t = beginne(&m, ich.id)?;
    Ok((cookie(&m, &t, SITZUNG), Json(ich)))
}

pub async fn abmelden(State(m): State<Mitte>, h: HeaderMap) -> R<impl IntoResponse> {
    if let Some(hash) = sitzung_aus(&h) {
        m.db.tu("DELETE FROM sitzungen WHERE hash = ?", [hash])?;
    }
    Ok((cookie(&m, "", 0), StatusCode::NO_CONTENT))
}

fn link_art(s: &str) -> LinkArt {
    match s { "einrichtung" => LinkArt::Einrichtung, "passwort" => LinkArt::Passwort, _ => LinkArt::Einladung }
}

fn neuer_link(m: &Mitte, art: &str, nutzer: Option<i64>, dauer: i64, hoechstens: u32) -> R<(i64, String)> {
    let token = zufall();
    let id = m.db.neu("INSERT INTO links (hash, art, nutzer, bis, hoechstens) VALUES (?, ?, ?, ?, ?)", params![fingerabdruck(&token), art, nutzer, jetzt() + dauer, hoechstens])?;
    Ok((id, token))
}

/// Link, mit dem das erste Konto (der Admin) entsteht. None, sobald es einen Admin gibt.
pub fn einrichtungslink(m: &Mitte) -> R<Option<String>> {
    if m.db.zahl("SELECT count(*) FROM nutzer WHERE admin", [])? > 0 {
        return Ok(None);
    }
    m.db.tu("DELETE FROM links WHERE art = 'einrichtung'", [])?;
    Ok(Some(neuer_link(m, "einrichtung", None, TAG, 1)?.1))
}

struct Link { id: i64, art: LinkArt, nutzer: Option<i64>, name: String }

fn suche_link(m: &Mitte, token: &str) -> R<Link> {
    m.db.eins("SELECT l.id, l.art, l.nutzer, coalesce(n.name, '') FROM links l LEFT JOIN nutzer n ON n.id = l.nutzer
        WHERE l.hash = ? AND l.bis > ? AND NOT l.gesperrt AND l.genutzt < l.hoechstens", params![fingerabdruck(token), jetzt()],
        |r| Ok(Link { id: r.get(0)?, art: link_art(&r.get::<_, String>(1)?), nutzer: r.get(2)?, name: r.get(3)? }))?
        .ok_or_else(|| Fehler(StatusCode::GONE, "Dieser Link gilt nicht mehr. Lass dir einen neuen geben.".into()))
}

pub async fn link_info(State(m): State<Mitte>, Path(token): Path<String>) -> R<Json<LinkInfo>> {
    let l = suche_link(&m, &token)?;
    let zettel = m.db.alle("SELECT z.titel FROM link_zettel l JOIN lernzettel z ON z.id = l.zettel WHERE l.link = ? ORDER BY z.fach, z.titel", [l.id], |r| r.get(0))?;
    Ok(Json(LinkInfo { art: l.art, name: l.name, zettel }))
}

/// Einladungslink mit einem Konto benutzen, das es schon gibt.
pub async fn link_dazu(State(m): State<Mitte>, n: Nutzer, Path(token): Path<String>) -> R<StatusCode> {
    let l = suche_link(&m, &token)?;
    if l.art != LinkArt::Einladung { return Err(Fehler::eingabe("Dieser Link ist nicht zum Freischalten von Zetteln.")); }
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    let vorher = zugaenge(&t, zettel_von(&t, l.id)?)?;
    if t.execute("INSERT OR IGNORE INTO link_nutzer VALUES (?, ?)", [l.id, n.0.id])? > 0
        && t.execute("UPDATE links SET genutzt = genutzt + 1 WHERE id = ? AND genutzt < hoechstens AND NOT gesperrt", [l.id])? == 0 {
        return Err(Fehler(StatusCode::GONE, "Dieser Link ist aufgebraucht.".into()));
    }
    let fotos = alle_neu_dabei(&t, &vorher)?;
    t.commit()?;
    crate::abschrift::fotos_weg(&m, &fotos);
    Ok(StatusCode::NO_CONTENT)
}

pub fn passwort_pruefen(p: &str) -> R<()> {
    if p.chars().count() < 8 || p.len() > 200 { Err(Fehler::eingabe("Das Passwort braucht mindestens 8 Zeichen.")) } else { Ok(()) }
}

/// Ein Name darf nicht wie eine E-Mail-Adresse aussehen, denn anmelden kann man sich mit beidem.
pub fn name_pruefen(name: &str) -> R<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.contains('@') { return Err(Fehler::eingabe("Der Name darf kein @ enthalten.")); }
    if (2..=30).contains(&name.chars().count()) { Ok(name) } else { Err(Fehler::eingabe("Der Name braucht 2 bis 30 Zeichen.")) }
}

pub async fn link_nutzen(State(m): State<Mitte>, Json(a): Json<MitLink>) -> R<impl IntoResponse> {
    let l = suche_link(&m, &a.link)?;
    passwort_pruefen(&a.passwort)?;
    // Ein Link für ein neues Passwort ersetzt nicht den zweiten Schritt.
    if let (LinkArt::Passwort, Some(n)) = (l.art, l.nutzer) { crate::zweifaktor::verlange(&m, n, &a.code)?; }
    let name = if l.art == LinkArt::Passwort { String::new() } else { name_pruefen(&a.name)? };
    let hash = passwort_hash(&m, a.passwort).await?;
    let id = {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        // Erst den Platz belegen: Zwei gleichzeitige Anmeldungen dürfen den Link nicht überziehen.
        if t.execute("UPDATE links SET genutzt = genutzt + 1 WHERE id = ? AND genutzt < hoechstens AND NOT gesperrt", [l.id])? == 0 {
            return Err(Fehler(StatusCode::GONE, "Dieser Link ist aufgebraucht.".into()));
        }
        let id = match (l.art, l.nutzer) {
            (LinkArt::Passwort, Some(n)) => {
                if t.query_row("SELECT status FROM nutzer WHERE id = ?", [n], |r| r.get::<_, String>(0))? != "aktiv" { return Err(Fehler(StatusCode::FORBIDDEN, "Dieses Konto ist nicht freigeschaltet.".into())); }
                t.execute("UPDATE nutzer SET passwort = ? WHERE id = ?", params![hash, n])?;
                t.execute("DELETE FROM sitzungen WHERE nutzer = ?", [n])?;
                n
            }
            _ => {
                let admin = l.art == LinkArt::Einrichtung;
                match t.execute("INSERT INTO nutzer (name, passwort, admin, seit) VALUES (?, ?, ?, ?)", params![name, hash, admin, jetzt()]) {
                    Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation =>
                        return Err(Fehler(StatusCode::CONFLICT, "Diesen Namen gibt es schon. Nimm einen anderen.".into())),
                    r => r?,
                };
                let id = t.last_insert_rowid();
                if !admin { t.execute("INSERT INTO link_nutzer VALUES (?, ?)", [l.id, id])?; }
                id
            }
        };
        t.commit()?;
        id
    };
    let ich = m.db.eins("SELECT id, name, admin FROM nutzer WHERE id = ?", [id], |r| Ok(Ich { id: r.get(0)?, name: r.get(1)?, admin: r.get(2)? }))?.ok_or_else(Fehler::fehlt)?;
    m.bremse.gut(&ich.name.to_lowercase());
    let t = beginne(&m, id)?;
    Ok((cookie(&m, &t, SITZUNG), Json(ich)))
}

// ── Verwaltung ────────────────────────────────────────────────────────────

pub async fn einladungen(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Einladung>>> {
    let mut alle = m.db.alle("SELECT id, bis, genutzt, hoechstens, gesperrt FROM links WHERE art = 'einladung' AND (bis > ? OR id IN (SELECT link FROM link_nutzer)) ORDER BY id DESC", [jetzt()],
        |r| Ok(Einladung { id: r.get(0)?, link: None, gueltig_bis: r.get(1)?, genutzt: r.get(2)?, hoechstens: r.get(3)?, gesperrt: r.get(4)?, zettel: vec![] }))?;
    for e in &mut alle { e.zettel = m.db.alle("SELECT zettel FROM link_zettel WHERE link = ?", [e.id], |r| r.get(0))?; }
    Ok(Json(alle))
}

fn zettel_von(c: &rusqlite::Connection, link: i64) -> rusqlite::Result<Vec<i64>> { c.prepare("SELECT zettel FROM link_zettel WHERE link = ?")?.query_map([link], |r| r.get(0))?.collect() }

/// Wer diese Lernzettel vor einer Änderung sieht, und danach: Wer neu dabei ist, fängt bei null an.
type Zugaenge = std::collections::BTreeMap<i64, std::collections::BTreeSet<i64>>;
fn zugaenge(c: &rusqlite::Connection, zettel: Vec<i64>) -> rusqlite::Result<Zugaenge> { zettel.into_iter().map(|z| Ok((z, crate::freigabe::zugang(c, z)?))).collect() }
fn alle_neu_dabei(c: &rusqlite::Connection, vorher: &Zugaenge) -> rusqlite::Result<Vec<i64>> {
    let mut fotos = vec![];
    for (z, v) in vorher { fotos.extend(crate::freigabe::neu_dabei(c, *z, v)?); }
    Ok(fotos)
}

fn setze_zettel(m: &Mitte, link: i64, zettel: &[i64]) -> R<()> {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    let vorher = zugaenge(&t, zettel.to_vec())?;
    t.execute("DELETE FROM link_zettel WHERE link = ?", [link])?;
    for z in zettel { t.execute("INSERT OR IGNORE INTO link_zettel SELECT l.id, z.id FROM links l, lernzettel z WHERE l.id = ? AND l.art = 'einladung' AND z.id = ?", [link, *z])?; }
    let fotos = alle_neu_dabei(&t, &vorher)?;
    t.commit()?;
    crate::abschrift::fotos_weg(m, &fotos);
    Ok(())
}

/// Ändert, welche Lernzettel ein Link freigibt, auch für alle, die ihn schon benutzt haben.
pub async fn einladung_zettel(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(z): Json<Vec<i64>>) -> R<StatusCode> {
    setze_zettel(&m, id, &z)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn einladen(State(m): State<Mitte>, _: Admin, Json(zettel): Json<Vec<i64>>) -> R<Json<Einladung>> {
    let (id, token) = neuer_link(&m, "einladung", None, 7 * TAG, 35)?;
    setze_zettel(&m, id, &zettel)?;
    Ok(Json(Einladung { id, link: Some(token), gueltig_bis: jetzt() + 7 * TAG, genutzt: 0, hoechstens: 35, gesperrt: false, zettel }))
}

pub async fn einladung_sperren(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<StatusCode> {
    m.db.tu("UPDATE links SET gesperrt = 1 WHERE id = ? AND art = 'einladung'", [id])?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn konten(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Konto>>> {
    Ok(Json(m.db.alle("SELECT id, name, admin, seit, status, coalesce(email, ''), nachricht FROM nutzer ORDER BY status = 'wartet' DESC, admin DESC, name", [], |r| Ok(Konto {
        id: r.get(0)?, name: r.get(1)?, admin: r.get(2)?, seit: r.get(3)?, email: r.get(5)?, nachricht: r.get(6)?,
        stand: match r.get::<_, String>(4)?.as_str() { "aktiv" => KontoStand::Aktiv, "wartet" => KontoStand::Wartet, _ => KontoStand::Gesperrt },
    }))?))
}

pub async fn konto_loeschen(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<StatusCode> {
    let mut bilder = crate::chat::bilder_von(&m, id)?;
    bilder.extend(crate::abschrift::bilder_von(&m, id)?);
    bilder.extend(crate::anfragen::bilder_von(&m, id)?);
    if m.db.tu("DELETE FROM nutzer WHERE id = ? AND NOT admin", [id])? == 0 {
        return Err(Fehler::eingabe("Dieses Konto lässt sich nicht löschen."));
    }
    for b in bilder { let _ = std::fs::remove_file(b); }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn passwort_link(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<Json<NeuerLink>> {
    if m.db.zahl("SELECT count(*) FROM nutzer WHERE id = ?", [id])? == 0 {
        return Err(Fehler::fehlt());
    }
    m.db.tu("DELETE FROM links WHERE art = 'passwort' AND nutzer = ?", [id])?;
    Ok(Json(NeuerLink { link: neuer_link(&m, "passwort", Some(id), TAG, 1)?.1 }))
}
