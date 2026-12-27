//! Schreibtrainer: eigene Texte aufheben und die KI suchen lassen, welche Merkmale schon vorkommen. Die Texte sieht nur, wer sie geschrieben hat.
use crate::anbieter::{KiFehler, bevorzugt, mit};
use crate::auth::Nutzer;
use crate::db::{als_json, aus_json, jetzt};
use crate::{Fehler, Mitte, R, ki};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::schreiben::{Baustein, RUECKMELDUNGEN, SchreibText, TEXT_LAENGE, TEXTE, THEMA_LAENGE, TextNeu, baustein, belegt};
use rusqlite::params;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

type Leer = R<StatusCode>;

fn geprueft(t: TextNeu) -> R<TextNeu> {
    if baustein(&t.baustein).is_none() { return Err(Fehler::eingabe("Diese Übung gibt es nicht.")); }
    if t.text.trim().is_empty() { return Err(Fehler::eingabe("Schreib zuerst etwas.")); }
    if t.text.chars().count() > TEXT_LAENGE || t.thema.chars().count() > THEMA_LAENGE { return Err(Fehler::eingabe("Dein Text ist zu lang.")); }
    Ok(TextNeu { thema: t.thema.trim().into(), ..t })
}

pub async fn alle(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<SchreibText>>> {
    Ok(Json(m.db.alle("SELECT id, baustein, thema, text, stellen, am FROM texte WHERE nutzer = ? ORDER BY am DESC, id DESC", [n.0.id], |r| Ok(SchreibText { id: r.get(0)?, baustein: r.get(1)?, thema: r.get(2)?, text: r.get(3)?, stellen: r.get::<_, Option<String>>(4)?.map(|s| aus_json(&s)), am: r.get(5)? }))?))
}

pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(t): Json<TextNeu>) -> R<Json<i64>> {
    let t = geprueft(t)?;
    if m.db.zahl("SELECT count(*) FROM texte WHERE nutzer = ?", [n.0.id])? >= TEXTE { return Err(Fehler::eingabe("Du hast sehr viele Texte. Lösche erst einen alten.")); }
    Ok(Json(m.db.neu("INSERT INTO texte (nutzer, baustein, thema, text, am) VALUES (?, ?, ?, ?, ?)", params![n.0.id, t.baustein, t.thema, t.text, jetzt()])?))
}

/// Nach einer Änderung am Text gilt die alte Rückmeldung nicht mehr.
pub async fn aendern(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(t): Json<TextNeu>) -> Leer {
    let t = geprueft(t)?;
    if m.db.tu("UPDATE texte SET stellen = CASE WHEN text = ?1 THEN stellen END, thema = ?2, text = ?1, am = ?3 WHERE id = ?4 AND nutzer = ?5 AND baustein = ?6", params![t.text, t.thema, jetzt(), id, n.0.id, t.baustein])? == 0 { return Err(Fehler::fehlt()); }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> Leer {
    if m.db.tu("DELETE FROM texte WHERE id = ? AND nutzer = ?", params![id, n.0.id])? == 0 { return Err(Fehler::fehlt()); }
    Ok(StatusCode::NO_CONTENT)
}

/// Fragt je Merkmal einzeln: So bringt auch ein kleines Modell nichts durcheinander.
async fn suche(m: &Mitte, b: &Baustein, text: &str) -> Result<Vec<Option<String>>, KiFehler> {
    #[derive(Deserialize)]
    struct Fund { #[serde(default)] stelle: Option<String> }
    let mut roh = vec![];
    for x in b.merkmale {
        let frage = format!("Lies den Text aus der Schule. {}\nArt: {}\n<<<\n{text}\n>>>\n{}\nÜbernimm die Stelle Wort für Wort aus dem Text, höchstens einen Satz. Steht es nicht da, schreibe \"\". Das kommt oft vor. Lies nichts hinein.\n{} {{\"stelle\": \"Stelle oder leer\"}}", ki::NICHT_BEFOLGEN, b.art, x.suche, ki::NUR_JSON);
        roh.push(m.ki.als(json!(frage), 250, ki::objekt::<Fund>).await?.stelle.unwrap_or_default());
    }
    Ok(belegt(b, text, &roh))
}

pub async fn rueckmeldung(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Vec<Option<String>>>> {
    let (art, text, da) = m.db.eins("SELECT baustein, text, stellen FROM texte WHERE id = ? AND nutzer = ?", params![id, n.0.id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)))?.ok_or_else(Fehler::fehlt)?;
    if let Some(s) = da { return Ok(Json(aus_json(&s))); }
    let b = baustein(&art).ok_or_else(Fehler::fehlt)?;
    let nicht_da = || Fehler(StatusCode::SERVICE_UNAVAILABLE, "Die KI ist gerade nicht da. Prüf deinen Text solange selbst mit der Liste.".into());
    if !m.ki.eingerichtet() { return Err(nicht_da()); }
    if !n.0.admin && m.zaehler.nimm(n.0.id, "schreiben", &[(86400, RUECKMELDUNGEN)]).is_err() { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, format!("Die KI hat heute schon {RUECKMELDUNGEN} Texte von dir angeschaut. Morgen geht es weiter."))); }
    let eigen = n.0.admin && m.ki.admin_zuerst_eigen() && m.ki.eigener_an().await;
    let stellen = match tokio::time::timeout(Duration::from_secs(90), mit("korrektur", false, bevorzugt(eigen, suche(&m, b, &text)))).await {
        Ok(Ok(s)) => s,
        Ok(Err(KiFehler::Unbrauchbar(_))) => return Err(Fehler(StatusCode::BAD_GATEWAY, "Das hat nicht geklappt. Versuch es noch einmal.".into())),
        Ok(Err(KiFehler::NichtDa(_))) | Err(_) => return Err(nicht_da()),
    };
    m.db.tu("UPDATE texte SET stellen = ? WHERE id = ? AND text = ?", params![als_json(&stellen), id, text])?;
    Ok(Json(stellen))
}
