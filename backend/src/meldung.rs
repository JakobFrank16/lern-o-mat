//! „Aufgabe stimmt nicht“: Wer lernt, meldet eine Aufgabe, der Admin prüft sie. Er sieht die Aufgabe und den Grund, nie die Antwort und nicht, wer gemeldet hat.
use crate::auth::{Admin, Nutzer};
use crate::db::{als_json, aus_json, jetzt};
use crate::fehlerheft::teilaufgabe;
use crate::{Fehler, Mitte, R, arbeit, bearbeiten, durchgang, runde};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::*;
use rusqlite::params;

/// So viele Meldungen nimmt der Server je Person am Tag an.
const AM_TAG: usize = 30;

struct Fund { schluessel: String, zettel: i64, aufgabe: Aufgabe }

/// Holt die gemeldete Aufgabe dort, wo sie gerade steht. Geht nur bei eigenem Quiz, Lernpfad oder eigener Arbeit.
fn finde(m: &Mitte, n: &Nutzer, o: MeldeOrt) -> R<Fund> {
    match o {
        MeldeOrt::Quiz { runde, stelle } => { let f = runde::meine(m, n, runde)?.fragen.into_iter().nth(stelle).ok_or_else(Fehler::fehlt)?; Ok(Fund { schluessel: runde::schluessel(&f), zettel: f.zettel, aufgabe: f.aufgabe }) }
        MeldeOrt::Pfad { pfad, einheit, art, stelle } => {
            let u = durchgang::uebung(m, n, pfad, StationsOrt { einheit, art }, stelle)?;
            let zettel = m.db.eins("SELECT ganz FROM zettel WHERE id = ?", [u.aufgabe.kapitel], |r| r.get(0))?.ok_or_else(Fehler::fehlt)?;
            Ok(Fund { schluessel: u.schluessel, zettel, aufgabe: u.aufgabe })
        }
        MeldeOrt::Probe { bearbeitung, stelle } => {
            arbeit::bearbeitung(m, n, bearbeitung)?;
            let (id, zettel, aufgaben, quellen) = m.db.eins("SELECT p.id, p.zettel, p.aufgaben, p.quellen FROM probearbeiten p JOIN bearbeitungen b ON b.probearbeit = p.id WHERE b.id = ?", [bearbeitung],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, aus_json::<Vec<Aufgabe>>(&r.get::<_, String>(2)?), aus_json::<Vec<i64>>(&r.get::<_, String>(3)?))))?.ok_or_else(Fehler::fehlt)?;
            let aufgabe = teilaufgabe(&aufgaben, stelle).ok_or_else(Fehler::fehlt)?;
            // Die Arbeit eines Lernpfads ist aus anderen zusammengesetzt, ändern muss der Admin das Original.
            for q in quellen {
                let da: Vec<Aufgabe> = m.db.eins("SELECT aufgaben FROM probearbeiten WHERE id = ?", [q], |r| r.get::<_, String>(0))?.map(|a| aus_json(&a)).unwrap_or_default();
                if let Some(i) = da.iter().position(|a| *a == aufgaben[stelle]) { return Ok(Fund { schluessel: format!("a{q}-{i}"), zettel, aufgabe }); }
            }
            Ok(Fund { schluessel: format!("a{id}-{stelle}"), zettel, aufgabe })
        }
    }
}

pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(x): Json<NeueMeldung>) -> R<StatusCode> {
    if usize::from(x.grund) >= MELDEGRUENDE.len() || x.text.chars().count() > MELDUNG_LAENGE { return Err(Fehler::eingabe("Wähle einen Grund. Deine Bemerkung darf höchstens 500 Zeichen haben.")); }
    let f = finde(&m, &n, x.ort)?;
    if m.zaehler.nimm(n.0.id, "meldung", &[(86400, AM_TAG)]).is_err() { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, "Du hast heute schon viel gemeldet. Morgen geht es weiter.".into())); }
    // Zu derselben Aufgabe gibt es je Person nur eine Meldung.
    m.db.tu("INSERT INTO meldungen (nutzer, zettel, schluessel, aufgabe, grund, text, am) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET aufgabe = excluded.aufgabe, grund = excluded.grund, text = excluded.text, am = excluded.am",
        params![n.0.id, f.zettel, f.schluessel, als_json(&f.aufgabe), x.grund, x.text.trim(), jetzt()])?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn offene(m: &Mitte) -> R<u32> { Ok(m.db.zahl("SELECT count(DISTINCT schluessel) FROM meldungen", [])? as u32) }

/// Alle offenen Meldungen, je Aufgabe eine, die neueste zuerst. Zeigt die Aufgabe, wie sie jetzt ist.
pub async fn liste(State(m): State<Mitte>, _: Admin) -> R<Json<Vec<Meldung>>> {
    let zeilen = m.db.alle("SELECT x.id, x.schluessel, x.zettel, z.titel, x.aufgabe, x.grund, x.text, x.am FROM meldungen x JOIN lernzettel z ON z.id = x.zettel ORDER BY x.am DESC, x.id DESC", [],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, u8>(5)?, r.get::<_, String>(6)?, r.get::<_, i64>(7)?)))?;
    let mut aus = Vec::<(String, Meldung)>::new();
    for (id, schluessel, zettel, titel, aufgabe, grund, text, am) in zeilen {
        let grund = [MELDEGRUENDE.get(usize::from(grund)).copied().unwrap_or("Etwas anderes"), &text].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ");
        if let Some((_, da)) = aus.iter_mut().find(|x| x.0 == schluessel) { da.mal += 1; da.gruende.push(grund); continue; }
        let gemeldet: Aufgabe = aus_json(&aufgabe);
        let jetzige = runde::aufgabe_zu(&m, &schluessel)?;
        // Selbst bestellte Arbeiten gehören der Person, hier steht nur die gemeldete Aufgabe.
        let arbeit = match stelle(&schluessel) { Some((p, i)) => m.db.eins("SELECT aufgaben FROM probearbeiten WHERE id = ? AND pfad IS NULL AND nutzer IS NULL", [p], |r| r.get::<_, String>(0))?.and_then(|a| Some((p, teilaufgabe(&aus_json::<Vec<Aufgabe>>(&a), i)?))), None => None };
        // Aufgaben aus einer Darstellung verschwinden nur mit ihr, am Lernzettel.
        let (loeschbar, probe) = (jetzige.is_some() && !schluessel.starts_with('m'), arbeit.as_ref().map(|a| a.0));
        let a = jetzige.map(|f| f.aufgabe).or(arbeit.map(|a| a.1)).unwrap_or_else(|| gemeldet.clone());
        aus.push((schluessel, Meldung { id, zettel, titel, thema: gemeldet.thema, aufgabe: a, mal: 1, gruende: vec![grund], am, loeschbar, probe }));
    }
    Ok(Json(aus.into_iter().map(|x| x.1).collect()))
}

fn stelle(schluessel: &str) -> Option<(i64, usize)> { let (p, i) = schluessel.strip_prefix('a')?.split_once('-')?; Some((p.parse().ok()?, i.parse().ok()?)) }

fn schluessel_von(m: &Mitte, id: i64) -> R<String> { m.db.eins("SELECT schluessel FROM meldungen WHERE id = ?", [id], |r| r.get(0))?.ok_or_else(Fehler::fehlt) }

/// Erledigt: Alle Meldungen zu dieser Aufgabe verschwinden.
pub async fn erledigt(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<StatusCode> {
    m.db.tu("DELETE FROM meldungen WHERE schluessel = ?", [schluessel_von(&m, id)?])?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nimmt die gemeldete Frage aus dem Quiz und dem Lernpfad. Bei Fragen aus dem Lernzettel bleibt die frühere Fassung erhalten.
pub async fn aufgabe_weg(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>) -> R<StatusCode> {
    let s = schluessel_von(&m, id)?;
    let f = runde::aufgabe_zu(&m, &s)?.filter(|_| !s.starts_with('m')).ok_or_else(|| Fehler::eingabe("Diese Aufgabe lässt sich hier nicht löschen."))?;
    if let Some(q) = f.quelle {
        let mut inhalt: Inhalt = m.db.eins("SELECT inhalt FROM zettel WHERE id = ?", [q.zettel], |r| r.get::<_, String>(0))?.map(|i| aus_json(&i)).ok_or_else(Fehler::fehlt)?;
        inhalt.fragen.retain(|x| x.id != q.frage);
        bearbeiten::speichere(&m, q.zettel, None, &inhalt)?;
    } else if let Some(v) = f.vorrat { m.db.tu("DELETE FROM quizfragen WHERE id = ?", [v])?; }
    m.db.tu("DELETE FROM meldungen WHERE schluessel = ?", [s])?;
    Ok(StatusCode::NO_CONTENT)
}
