//! Probearbeiten: bestellen, im Prüfungsmodus schreiben, abgeben und bewerten lassen.
use crate::api::{arbeit_sichtbar, dateiname, probe_sichtbar, zettel_kurz};
use crate::auth::Nutzer;
use crate::db::{als_json, aus_json, jetzt};
use crate::{Fehler, Mitte, R, ki, lernen, runde, stand, verwaltung};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use gemeinsam::*;
use rusqlite::params;
use serde::Deserialize;
use std::collections::BTreeSet;

type Leer = R<StatusCode>;
const OK: Leer = Ok(StatusCode::NO_CONTENT);

/// So viele Arbeiten bewertet die KI je Mitschüler in 24 Stunden, sonst verbraucht eine Person das Kontingent aller.
const BEWERTUNGEN: usize = 20;
/// So viele eigene Arbeiten schreibt sie je Mitschüler in 24 Stunden.
const BESTELLUNGEN: usize = 3;
/// So viele eigene Arbeiten bleiben je Person.
const EIGENE: i64 = 40;

fn schluessel(m: &Mitte, n: &Nutzer) -> R<Notenschluessel> { Ok(verwaltung::profil_von(m, n.0.id)?.noten.unwrap_or_default()) }

fn moeglich(aufgaben: &[Aufgabe]) -> f64 { aufgaben.iter().map(|a| f64::from(a.punkte)).sum() }

/// Erreichte Punkte erst, wenn sie zu jeder Aufgabe feststehen.
fn erreicht(punkte: &[Option<f64>], aufgaben: &[Aufgabe]) -> Option<f64> {
    if punkte.len() != aufgaben.len() { return None; }
    punkte.iter().copied().sum()
}

// ── Auswahl ───────────────────────────────────────────────────────────────

fn liste(m: &Mitte, n: &Nutzer, wo: &str, zettel: i64) -> R<Vec<ProbearbeitKurz>> {
    let s = schluessel(m, n)?;
    let mut aus = vec![];
    for (id, titel, gesamt, aufgaben, schwer, eigen, stufe, minuten, fach) in m.db.alle(&format!("SELECT p.id, p.titel, p.gesamt, p.aufgaben, p.schwer, p.nutzer IS NOT NULL, p.stufe, p.minuten, z.fach FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel
            WHERE p.pfad IS NULL AND (?2 = 0 OR {wo}) AND (p.nutzer = ?1 OR {}) AND {} ORDER BY p.gesamt DESC, p.nutzer IS NULL, p.schwer, p.id DESC", probe_sichtbar("p"), arbeit_sichtbar()), [n.0.id, zettel],
        |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get::<_, bool>(2)?, r.get::<_, String>(3)?, r.get::<_, bool>(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))? {
        let aufgaben: Vec<Aufgabe> = aus_json(&aufgaben);
        let bearbeitungen = m.db.alle("SELECT id, abgegeben, punkte, am FROM bearbeitungen WHERE probearbeit = ? AND nutzer = ? ORDER BY id DESC", [id, n.0.id], |r| {
            let hat = erreicht(&aus_json::<Vec<Option<f64>>>(&r.get::<_, String>(2)?), &aufgaben);
            Ok(BearbeitungKurz { id: r.get(0)?, abgegeben: r.get(1)?, note: hat.and_then(|h| s.note(h, moeglich(&aufgaben))), prozent: hat.map(|h| prozent(h, moeglich(&aufgaben))), am: r.get(3)? })
        })?;
        // Arbeiten der alten Art nur noch für die, die sie schon angefangen haben.
        if gesamt || !bearbeitungen.is_empty() { aus.push(ProbearbeitKurz { id, titel, fach, alt: !gesamt, schwer, eigen, stufe, minuten, punkte: aufgaben.iter().map(|a| a.punkte).sum(), aufgaben: gruppen(&aufgaben).len() as u32, bearbeitungen }); }
    }
    Ok(aus)
}

/// Freigegebene und eigene Arbeiten zu einem Lernzettel.
pub fn zum_zettel(m: &Mitte, n: &Nutzer, zettel: i64) -> R<Vec<ProbearbeitKurz>> { liste(m, n, "CASE WHEN p.nutzer IS NULL THEN p.zettel = ?2 ELSE ?2 IN (SELECT value FROM json_each(p.mit)) END", zettel) }

pub async fn alle(State(m): State<Mitte>, n: Nutzer) -> R<Json<Arbeiten>> {
    let in_arbeit = m.db.alle("SELECT w.id, w.titel, a.status, a.fortschritt, coalesce(a.fehler, ''), coalesce((SELECT z.fach FROM lernzettel z WHERE z.id = json_extract(w.zettel, '$[0]')), '') FROM arbeitswuensche w LEFT JOIN auftraege a ON a.art = 'eigenarbeit' AND a.ziel = w.id WHERE w.nutzer = ? GROUP BY w.id HAVING a.id IS NULL OR a.id = max(a.id) ORDER BY w.id", [n.0.id], |r| {
        let status: Option<String> = r.get(2)?;
        let fehler: String = r.get(4)?;
        Ok(ArbeitInArbeit { id: r.get(0)?, titel: r.get(1)?, fach: r.get(5)?, meldung: r.get::<_, Option<String>>(3)?.unwrap_or_default(), fehler: if matches!(status.as_deref(), Some("wartet" | "laeuft")) { String::new() } else if fehler.is_empty() { "Das hat nicht geklappt.".into() } else { fehler } })
    })?;
    Ok(Json(Arbeiten { da: liste(&m, &n, "1", 0)?, in_arbeit }))
}

/// Bestellt eine neue Arbeit über einen oder mehrere Lernzettel.
pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(w): Json<NeueArbeit>) -> R<Json<i64>> {
    let ids: Vec<i64> = w.zettel.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    if ids.is_empty() || ids.len() > 6 || w.stufe > 3 || !ARBEIT_MINUTEN.contains(&w.minuten) { return Err(Fehler::eingabe("Wähle 1 bis 6 Lernzettel, eine Schwierigkeit und die Zeit.")); }
    let zettel: Vec<ZettelKurz> = ids.iter().map(|z| zettel_kurz(&m, &n, *z)).collect::<R<_>>()?;
    if zettel.iter().any(|z| !z.lesen) { return Err(Fehler::fehlt()); }
    if zettel.iter().any(|z| z.fach != zettel[0].fach) { return Err(Fehler::eingabe("Eine Arbeit gehört zu einem Fach. Wähle Lernzettel aus demselben Fach.")); }
    if m.ki.lokal.is_none() { return Err(Fehler::eingabe("Probearbeiten schreibt nur der eigene KI-Rechner, und der ist nicht eingerichtet.")); }
    if w.teilen && !(n.0.admin && ids.len() == 1) { return Err(Fehler::eingabe("Teilen geht nur mit einem einzelnen Lernzettel.")); }
    if m.db.zahl("SELECT count(*) FROM arbeitswuensche w JOIN auftraege a ON a.art = 'eigenarbeit' AND a.ziel = w.id WHERE w.nutzer = ? AND a.status IN ('wartet', 'laeuft')", [n.0.id])? >= if n.0.admin { 5 } else { 1 } { return Err(Fehler::eingabe("Es wird schon eine Probearbeit geschrieben.")); }
    if m.db.zahl("SELECT count(*) FROM probearbeiten WHERE nutzer = ?", [n.0.id])? >= EIGENE { return Err(Fehler::eingabe(&format!("Du hast schon {EIGENE} eigene Arbeiten. Lösche zuerst eine alte."))); }
    if !n.0.admin && m.zaehler.nimm(n.0.id, "eigenarbeit", &[(86400, BESTELLUNGEN)]).is_err() { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, format!("Du hast heute schon {BESTELLUNGEN} neue Arbeiten bestellt. Morgen geht es weiter."))); }
    let titel: String = match &zettel[..] { [a] => a.titel.clone(), l => l.iter().map(|z| z.titel.as_str()).collect::<Vec<_>>().join(", ") }.chars().take(110).collect();
    let id = m.db.neu("INSERT INTO arbeitswuensche (nutzer, titel, zettel, stufe, minuten, teilen, am) VALUES (?, ?, ?, ?, ?, ?, ?)", params![n.0.id, titel, als_json(&ids), w.stufe, w.minuten, w.teilen, jetzt()])?;
    ki::beauftrage(&m, "eigenarbeit", None, id)?;
    Ok(Json(id))
}

/// Bricht eine Bestellung ab oder räumt eine misslungene weg.
pub async fn wunsch_weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> Leer {
    if m.db.tu("DELETE FROM arbeitswuensche WHERE id = ? AND nutzer = ?", [id, n.0.id])? == 0 { return Err(Fehler::fehlt()); }
    m.db.tu("DELETE FROM auftraege WHERE art = 'eigenarbeit' AND ziel = ?", [id])?;
    OK
}

/// Löscht eine selbst bestellte Arbeit mit allen Ergebnissen dazu.
pub async fn weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> Leer {
    let fotos: Vec<i64> = m.db.alle("SELECT a.id FROM abschriften a JOIN bearbeitungen b ON b.id = a.bearbeitung JOIN probearbeiten p ON p.id = b.probearbeit WHERE p.id = ? AND p.nutzer = ?", [id, n.0.id], |r| r.get(0))?;
    if m.db.tu("DELETE FROM probearbeiten WHERE id = ? AND nutzer = ?", [id, n.0.id])? == 0 { return Err(Fehler::fehlt()); }
    crate::abschrift::fotos_weg(&m, &fotos);
    OK
}

// ── Schreiben ─────────────────────────────────────────────────────────────

/// Kapitel zu einer Aufgabe. Ältere Aufgaben kennen nur den Namen des Themas.
fn kapitel_zu(m: &Mitte, a: &Aufgabe, zettel: i64) -> R<(i64, i64)> {
    if a.kapitel != 0 { return Ok(m.db.eins("SELECT id, ganz FROM zettel WHERE id = ?", [a.kapitel], |r| Ok((r.get(0)?, r.get(1)?)))?.unwrap_or_default()); }
    Ok(m.db.eins("SELECT id, ganz FROM zettel WHERE ganz = ? AND thema = ? LIMIT 1", params![zettel, a.thema], |r| Ok((r.get(0)?, r.get(1)?)))?.unwrap_or_default())
}

/// Punkte je Thema, soweit sie feststehen.
fn themen(m: &Mitte, zettel: i64, aufgaben: &[Aufgabe], punkte: &[Option<f64>]) -> R<Vec<ThemaErgebnis>> {
    let mut aus = Vec::<ThemaErgebnis>::new();
    for (a, p) in aufgaben.iter().zip(punkte) {
        let Some(p) = p else { continue };
        let (kapitel, ganz) = kapitel_zu(m, a, zettel)?;
        match aus.iter_mut().find(|t| t.kapitel == kapitel && t.thema == a.thema) { Some(t) => { t.punkte += p; t.moeglich += a.punkte; } None => aus.push(ThemaErgebnis { kapitel, zettel: ganz, thema: a.thema.clone(), punkte: *p, moeglich: a.punkte }) }
    }
    Ok(aus)
}

pub fn bearbeitung(m: &Mitte, n: &Nutzer, id: i64) -> R<Bearbeitung> {
    let (mut b, bis, beginn) = m.db.eins(&format!("SELECT b.id, p.zettel, p.titel, z.klasse, p.schwer, p.minuten, p.aufgaben, b.antworten, b.punkte, b.abgegeben, b.feedback,
        (SELECT status FROM auftraege WHERE art = 'korrektur' AND ziel = b.id ORDER BY id DESC LIMIT 1), z.fach, p.stufe, b.beginn, b.bis, b.dauer, b.markiert
        FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit JOIN lernzettel z ON z.id = p.zettel WHERE b.id = ?2 AND b.nutzer = ?1 AND {}", arbeit_sichtbar()), [n.0.id, id], |r| {
        let feedback: Option<Vec<Rueckmeldung>> = r.get::<_, Option<String>>(10)?.map(|f| aus_json(&f));
        let (beginn, bis): (Option<i64>, Option<i64>) = (r.get(14)?, r.get(15)?);
        Ok((Bearbeitung { id: r.get(0)?, zettel: r.get(1)?, thema: r.get(2)?, klasse: r.get(3)?, schwer: r.get(4)?, minuten: r.get(5)?, aufgaben: aus_json(&r.get::<_, String>(6)?),
            antworten: aus_json(&r.get::<_, String>(7)?), punkte: aus_json(&r.get::<_, String>(8)?), abgegeben: r.get(9)?, note: None,
            korrektur: match (r.get::<_, Option<String>>(11)?.as_deref(), &feedback) {
                (Some("wartet" | "laeuft"), _) => Korrektur::Wartet,
                (Some("fehler"), _) => Korrektur::Fehler,
                // Die App hat nur die geschlossenen Aufgaben ausgewertet.
                (_, Some(f)) if f.contains(&Rueckmeldung::default()) => Korrektur::Keine,
                (_, Some(_)) => Korrektur::Fertig,
                _ => Korrektur::Keine,
            },
            feedback: feedback.unwrap_or_default(), fach: r.get(12)?, themen: vec![], stufe: r.get(13)?, begonnen: false, mit_zeit: bis.is_some(), rest: None, dauer: r.get(16)?, markiert: aus_json(&r.get::<_, String>(17)?), rat: vec![] }, bis, beginn))
    })?.ok_or_else(Fehler::fehlt)?;
    let hat = erreicht(&b.punkte, &b.aufgaben);
    b.note = hat.and_then(|h| schluessel(m, n).ok()?.note(h, moeglich(&b.aufgaben)));
    for a in &b.aufgaben { if !a.thema.is_empty() && !b.themen.contains(&a.thema) { b.themen.push(a.thema.clone()); } }
    // Vor dem Prüfungsmodus begonnene Arbeiten haben keinen Anfang, aber vielleicht schon Antworten.
    b.begonnen = beginn.is_some() || b.abgegeben || b.antworten.iter().any(|a| !a.trim().is_empty());
    if b.abgegeben { if hat.is_some() { b.rat = stand::rat_zu(m, n, &themen(m, b.zettel, &b.aufgaben, &b.punkte)?)?; } } else {
        b.rest = bis.map(|x| x - jetzt());
        for a in &mut b.aufgaben { a.ohne_loesung(); a.tipp.clear(); }
    }
    Ok(b)
}

/// Öffnet die angefangene Arbeit oder legt eine neue an. Die Zeit läuft erst nach `beginnen`.
pub async fn start(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> { oeffne(&m, &n, id) }

pub fn oeffne(m: &Mitte, n: &Nutzer, id: i64) -> R<Json<Bearbeitung>> {
    let aufgaben = m.db.eins(&format!("SELECT p.aufgaben FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel WHERE p.id = ?2 AND (p.pfad IS NULL OR p.pfad IN (SELECT id FROM pfade WHERE nutzer = ?1)) AND {}", arbeit_sichtbar()), [n.0.id, id], |r| r.get::<_, String>(0))?.ok_or_else(Fehler::fehlt)?;
    let b = match m.db.eins("SELECT id FROM bearbeitungen WHERE probearbeit = ? AND nutzer = ? AND NOT abgegeben", [id, n.0.id], |r| r.get(0))? {
        Some(b) => b,
        None => {
            let zahl = aus_json::<Vec<Aufgabe>>(&aufgaben).len();
            m.db.neu("INSERT INTO bearbeitungen (probearbeit, nutzer, antworten, punkte, am) VALUES (?, ?, ?, ?, ?)", params![id, n.0.id, als_json(&vec![""; zahl]), als_json(&vec![None::<f64>; zahl]), jetzt()])?
        }
    };
    Ok(Json(bearbeitung(m, n, b)?))
}

pub async fn eine(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> { Ok(Json(bearbeitung(&m, &n, id)?)) }

fn offen(m: &Mitte, n: &Nutzer, id: i64) -> R<Bearbeitung> {
    let b = bearbeitung(m, n, id)?;
    if b.abgegeben { return Err(Fehler(StatusCode::CONFLICT, "Diese Arbeit ist schon abgegeben.".into())); }
    Ok(b)
}

/// Startet die Arbeit, mit Zeitgrenze wie in der Prüfung oder ohne. Ohne Zeit weiterschreiben geht jederzeit, die Uhr neu stellen nicht.
pub async fn beginnen(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(mit_zeit): Json<bool>) -> R<Json<Bearbeitung>> {
    let b = offen(&m, &n, id)?;
    let bis = jetzt() + i64::from(b.minuten) * 60;
    m.db.tu("UPDATE bearbeitungen SET bis = CASE WHEN NOT ?1 THEN NULL WHEN beginn IS NULL THEN ?2 ELSE bis END, beginn = coalesce(beginn, ?3) WHERE id = ?4 AND NOT abgegeben", params![mit_zeit, bis, jetzt(), id])?;
    Ok(Json(bearbeitung(&m, &n, id)?))
}

/// Die Aufgaben als PDF mit Platz zum Schreiben, nie mit Lösungen.
pub async fn pdf(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<impl IntoResponse> {
    let b = bearbeitung(&m, &n, id)?;
    let name = dateiname(&b.thema);
    let datei = tokio::task::spawn_blocking(move || crate::pdf::probearbeit(&b, ki::rechnet(&b.fach))).await.map_err(|_| Fehler::intern("PDF"))?.map_err(|e| { eprintln!("PDF: {e}"); Fehler::intern("PDF") })?;
    Ok(([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"Probearbeit_{name}.pdf\""))], datei))
}

/// Offene Fenster mit der vorigen Fassung der App schicken nur die Antworten.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Stand { Neu(Zwischenstand), Alt(Vec<String>) }

pub async fn antworten(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(s): Json<Stand>) -> Leer {
    let b = offen(&m, &n, id)?;
    let (a, markiert) = match s { Stand::Neu(z) => (z.antworten, z.markiert), Stand::Alt(a) => (a, b.markiert) };
    if a.len() != b.aufgaben.len() || a.iter().map(String::len).sum::<usize>() > 200_000 || markiert.iter().any(|x| *x >= a.len()) { return Err(Fehler::eingabe("Die Antworten passen nicht zur Arbeit.")); }
    m.db.tu("UPDATE bearbeitungen SET antworten = ?, markiert = ? WHERE id = ? AND NOT abgegeben", params![als_json(&a), als_json(&markiert), id])?;
    OK
}

// ── Abgeben und bewerten ──────────────────────────────────────────────────

/// Wertet aus, was die App selbst kann. Der Rest bleibt leer.
pub fn selbst_ausgewertet(aufgaben: &[Aufgabe], antworten: &[String], streng: bool) -> Vec<Rueckmeldung> {
    aufgaben.iter().enumerate().map(|(i, a)| {
        let antwort = antworten.get(i).map_or("", String::as_str);
        let Some(g) = a.pruefe(antwort, streng) else { return Rueckmeldung::default() };
        let punkte = Some(a.punkte_fuer(g.anteil));
        let fehlt = if leer(antwort) { "Hier fehlt noch eine Antwort. Lies die Lösung und versuche es dann noch einmal selbst.".to_string() } else if a.art() == AufgabenArt::Mehrfach && g.anteil < 1.0 { "Falsche Kreuze ziehen Punkte ab. Kreuze nur an, was sicher stimmt.".into() } else { String::new() };
        Rueckmeldung { punkte, teile: g.teile, fehlt, ..Default::default() }
    }).collect()
}

pub async fn abgeben(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> {
    let b = bearbeitung(&m, &n, id)?;
    if m.db.tu("UPDATE bearbeitungen SET abgegeben = 1, am = ?1, dauer = CASE WHEN beginn IS NULL THEN NULL ELSE max(1, (?1 - beginn + 30) / 60) END WHERE id = ?2 AND NOT abgegeben", [jetzt(), id])? > 0 {
        // Geschlossene Aufgaben sind sofort bewertet, auch wenn die KI aus ist.
        let b = Bearbeitung { aufgaben: bearbeitung(&m, &n, id)?.aufgaben, ..b };
        let feedback = selbst_ausgewertet(&b.aufgaben, &b.antworten, runde::streng(&m, b.zettel)?);
        m.db.tu("UPDATE bearbeitungen SET feedback = ?, punkte = ? WHERE id = ?", params![als_json(&feedback), als_json(&feedback.iter().map(|f| f.punkte).collect::<Vec<_>>()), id])?;
        if feedback.contains(&Rueckmeldung::default()) && m.ki.eingerichtet() && darf_bewerten(&m, &n) { ki::beauftrage(&m, "korrektur", None, id)?; m.chat.notify_one(); }
        verbuche(&m, id)?;
        lernen::benutzt(&m, n.0.id, &zettel_von(&m, id)?)?;
    }
    Ok(Json(bearbeitung(&m, &n, id)?))
}

fn zettel_von(m: &Mitte, bearbeitung: i64) -> R<Vec<i64>> {
    Ok(m.db.eins("SELECT CASE p.mit WHEN '[]' THEN json_array(p.zettel) ELSE p.mit END FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE b.id = ?", [bearbeitung], |r| r.get::<_, String>(0))?.map(|z| aus_json(&z)).unwrap_or_default())
}

/// Hält bewertete Aufgaben im Lernstand fest. Steht alles fest, wirkt sich das Ergebnis auf den Lernpfad aus.
pub fn verbuche(m: &Mitte, id: i64) -> R<()> {
    let Some((nutzer, zettel, aufgaben, punkte)) = m.db.eins("SELECT b.nutzer, p.zettel, p.aufgaben, b.punkte FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE b.id = ? AND b.abgegeben", [id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, aus_json::<Vec<Aufgabe>>(&r.get::<_, String>(2)?), aus_json::<Vec<Option<f64>>>(&r.get::<_, String>(3)?))))? else { return Ok(()) };
    let mut neu = vec![];
    for (i, (a, p)) in aufgaben.iter().zip(&punkte).enumerate() {
        let (Some(p), (kapitel, _)) = (p, kapitel_zu(m, a, zettel)?) else { continue };
        if kapitel != 0 { neu.push(stand::Neu { kapitel, frage: format!("p{i}"), art: a.art(), stufe: a.stufe.clamp(1, 3), anteil: p / f64::from(a.punkte.max(1)) }); }
    }
    stand::merke(m, nutzer, "probe", id, &neu)?;
    if erreicht(&punkte, &aufgaben).is_none() { return Ok(()); }
    let schwach: Vec<i64> = themen(m, zettel, &aufgaben, &punkte)?.iter().filter(|t| t.kapitel != 0 && t.punkte < 0.5 * f64::from(t.moeglich)).map(|t| t.kapitel).collect();
    stand::passe_pfad_an(m, nutzer, &schwach)
}

fn darf_bewerten(m: &Mitte, n: &Nutzer) -> bool { n.0.admin || m.zaehler.nimm(n.0.id, "korrektur", &[(86400, BEWERTUNGEN)]).is_ok() }

/// Lässt eine abgegebene Arbeit von der KI bewerten, etwa ältere oder nach einem Fehler.
pub async fn korrektur(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> {
    let b = bearbeitung(&m, &n, id)?;
    if !b.abgegeben { return Err(Fehler::eingabe("Gib die Arbeit zuerst ab.")); }
    if matches!(b.korrektur, Korrektur::Keine | Korrektur::Fehler) {
        if !darf_bewerten(&m, &n) { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, format!("Die KI hat heute schon {BEWERTUNGEN} Arbeiten von dir bewertet. Morgen geht es weiter."))); }
        ki::beauftrage(&m, "korrektur", None, id)?;
        m.chat.notify_one();
    }
    Ok(Json(bearbeitung(&m, &n, id)?))
}

pub async fn punkte(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(p): Json<Vec<Option<f64>>>) -> R<Json<Bearbeitung>> {
    let b = bearbeitung(&m, &n, id)?;
    if !b.abgegeben { return Err(Fehler::eingabe("Gib die Arbeit zuerst ab.")); }
    if p.len() != b.aufgaben.len() || p.iter().zip(&b.aufgaben).any(|(p, a)| p.is_some_and(|p| !(0.0..=f64::from(a.punkte)).contains(&p))) { return Err(Fehler::eingabe("Trage höchstens die erreichbaren Punkte ein.")); }
    m.db.tu("UPDATE bearbeitungen SET punkte = ? WHERE id = ?", params![als_json(&p), id])?;
    verbuche(&m, id)?;
    Ok(Json(bearbeitung(&m, &n, id)?))
}
