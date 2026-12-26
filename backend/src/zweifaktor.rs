//! Zweiter Schritt beim Anmelden: sechs Ziffern aus einer Authenticator-App (TOTP nach RFC 6238), dazu Ersatzcodes.
//! Nur für den Admin, denn sein Konto sieht alle Personen und kann einen PC mit der KI verbinden.
use crate::auth::{Nutzer, fingerabdruck, passwort_stimmt, sitzung_aus};
use crate::db::jetzt;
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use gemeinsam::*;
use hmac::{Hmac, Mac};
use rand::Rng;
use rusqlite::params;

const DAUER: i64 = 30;
const ERSATZ: usize = 8;
/// Ohne Zeichen, die sich verwechseln lassen.
const ZEICHEN: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// Zufälliger Code zum Abtippen, in Gruppen mit Strich.
pub fn abtippbar(gruppen: usize, laenge: usize) -> String {
    let mut z = rand::rng();
    (0..gruppen).map(|_| (0..laenge).map(|_| ZEICHEN[z.random_range(0..ZEICHEN.len())] as char).collect::<String>()).collect::<Vec<_>>().join("-")
}

/// Leerzeichen, Striche und Kleinschreibung beim Eintippen sind egal.
pub fn glatt(code: &str) -> String { code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect() }

fn ziffern(geheim: &[u8], schritt: i64) -> String {
    let mut h = Hmac::<sha1::Sha1>::new_from_slice(geheim).expect("jede Länge geht");
    h.update(&schritt.to_be_bytes());
    let h = h.finalize().into_bytes();
    let ab = (h[19] & 15) as usize;
    let zahl = u32::from_be_bytes([h[ab] & 127, h[ab + 1], h[ab + 2], h[ab + 3]]);
    format!("{:06}", zahl % 1_000_000)
}

fn base32(b: &[u8]) -> String {
    let bits: String = b.iter().map(|x| format!("{x:08b}")).collect();
    bits.as_bytes().chunks(5).map(|c| {
        let n = c.iter().chain(b"00000").take(5).fold(0, |n, x| n * 2 + (x - b'0') as usize);
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[n] as char
    }).collect()
}

fn url_sicher(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// Bild zum Abfotografieren, schwarz auf weiß, auch in dunkler Ansicht.
fn qr(text: &str) -> R<String> {
    let q = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).map_err(|_| Fehler::intern("QR-Code"))?;
    let n = q.size();
    let felder: String = (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).filter(|(x, y)| q.get_module(*x, *y)).map(|(x, y)| format!("M{} {}h1v1h-1z", x + 4, y + 4)).collect();
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {0}\" shape-rendering=\"crispEdges\"><path fill=\"#fff\" d=\"M0 0h{0}v{0}H0z\"/><path d=\"{felder}\"/></svg>", n + 8);
    Ok(format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(svg)))
}

pub fn aktiv(m: &Mitte, nutzer: i64) -> R<bool> { Ok(m.db.zahl("SELECT count(*) FROM zweifaktor WHERE nutzer = ? AND aktiv", [nutzer])? > 0) }

/// Prüft den zweiten Schritt, wenn er eingeschaltet ist. Jeder Code gilt nur einmal.
pub fn verlange(m: &Mitte, nutzer: i64, code: &str) -> R<()> {
    if !aktiv(m, nutzer)? { return Ok(()); }
    if code.trim().is_empty() { return Err(Fehler(StatusCode::UNAUTHORIZED, CODE_FEHLT.into())); }
    pruefe(m, nutzer, code)
}

fn pruefe(m: &Mitte, nutzer: i64, code: &str) -> R<()> {
    // Hier zählt jeder Versuch: Wer das Passwort kennt, darf die Ziffern nicht durchprobieren.
    m.zaehler.nimm(nutzer, "code", &[(300, 6), (86400, 60)]).map_err(|_| Fehler(StatusCode::TOO_MANY_REQUESTS, "Zu viele Versuche. Warte ein paar Minuten.".into()))?;
    let code = glatt(code);
    let geheim: Vec<u8> = m.db.eins("SELECT geheim FROM zweifaktor WHERE nutzer = ?", [nutzer], |r| r.get(0))?.ok_or_else(Fehler::fehlt)?;
    let jetzt = jetzt() / DAUER;
    // Die Uhr am Handy darf etwas falsch gehen.
    for s in jetzt - 1..=jetzt + 1 {
        if ziffern(&geheim, s) == code && m.db.tu("UPDATE zweifaktor SET zuletzt = ?1 WHERE nutzer = ?2 AND zuletzt < ?1", [s, nutzer])? == 1 { return Ok(()); }
    }
    if m.db.tu("DELETE FROM ersatzcodes WHERE nutzer = ? AND hash = ?", params![nutzer, fingerabdruck(&code)])? == 1 { return Ok(()); }
    Err(Fehler(StatusCode::UNAUTHORIZED, "Der Code stimmt nicht. Nimm den, der gerade in der App steht.".into()))
}

fn nur_admin(n: &Nutzer) -> R<()> { if n.0.admin { Ok(()) } else { Err(Fehler(StatusCode::FORBIDDEN, "Das darf nur der Admin.".into())) } }

pub async fn stand(State(m): State<Mitte>, n: Nutzer) -> R<Json<ZweiFaktor>> {
    nur_admin(&n)?;
    Ok(Json(ZweiFaktor { an: aktiv(&m, n.0.id)?, ersatz: m.db.zahl("SELECT count(*) FROM ersatzcodes WHERE nutzer = ?", [n.0.id])? as u32 }))
}

/// Neues Geheimnis. Es gilt erst, wenn ein Code daraus bestätigt ist. Das Passwort schützt davor, dass jemand an einem offenen Gerät den Admin aussperrt.
pub async fn beginne(State(m): State<Mitte>, n: Nutzer, Json(passwort): Json<String>) -> R<Json<ZweiFaktorNeu>> {
    nur_admin(&n)?;
    m.zaehler.nimm(n.0.id, "zweifaktor", &[(300, 6)]).map_err(|_| Fehler(StatusCode::TOO_MANY_REQUESTS, "Zu viele Versuche. Warte 5 Minuten.".into()))?;
    let hash: String = m.db.eins("SELECT passwort FROM nutzer WHERE id = ?", [n.0.id], |r| r.get(0))?.ok_or_else(Fehler::fehlt)?;
    if passwort.len() > 200 || !passwort_stimmt(&m, passwort, hash).await { return Err(Fehler::eingabe("Das Passwort stimmt nicht.")); }
    let geheim = rand::random::<[u8; 20]>();
    if m.db.tu("INSERT INTO zweifaktor (nutzer, geheim) VALUES (?1, ?2) ON CONFLICT (nutzer) DO UPDATE SET geheim = ?2, zuletzt = 0 WHERE NOT aktiv", params![n.0.id, &geheim[..]])? == 0 {
        return Err(Fehler::eingabe("Der Code ist schon eingeschaltet."));
    }
    let schluessel = base32(&geheim);
    let link = format!("otpauth://totp/Lern-O-Mat:{}?secret={schluessel}&issuer=Lern-O-Mat", url_sicher(&n.0.name));
    Ok(Json(ZweiFaktorNeu { bild: qr(&link)?, link, schluessel }))
}

/// Schaltet ein und liefert die Ersatzcodes, nur dieses eine Mal. Andere Geräte müssen sich neu anmelden.
pub async fn bestaetige(State(m): State<Mitte>, n: Nutzer, h: HeaderMap, Json(code): Json<String>) -> R<Json<Vec<String>>> {
    nur_admin(&n)?;
    if aktiv(&m, n.0.id)? { return Err(Fehler::eingabe("Der Code ist schon eingeschaltet.")); }
    pruefe(&m, n.0.id, &code)?;
    let codes: Vec<String> = (0..ERSATZ).map(|_| abtippbar(2, 5)).collect();
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    t.execute("UPDATE zweifaktor SET aktiv = 1 WHERE nutzer = ?", [n.0.id])?;
    t.execute("DELETE FROM ersatzcodes WHERE nutzer = ?", [n.0.id])?;
    for x in &codes { t.execute("INSERT INTO ersatzcodes VALUES (?, ?)", params![n.0.id, fingerabdruck(&glatt(x))])?; }
    t.execute("DELETE FROM sitzungen WHERE nutzer = ? AND hash != ?", params![n.0.id, sitzung_aus(&h).unwrap_or_default()])?;
    t.commit()?;
    Ok(Json(codes))
}

pub async fn schalte_aus(State(m): State<Mitte>, n: Nutzer, Json(code): Json<String>) -> R<StatusCode> {
    nur_admin(&n)?;
    verlange(&m, n.0.id, &code)?;
    entferne(&m.db, n.0.id)?;
    Ok(StatusCode::NO_CONTENT)
}

fn entferne(db: &crate::db::Db, nutzer: i64) -> R<()> {
    db.tu("DELETE FROM zweifaktor WHERE nutzer = ?", [nutzer])?;
    db.tu("DELETE FROM ersatzcodes WHERE nutzer = ?", [nutzer])?;
    Ok(())
}

/// Notausgang auf dem Server, wenn Handy und Ersatzcodes weg sind: `lern-o-mat zweifaktor-aus NAME`.
pub fn notausgang(db: &crate::db::Db, name: &str) -> Result<(), String> {
    let id = db.eins("SELECT id FROM nutzer WHERE name = ?", [name], |r| r.get(0)).ok().flatten().ok_or(format!("Kein Konto mit dem Namen „{name}“."))?;
    entferne(db, id).map_err(|f| f.1)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Der Code, den die App am Handy gerade zeigt, `vor` Schritte später.
    pub fn code_jetzt(m: &Mitte, vor: i64) -> String {
        let g: Vec<u8> = m.db.eins("SELECT geheim FROM zweifaktor", [], |r| r.get(0)).unwrap().unwrap();
        ziffern(&g, jetzt() / DAUER + vor)
    }

    #[test]
    fn rechnet_wie_die_apps() {
        // Beispiele aus RFC 6238 (die letzten sechs Ziffern) und RFC 4648.
        let g = b"12345678901234567890";
        for (zeit, soll) in [(59, "287082"), (1111111109, "081804"), (1234567890, "005924"), (20000000000, "353130")] { assert_eq!(ziffern(g, zeit / DAUER), soll); }
        assert_eq!((base32(b"foobar").as_str(), base32(g).as_str()), ("MZXW6YTBOI", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"));
        assert_eq!((glatt(" ab-2 c"), url_sicher("Jo ß")), ("AB2C".into(), "Jo%20%C3%9F".into()));
        assert!(qr("otpauth://totp/x").unwrap().starts_with("data:image/svg+xml;base64,"));
        assert_ne!(abtippbar(2, 4), abtippbar(2, 4));
    }
}
