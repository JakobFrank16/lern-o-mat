//! Tägliche Sicherung auf dem PC des Admins. Der PC holt sie ab, bekommt aber nur Verschlüsseltes: Was die anderen gelernt haben, steht darin und geht niemanden etwas an.
//! Öffnen lässt sie sich nur mit dem Wiederherstellungscode, den der Admin beim Einrichten einmal sieht (`lern-o-mat sicherung-oeffnen DATEI ZIEL`).
//!
//! Aufbau einer Datei: `MARKE`, 16 zufällige Byte, dann Blöcke mit 1 MB Inhalt und 16 Byte Prüfung (AES-256-GCM). Der Zähler steckt in jedem Block, der letzte ist als Ende markiert.
//! So fällt auf, wenn Blöcke fehlen, vertauscht oder verändert sind.
use crate::auth::{Admin, fingerabdruck, zufall};
use crate::db::{Db, als_json, aus_json, jetzt};
use crate::zweifaktor::{abtippbar, glatt};
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use gemeinsam::*;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

const MARKE: &[u8; 8] = b"LOMSICH1";
const BLOCK: usize = 1 << 20;
const PRUEFUNG: usize = 16;

/// Was der Server sich merkt, eine Zeile in `einstellungen`.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Ablage { schluessel: String, token: Option<String>, letzte: Option<i64>, groesse: i64, summe: String, seit: i64 }

fn lade(m: &Mitte) -> R<Option<Ablage>> { Ok(m.db.eins("SELECT wert FROM einstellungen WHERE name = 'sicherung'", [], |r| r.get::<_, String>(0))?.map(|s| aus_json(&s))) }
fn merke(m: &Mitte, a: &Ablage) -> R<()> { m.db.tu("INSERT OR REPLACE INTO einstellungen VALUES ('sicherung', ?)", [als_json(a)])?; Ok(()) }

/// Der Code hat 140 zufällige Bit, darum genügt eine einfache Ableitung.
fn schluessel(code: &str) -> [u8; 32] { Sha256::digest(format!("lern-o-mat sicherung {}", glatt(code))).into() }

pub async fn stand(State(m): State<Mitte>, _: Admin) -> R<Json<SicherungStand>> {
    let a = lade(&m)?;
    Ok(Json(a.map_or_else(SicherungStand::default, |a| SicherungStand { eingerichtet: true, verbunden: a.token.is_some(), letzte: a.letzte, groesse: a.groesse, seit: a.seit })))
}

/// Code zum Verbinden eines PCs. Beim ersten Mal, oder wenn der alte verloren ist, auch ein neuer Wiederherstellungscode.
pub async fn einrichten(State(m): State<Mitte>, _: Admin, Json(neu): Json<bool>) -> R<Json<SicherungNeu>> {
    let da = lade(&m)?;
    let mut wieder = String::new();
    if neu || da.is_none() {
        wieder = abtippbar(7, 4);
        merke(&m, &Ablage { schluessel: B64.encode(schluessel(&wieder)), seit: jetzt(), ..da.unwrap_or_default() })?;
    }
    let (code, minuten) = m.sicherer.gib();
    Ok(Json(SicherungNeu { code, minuten, wiederherstellen: wieder }))
}

pub async fn trennen(State(m): State<Mitte>, _: Admin) -> R<StatusCode> {
    if let Some(mut a) = lade(&m)? { a.token = None; merke(&m, &a)?; }
    Ok(StatusCode::NO_CONTENT)
}

/// Ruft das Skript auf dem PC auf, der Code ist der Ausweis. Ein früher verbundener PC bekommt danach nichts mehr.
pub async fn verbinden(State(m): State<Mitte>, Json(a): Json<KiVerbinden>) -> R<Json<SicherungZugang>> {
    let falsch = || Fehler(StatusCode::UNAUTHORIZED, "Der Code stimmt nicht oder ist abgelaufen. Hol dir in der App einen neuen.".into());
    if !m.sicherer.nimm(&a.code) { return Err(falsch()); }
    let mut da = lade(&m)?.ok_or_else(falsch)?;
    let token = zufall();
    da.token = Some(fingerabdruck(&token));
    merke(&m, &da)?;
    Ok(Json(SicherungZugang { token }))
}

fn ausweis(m: &Mitte, h: &HeaderMap) -> R<Ablage> {
    let nein = || Fehler(StatusCode::UNAUTHORIZED, "Dieser PC ist nicht mehr verbunden.".into());
    let token = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).ok_or_else(nein)?;
    lade(m)?.filter(|a| a.token.as_deref() == Some(&fingerabdruck(token))).ok_or_else(nein)
}

/// Die verschlüsselte Kopie von jetzt.
pub async fn datei(State(m): State<Mitte>, h: HeaderMap) -> R<Response> {
    let mut a = ausweis(&m, &h)?;
    let _eine = m.sichern.try_acquire().map_err(|_| Fehler(StatusCode::TOO_MANY_REQUESTS, "Es läuft schon eine Sicherung.".into()))?;
    let key: [u8; 32] = B64.decode(&a.schluessel).ok().and_then(|k| k.try_into().ok()).ok_or_else(|| Fehler::intern("Schlüssel der Sicherung"))?;
    let (db, ordner) = (m.db.clone(), m.daten.join("sicherung"));
    let (datei, laenge, summe) = tokio::task::spawn_blocking(move || packe(&db, &ordner, &key)).await.ok().and_then(|r| r.map_err(|e| eprintln!("Sicherung: {e}")).ok()).ok_or_else(|| Fehler::intern("Sicherung"))?;
    (a.summe, a.groesse) = (summe.clone(), laenge as i64);
    merke(&m, &a)?;
    let strom = tokio_util::io::ReaderStream::new(tokio::fs::File::from_std(datei));
    // Mit Angabe der Kodierung packt der Server es nicht noch einmal ein, und die Länge bleibt bekannt.
    Ok(([(header::CONTENT_TYPE, "application/octet-stream".to_string()), (header::CONTENT_LENGTH, laenge.to_string()), (header::CONTENT_ENCODING, "identity".into()), (header::HeaderName::from_static("x-pruefsumme"), summe)], Body::from_stream(strom)).into_response())
}

/// Der PC meldet, dass die Datei vollständig bei ihm liegt.
pub async fn fertig(State(m): State<Mitte>, h: HeaderMap, Json(summe): Json<String>) -> R<StatusCode> {
    let mut a = ausweis(&m, &h)?;
    if a.summe.is_empty() || a.summe != summe { return Err(Fehler::eingabe("Die Datei ist nicht vollständig angekommen.")); }
    a.letzte = Some(jetzt());
    merke(&m, &a)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Kopiert die Datenbank, verschlüsselt sie und löscht die Kopie sofort. Auch die verschlüsselte Datei hat danach keinen Namen mehr und verschwindet, sobald sie verschickt ist.
fn packe(db: &Db, ordner: &Path, key: &[u8; 32]) -> Result<(File, u64, String), String> {
    let s = |e: std::io::Error| e.to_string();
    aufraeumen(ordner);
    std::fs::create_dir_all(ordner).map_err(s)?;
    let (offen, zu) = (ordner.join("kopie.db"), ordner.join("kopie.lomsich"));
    let ergebnis = (|| {
        db.kopiere(&offen).map_err(|e| e.to_string())?;
        verschluessle(&mut File::open(&offen).map_err(s)?, &mut BufWriter::new(File::create(&zu).map_err(s)?), key)?;
        std::fs::remove_file(&offen).map_err(s)?;
        let (mut h, mut f) = (Sha256::new(), File::open(&zu).map_err(s)?);
        let laenge = std::io::copy(&mut f, &mut h).map_err(s)?;
        Ok((File::open(&zu).map_err(s)?, laenge, h.finalize().iter().map(|b| format!("{b:02x}")).collect()))
    })();
    aufraeumen(ordner);
    ergebnis
}

/// Reste einer unterbrochenen Sicherung.
pub fn aufraeumen(ordner: &Path) { let _ = std::fs::remove_dir_all(ordner); }

/// Jede Datei hat ihren eigenen Schlüssel. So darf der Zähler immer bei null beginnen.
fn schloss(key: &[u8; 32], salz: &[u8]) -> LessSafeKey {
    let k = ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key), salz);
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, k.as_ref()).expect("32 Byte"))
}
fn nonce(nr: u64, ende: bool) -> Nonce { let mut n = [0; 12]; n[..8].copy_from_slice(&nr.to_be_bytes()); n[11] = u8::from(ende); Nonce::assume_unique_for_key(n) }

/// Füllt den Puffer, soweit es geht.
fn lies(von: &mut impl Read, puffer: &mut [u8]) -> std::io::Result<usize> {
    let mut da = 0;
    while da < puffer.len() { match von.read(&mut puffer[da..])? { 0 => break, n => da += n } }
    Ok(da)
}

fn verschluessle(von: &mut impl Read, nach: &mut impl Write, key: &[u8; 32]) -> Result<(), String> {
    let s = |e: std::io::Error| e.to_string();
    let salz: [u8; 16] = rand::random();
    let k = schloss(key, &salz);
    nach.write_all(MARKE).and_then(|()| nach.write_all(&salz)).map_err(s)?;
    let mut puffer = vec![0; BLOCK];
    for nr in 0.. {
        let n = lies(von, &mut puffer).map_err(s)?;
        let pruefung = k.seal_in_place_separate_tag(nonce(nr, n < BLOCK), Aad::empty(), &mut puffer[..n]).map_err(|_| "Verschlüsseln")?;
        nach.write_all(&puffer[..n]).and_then(|()| nach.write_all(pruefung.as_ref())).map_err(s)?;
        if n < BLOCK { break; }
    }
    nach.flush().map_err(s)
}

fn entschluessle(von: &mut impl Read, nach: &mut impl Write, key: &[u8; 32]) -> Result<(), String> {
    let s = |e: std::io::Error| e.to_string();
    let mut kopf = [0; 24];
    if lies(von, &mut kopf).map_err(s)? < 24 || &kopf[..8] != MARKE { return Err("Das ist keine Sicherung vom Lern-O-Mat.".into()); }
    let k = schloss(key, &kopf[8..]);
    let mut puffer = vec![0; BLOCK + PRUEFUNG];
    for nr in 0.. {
        let n = lies(von, &mut puffer).map_err(s)?;
        let ende = n < puffer.len();
        let klar = k.open_in_place(nonce(nr, ende), Aad::empty(), &mut puffer[..n]).map_err(|_| if nr == 0 { "Der Code passt nicht zu dieser Sicherung, oder die Datei ist beschädigt." } else { "Die Datei ist beschädigt oder nicht vollständig." })?;
        nach.write_all(klar).map_err(s)?;
        if ende { break; }
    }
    nach.flush().map_err(s)
}

/// Für den Notfall: macht aus einer Sicherung wieder eine Datenbank. Überschreibt nichts.
pub fn oeffne(datei: &Path, ziel: &Path, code: &str) -> Result<(), String> {
    if ziel.exists() { return Err(format!("{} gibt es schon.", ziel.display())); }
    let mut von = BufReader::new(File::open(datei).map_err(|e| format!("{}: {e}", datei.display()))?);
    let halb = ziel.with_extension("unfertig");
    let fertig = (|| {
        let mut o = std::fs::OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        entschluessle(&mut von, &mut BufWriter::new(o.write(true).create_new(true).open(&halb).map_err(|e| format!("{}: {e}", halb.display()))?), &schluessel(code))?;
        let c = rusqlite::Connection::open(&halb).map_err(|e| e.to_string())?;
        let gut: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|e| e.to_string())?;
        if gut == "ok" { Ok(()) } else { Err(format!("Die Datenbank ist beschädigt: {gut}")) }
    })();
    if fertig.is_err() { let _ = std::fs::remove_file(&halb); return fertig; }
    std::fs::rename(&halb, ziel).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_unveraendert_und_mit_dem_richtigen_code() {
        let key = schluessel("abcd-efgh");
        assert_eq!(key, schluessel(" ABCD EFGH "), "Schreibweise ist egal");
        for n in [0, 5, BLOCK - 1, BLOCK, BLOCK + 1, 2 * BLOCK] {
            let klar: Vec<u8> = (0..n).map(|i| (i * 7 % 251) as u8).collect();
            let (mut zu, mut auf) = (vec![], vec![]);
            verschluessle(&mut &klar[..], &mut zu, &key).unwrap();
            entschluessle(&mut &zu[..], &mut auf, &key).unwrap();
            assert_eq!(auf, klar, "{n}");
            let schlecht = |x: &[u8], k: &[u8; 32]| entschluessle(&mut &x[..], &mut vec![], k).is_err();
            assert!(schlecht(&zu, &schluessel("anders")) && schlecht(&zu[..zu.len() - 1], &key) && schlecht(b"LOMSICH1", &key));
            let mut kaputt = zu.clone();
            *kaputt.last_mut().unwrap() ^= 1;
            assert!(schlecht(&kaputt, &key));
            // Hinten abgeschnitten, genau zwischen zwei Blöcken.
            if n > BLOCK { assert!(schlecht(&zu[..24 + BLOCK + PRUEFUNG], &key)); }
        }
    }
}
