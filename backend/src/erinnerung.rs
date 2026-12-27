//! Erinnerungen ans Lernen, auch wenn die App zu ist. Jede Person schaltet sie auf jedem Gerät selbst ein und wählt die Uhrzeit.
//!
//! Über Apple, Google und Mozilla geht nur ein leeres Klopfen. Den Text holt sich das Gerät danach selbst hier ab, mit der eigenen Anmeldung.
//! Wer sich abmeldet, bekommt nichts mehr: Die Erinnerung hängt an der Sitzung.
use crate::auth::{Nutzer, sitzung_aus};
use crate::db::{heute, jetzt};
use crate::{Fehler, Mitte, R, termine, umgebung};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use chrono::Timelike;
use gemeinsam::*;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use rusqlite::params;
use serde_json::json;
use std::sync::LazyLock;
use std::time::Duration;

/// Später kommt sie nicht mehr, etwa wenn der Server aus war. Nachts klopft niemand.
const SPAETESTENS: u32 = 120;

/// Folgt keiner Weiterleitung, sonst käme man damit an andere Rechner.
static BOTE: LazyLock<reqwest::Client> = LazyLock::new(|| reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).build().unwrap());

/// Der Schlüssel, an dem die Dienste diesen Server erkennen. Entsteht beim ersten Mal.
fn schluessel(m: &Mitte) -> R<EcdsaKeyPair> {
    let zufall = ring::rand::SystemRandom::new();
    let fehler = || Fehler::intern("Schlüssel der Erinnerungen");
    if m.db.zahl("SELECT count(*) FROM einstellungen WHERE name = 'klopfen'", [])? == 0 {
        let neu = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &zufall).map_err(|_| fehler())?;
        m.db.tu("INSERT OR IGNORE INTO einstellungen VALUES ('klopfen', ?)", [B64.encode(neu.as_ref())])?;
    }
    let da: String = m.db.eins("SELECT wert FROM einstellungen WHERE name = 'klopfen'", [], |r| r.get(0))?.ok_or_else(fehler)?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &B64.decode(da).map_err(|_| fehler())?, &zufall).map_err(|_| fehler())
}

/// Nur die Dienste der Browser, sonst könnte jemand den Server beliebige Adressen aufrufen lassen.
fn erlaubt(adresse: &str) -> Option<reqwest::Url> {
    let u = reqwest::Url::parse(adresse).ok()?;
    let h = u.host_str()?;
    let gut = matches!(h, "fcm.googleapis.com" | "updates.push.services.mozilla.com" | "web.push.apple.com") || [".push.apple.com", ".notify.windows.com", ".push.services.mozilla.com"].iter().any(|e| h.ends_with(e));
    (gut && u.scheme() == "https" && u.port().is_none() && u.username().is_empty() && u.password().is_none() && adresse.len() <= 1000).then_some(u)
}

fn sitzung(h: &HeaderMap) -> R<String> { sitzung_aus(h).ok_or_else(Fehler::anmelden) }

pub async fn stand(State(m): State<Mitte>, _: Nutzer, h: HeaderMap) -> R<Json<ErinnerungStand>> {
    let minute = m.db.eins("SELECT minute FROM erinnerungen WHERE sitzung = ?", [sitzung(&h)?], |r| r.get(0))?;
    Ok(Json(ErinnerungStand { schluessel: B64.encode(schluessel(&m)?.public_key().as_ref()), minute }))
}

pub async fn setzen(State(m): State<Mitte>, _: Nutzer, h: HeaderMap, Json(e): Json<ErinnerungNeu>) -> R<StatusCode> {
    if erlaubt(&e.adresse).is_none() { return Err(Fehler::eingabe("Dieser Browser kann keine Erinnerungen empfangen.")); }
    if !(6 * 60..22 * 60).contains(&e.minute) { return Err(Fehler::eingabe("Wähle eine Uhrzeit zwischen 6 und 22 Uhr.")); }
    // Ist die Uhrzeit heute schon vorbei, beginnt es morgen.
    let zuletzt = if e.minute <= minute_jetzt() { heute().to_string() } else { String::new() };
    m.db.tu("DELETE FROM erinnerungen WHERE adresse = ?", [&e.adresse])?;
    m.db.tu("INSERT OR REPLACE INTO erinnerungen (sitzung, adresse, minute, zuletzt) VALUES (?, ?, ?, ?)", params![sitzung(&h)?, e.adresse, e.minute, zuletzt])?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn aus(State(m): State<Mitte>, _: Nutzer, h: HeaderMap) -> R<StatusCode> {
    m.db.tu("DELETE FROM erinnerungen WHERE sitzung = ?", [sitzung(&h)?])?;
    Ok(StatusCode::NO_CONTENT)
}

/// Klopft gleich einmal an, damit man sieht, dass es geht.
pub async fn probe(State(m): State<Mitte>, n: Nutzer, h: HeaderMap) -> R<StatusCode> {
    let s = sitzung(&h)?;
    let adresse: String = m.db.eins("SELECT adresse FROM erinnerungen WHERE sitzung = ?", [&s], |r| r.get(0))?.ok_or_else(|| Fehler::eingabe("Schalte die Erinnerung zuerst ein."))?;
    if m.zaehler.nimm(n.0.id, "klopfen", &[(3600, 10)]).is_err() { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, "Das war oft genug. Versuche es später noch einmal.".into())); }
    if klopfe(&m, &s, &adresse).await? { Ok(StatusCode::NO_CONTENT) } else { Err(Fehler(StatusCode::BAD_GATEWAY, "Die Erinnerung ist nicht angekommen. Schalte sie aus und wieder ein.".into())) }
}

/// Holt sich das Gerät ab, nachdem es angeklopft wurde.
pub async fn text(State(m): State<Mitte>, n: Nutzer) -> R<Json<Erinnerungstext>> {
    Ok(Json(Erinnerungstext { text: was(&termine::heute_fuer(&m, &n)?).unwrap_or_else(|| "So sieht eine Erinnerung aus. Heute ist nichts mehr zu tun.".into()) }))
}

/// Was heute zu tun ist, in einem Satz. None: nichts.
fn was(h: &Heute) -> Option<String> {
    let arbeit = |t: i64| match t { 0 => "Heute ist die Arbeit.".to_string(), 1 => "Morgen ist die Arbeit.".into(), t => format!("Die Arbeit ist in {t} Tagen.") };
    if let Some(s) = h.schritte.first() {
        let wo = if s.fach.is_empty() { &s.titel } else { &s.fach };
        return Some(format!("Heute etwa {} Minuten {wo}.{}", s.minuten.max(1), s.tage.filter(|t| (0..=14).contains(t)).map(|t| format!(" {}", arbeit(t))).unwrap_or_default()));
    }
    match (h.vokabeln, h.fehler) { (0, 0) => None, (0, 1) => Some("Eine Aufgabe aus deinem Fehlerheft wartet.".into()), (0, f) => Some(format!("{f} Aufgaben aus deinem Fehlerheft warten.")), (1, _) => Some("Eine Vokabel ist heute dran.".into()), (v, _) => Some(format!("{v} Vokabeln sind heute dran.")) }
}

fn minute_jetzt() -> u32 { let t = chrono::Utc::now().with_timezone(&chrono_tz::Europe::Berlin); t.hour() * 60 + t.minute() }

/// Schickt das leere Klopfen. Falsch: Der Dienst hat es nicht angenommen. Gibt es das Gerät nicht mehr, verschwindet die Erinnerung.
async fn klopfe(m: &Mitte, sitzung: &str, adresse: &str) -> R<bool> {
    let Some(u) = erlaubt(adresse) else { return Ok(false) };
    let paar = schluessel(m)?;
    let teil = |v: serde_json::Value| B64.encode(v.to_string());
    let kopf = format!("{}.{}", teil(json!({"typ": "JWT", "alg": "ES256"})), teil(json!({"aud": format!("https://{}", u.host_str().unwrap_or_default()), "exp": jetzt() + 12 * 3600, "sub": umgebung("BASIS_URL", "https://localhost")})));
    let unterschrift = paar.sign(&ring::rand::SystemRandom::new(), kopf.as_bytes()).map_err(|_| Fehler::intern("Unterschrift"))?;
    let ausweis = format!("vapid t={kopf}.{}, k={}", B64.encode(unterschrift.as_ref()), B64.encode(paar.public_key().as_ref()));
    let r = BOTE.post(m.netz.ziel(&u)).header("Authorization", ausweis).header("TTL", "14400").header("Content-Length", "0").body("").send().await;
    let Ok(r) = r else { return Ok(false) };
    if matches!(r.status().as_u16(), 404 | 410) { m.db.tu("DELETE FROM erinnerungen WHERE sitzung = ?", [sitzung])?; }
    if !r.status().is_success() { eprintln!("Erinnerung: {} von {}", r.status(), u.host_str().unwrap_or_default()); }
    Ok(r.status().is_success())
}

/// Alle, deren Uhrzeit gekommen ist und die heute noch nichts bekommen haben.
pub async fn schicke_faellige(m: &Mitte, minute: u32) -> R<()> {
    let tag = heute().to_string();
    let faellig = m.db.alle("SELECT e.sitzung, e.adresse, e.minute, n.id FROM erinnerungen e JOIN sitzungen s ON s.hash = e.sitzung JOIN nutzer n ON n.id = s.nutzer WHERE e.minute <= ? AND e.zuletzt != ? AND s.bis > ? AND n.status = 'aktiv'", params![minute, tag, jetzt()],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, u32>(2)?, r.get::<_, i64>(3)?)))?;
    for (sitzung, adresse, soll, id) in faellig {
        // Erst merken: Lieber fällt eine aus, als dass sie jede Minute kommt.
        m.db.tu("UPDATE erinnerungen SET zuletzt = ? WHERE sitzung = ?", [&tag, &sitzung])?;
        let n = Nutzer(Ich { id, name: String::new(), admin: m.db.zahl("SELECT admin FROM nutzer WHERE id = ?", [id])? != 0 });
        if minute - soll > SPAETESTENS || was(&termine::heute_fuer(m, &n)?).is_none() { continue; }
        klopfe(m, &sitzung, &adresse).await?;
    }
    Ok(())
}

pub async fn arbeite(m: Mitte) {
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        if let Err(f) = schicke_faellige(&m, minute_jetzt()).await { eprintln!("Erinnerungen: {}", f.1); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_dienste_der_browser() {
        for gut in ["https://fcm.googleapis.com/fcm/send/abc", "https://web.push.apple.com/QX", "https://updates.push.services.mozilla.com/wpush/v2/x", "https://wns2-par02p.notify.windows.com/w/?token=x"] { assert!(erlaubt(gut).is_some(), "{gut}"); }
        for schlecht in ["http://fcm.googleapis.com/x", "https://127.0.0.1/x", "https://fcm.googleapis.com:8080/x", "https://a@fcm.googleapis.com/x", "https://fcm.googleapis.com.boese.de/x", "https://boesepush.apple.com/x", "quatsch"] { assert!(erlaubt(schlecht).is_none(), "{schlecht}"); }
    }

    #[test]
    fn sagt_kurz_was_dran_ist() {
        let s = |tage| HeuteSchritt { pfad: 1, titel: "Herz".into(), fach: "Biologie".into(), was: vec![], minuten: 10, tage };
        let h = |schritte: Vec<HeuteSchritt>, fehler, vokabeln| Heute { schritte, termine: vec![], vorbei: vec![], fehler, fehler_alle: fehler, vokabeln, minuten: 0 };
        assert_eq!(was(&h(vec![s(Some(3))], 0, 0)).unwrap(), "Heute etwa 10 Minuten Biologie. Die Arbeit ist in 3 Tagen.");
        assert_eq!(was(&h(vec![s(Some(1))], 0, 0)).unwrap(), "Heute etwa 10 Minuten Biologie. Morgen ist die Arbeit.");
        assert_eq!(was(&h(vec![s(None)], 0, 0)).unwrap(), "Heute etwa 10 Minuten Biologie.");
        assert_eq!((was(&h(vec![], 1, 0)).unwrap().as_str(), was(&h(vec![], 0, 0))), ("Eine Aufgabe aus deinem Fehlerheft wartet.", None));
    }
}
