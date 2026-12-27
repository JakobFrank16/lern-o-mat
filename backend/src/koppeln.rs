//! Verbindet einen PC mit dem ai-connector, ohne dass jemand dessen Passwort eintippt: Der Admin holt einen Code, das Skript auf dem PC löst ihn ein.
//! Der Lern-O-Mat fragt den ai-connector auf demselben Server. Dessen Anmeldung muss deshalb nicht im Internet stehen.
use crate::auth::{Admin, fingerabdruck};
use crate::db::jetzt;
use crate::zweifaktor::{abtippbar, glatt};
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::*;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;

const GILT: i64 = 600;

/// Der eine offene Code, nur als Prüfsumme und nur im Speicher. Knapp 40 Bit in 10 Minuten lassen sich nicht erraten.
#[derive(Default)]
pub struct Koppler(Mutex<Option<(String, i64)>>);
impl Koppler {
    /// Ein neuer Code, der einen früheren ablöst, und wie viele Minuten er gilt.
    pub fn gib(&self) -> (String, u32) {
        let code = abtippbar(2, 4);
        *self.0.lock().unwrap() = Some((fingerabdruck(&glatt(&code)), jetzt() + GILT));
        (code, (GILT / 60) as u32)
    }
    /// Stimmt der Code noch? Danach ist er verbraucht.
    pub fn nimm(&self, code: &str) -> bool {
        let hash = fingerabdruck(&glatt(code));
        self.0.lock().unwrap().take_if(|(h, bis)| *h == hash || *bis < jetzt()).is_some_and(|(h, bis)| h == hash && bis >= jetzt())
    }
}
#[cfg(test)]
impl Koppler { pub fn laeuft_ab(&self) { if let Some(k) = self.0.lock().unwrap().as_mut() { k.1 = 0; } } }

async fn frage(m: &Mitte, art: reqwest::Method, pfad: &str, daten: Option<Value>) -> R<Value> {
    let geht_nicht = || Fehler(StatusCode::BAD_GATEWAY, "Der KI-Server antwortet nicht. Versuche es später noch einmal.".into());
    let l = m.ki.lokal.as_ref().filter(|l| !l.geraet.is_empty()).ok_or_else(|| Fehler::eingabe("Es ist kein KI-Server eingerichtet."))?;
    let mut r = m.ki.client.request(art, format!("{}{pfad}", l.url)).bearer_auth(&l.geraet).timeout(Duration::from_secs(20));
    if let Some(d) = daten { r = r.json(&d); }
    let r = r.send().await.map_err(|_| geht_nicht())?;
    if r.status() == reqwest::StatusCode::NOT_FOUND { return Err(Fehler::fehlt()); }
    if !r.status().is_success() { eprintln!("ai-connector {pfad}: {}", r.status()); return Err(geht_nicht()); }
    let t = r.text().await.map_err(|_| geht_nicht())?;
    if t.is_empty() { Ok(Value::Null) } else { serde_json::from_str(&t).map_err(|_| geht_nicht()) }
}

pub async fn liste(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<KiPc>>> {
    let v = frage(&m, reqwest::Method::GET, "/api/workers", None).await?;
    Ok(Json(v.as_array().into_iter().flatten().filter_map(|w| Some(KiPc { id: w["id"].as_str()?.into(), name: w["name"].as_str().unwrap_or("PC").into(), verbunden: w["connected"] == true })).collect()))
}

pub async fn neuer_code(State(m): State<Mitte>, _: Admin) -> R<Json<KiCode>> {
    if m.ki.lokal.as_ref().is_none_or(|l| l.geraet.is_empty()) { return Err(Fehler::eingabe("Es ist kein KI-Server eingerichtet.")); }
    let (code, minuten) = m.koppler.gib();
    Ok(Json(KiCode { code, minuten }))
}

/// Ruft das Skript auf dem PC auf, ohne Anmeldung: Der Code ist der Ausweis. Er gilt einmal.
pub async fn einloesen(State(m): State<Mitte>, Json(a): Json<KiVerbinden>) -> R<Json<KiZugang>> {
    let hash = fingerabdruck(&glatt(&a.code));
    let offen = m.koppler.0.lock().unwrap().take_if(|(h, bis)| *h == hash || *bis < jetzt()).filter(|(h, bis)| *h == hash && *bis >= jetzt());
    let Some(offen) = offen else { return Err(Fehler(StatusCode::UNAUTHORIZED, "Der Code stimmt nicht oder ist abgelaufen. Hol dir in der App einen neuen.".into())) };
    let name: String = a.name.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string();
    let name = if name.is_empty() { "PC".to_string() } else { name };
    let da = async {
        let alte = frage(&m, reqwest::Method::GET, "/api/workers", None).await?;
        let neu = frage(&m, reqwest::Method::POST, "/api/workers", Some(json!({"name": name}))).await?;
        let (Some(token), Some(id)) = (neu["token"].as_str(), neu["worker"]["id"].as_str()) else { return Err(Fehler(StatusCode::BAD_GATEWAY, "Der KI-Server antwortet nicht richtig.".into())) };
        // Der frühere Zugang desselben PCs gilt nicht mehr.
        for w in alte.as_array().into_iter().flatten().filter(|w| w["name"] == name.as_str()) {
            if let Some(alt) = w["id"].as_str().filter(|i| nummer(i)) { let _ = frage(&m, reqwest::Method::DELETE, &format!("/api/workers/{alt}"), None).await; }
        }
        Ok(Json(KiZugang { token: token.into(), id: id.into() }))
    }.await;
    // Lag es nicht am Code, darf man ihn noch einmal benutzen, außer es gibt schon einen neueren.
    if da.is_err() { m.koppler.0.lock().unwrap().get_or_insert(offen); }
    da
}

fn nummer(id: &str) -> bool { !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) }

pub async fn trenne(State(m): State<Mitte>, _: Admin, Path(id): Path<String>) -> R<StatusCode> {
    if !nummer(&id) { return Err(Fehler::fehlt()); }
    frage(&m, reqwest::Method::DELETE, &format!("/api/workers/{id}"), None).await?;
    Ok(StatusCode::NO_CONTENT)
}
