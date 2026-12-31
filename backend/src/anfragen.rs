//! Lernzettel-Anfragen: Mitschüler wünschen sich Lernzettel und schreiben dazu mit dem Admin.
//!
//! Jede Person sieht nur ihre eigenen Anfragen, der Admin alle. Der Verlauf enthält Nachrichten und Änderungen; daraus entstehen auch die Benachrichtigungen.
//! Ungelesen ist, was nach `gelesen_nutzer` oder `gelesen_admin` von der anderen Seite kam.
use crate::auth::{Admin, Nutzer};
use crate::db::jetzt;
use crate::{Fehler, Mitte, R, api};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use gemeinsam::anfragen::*;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeSet;

type Leer = R<StatusCode>;
const OK: Leer = Ok(StatusCode::NO_CONTENT);
const TAG: i64 = 86400;
/// Grenzen je Person: neue Anfragen und Seiten Material in 24 Stunden, gleichzeitig offene Anfragen.
const NEU_JE_TAG: usize = 5;
const OFFEN: i64 = 10;
const MATERIAL_JE_TAG: usize = 60;
/// So lange nach der letzten Änderung wird keine erledigte Anfrage gelöscht, falls sich der Admin vertippt hat oder jemand sie gerade liest.
const RUHE: i64 = 3600;
const NACHRICHTEN: [(i64, usize); 2] = [(60, 6), (TAG, 60)];

/// Was die andere Seite wissen soll. `n` ist der Verlauf.
const FUER_ADMIN: &str = "(NOT n.von_admin AND n.art IN ('eingang', 'text'))";
const FUER_NUTZER: &str = "(n.von_admin OR n.art != 'text')";

fn datei(m: &Mitte, id: i64) -> std::path::PathBuf { m.fotos().join(format!("a{id}.jpg")) }

fn zuviel(s: String) -> Fehler { Fehler(StatusCode::TOO_MANY_REQUESTS, s) }

/// Wem die Anfrage gehört. Fremde gibt es für Mitschüler nicht.
fn meine(m: &Mitte, n: &Nutzer, id: i64) -> R<i64> {
    m.db.eins("SELECT nutzer FROM anfragen WHERE id = ?1 AND (nutzer = ?2 OR ?3)", params![id, n.0.id, n.0.admin], |r| r.get(0))?.ok_or_else(Fehler::fehlt)
}

/// Ohne überflüssige Leerzeichen, in einer Zeile.
fn zeile(s: &str, laenge: usize) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(laenge).collect::<String>().trim().into() }

fn text(s: &str) -> R<String> {
    let s = s.trim();
    if s.chars().count() > TEXT_LAENGE { Err(Fehler::eingabe(&format!("Der Text ist zu lang. Es gehen höchstens {TEXT_LAENGE} Zeichen."))) } else { Ok(s.into()) }
}

fn eintrag(c: &Connection, anfrage: i64, von_admin: bool, art: EreignisArt, stand: Option<AnfrageStand>, text: &str) -> rusqlite::Result<i64> {
    c.execute("INSERT INTO anfrage_verlauf (anfrage, von_admin, art, stand, text, am) VALUES (?, ?, ?, ?, ?, ?)", params![anfrage, von_admin, art.kuerzel(), stand.map(AnfrageStand::kuerzel), text, jetzt()])?;
    Ok(c.last_insert_rowid())
}

/// Hängt eigenes, noch freies Material an einen Eintrag.
fn haenge_an(c: &Connection, nutzer: i64, anfrage: i64, zu: i64, material: &[i64]) -> R<()> {
    if material.len() > MATERIAL_ZAHL { return Err(Fehler::eingabe(&format!("Höchstens {MATERIAL_ZAHL} Seiten auf einmal."))); }
    for x in material.iter().collect::<BTreeSet<_>>() {
        if c.execute("UPDATE anfrage_material SET anfrage = ?, eintrag = ? WHERE id = ? AND nutzer = ? AND anfrage IS NULL", [anfrage, zu, *x, nutzer])? == 0 { return Err(Fehler::eingabe("Ein Bild ist nicht mehr da. Füge es noch einmal hinzu.")); }
    }
    Ok(())
}

/// Ändert den Stand und hält das im Verlauf fest. Derselbe Stand noch einmal ändert nichts.
fn setze_stand(c: &Connection, id: i64, s: AnfrageStand, art: EreignisArt) -> rusqlite::Result<bool> {
    let alt: String = c.query_row("SELECT stand FROM anfragen WHERE id = ?", [id], |r| r.get(0))?;
    if alt == s.kuerzel() && art == EreignisArt::Stand { return Ok(false); }
    c.execute("UPDATE anfragen SET stand = ?1, geschlossen = CASE WHEN ?2 THEN coalesce(geschlossen, ?3) END WHERE id = ?4", params![s.kuerzel(), s.abgeschlossen(), jetzt(), id])?;
    eintrag(c, id, true, art, Some(s), "")?;
    Ok(true)
}

fn ungelesen(c: &Connection, id: i64, admin: bool) -> rusqlite::Result<i64> {
    let (fuer, bis) = if admin { (FUER_ADMIN, "gelesen_admin") } else { (FUER_NUTZER, "gelesen_nutzer") };
    c.query_row(&format!("SELECT count(*) FROM anfrage_verlauf n JOIN anfragen a ON a.id = n.anfrage WHERE a.id = ? AND n.id > a.{bis} AND {fuer}"), [id], |r| r.get(0))
}

/// E-Mail nur beim ersten Ungelesenen, ohne Inhalt, und nur wenn ein Postausgang eingerichtet ist.
fn schreibe_mail(m: &Mitte, id: i64, an_admin: bool) -> R<()> {
    let Some(p) = &m.post else { return Ok(()) };
    if ungelesen(&m.db.sperre(), id, an_admin)? != 1 { return Ok(()); }
    if an_admin { p.an_admin("Lernzettel-Anfrage", "Im Lern-O-Mat gibt es eine neue Anfrage oder Nachricht. Du findest sie in der App bei der Glocke."); return Ok(()); }
    let email: Option<String> = m.db.eins("SELECT n.email FROM anfragen a JOIN nutzer n ON n.id = a.nutzer WHERE a.id = ? AND n.status = 'aktiv'", [id], |r| r.get(0))?.flatten();
    if let Some(e) = email { p.sende(&e, "Neues zu deiner Lernzettel-Anfrage", "Zu deiner Anfrage im Lern-O-Mat gibt es etwas Neues. Du findest es in der App bei der Glocke."); }
    Ok(())
}

// ── Lesen ─────────────────────────────────────────────────────────────────

/// Alle für den Admin, sonst nur die eigenen. `nur`: eine bestimmte.
fn kurze(m: &Mitte, n: &Nutzer, nur: Option<i64>) -> R<Vec<AnfrageKurz>> {
    let (fuer, bis, andere) = if n.0.admin { (FUER_ADMIN, "gelesen_admin", "NOT n.von_admin") } else { (FUER_NUTZER, "gelesen_nutzer", "n.von_admin") };
    Ok(m.db.alle(&format!("SELECT a.id, a.titel, a.fach, a.klasse, a.stand, a.am, p.id, p.name,
            (SELECT count(*) FROM anfrage_verlauf n WHERE n.anfrage = a.id AND n.id > a.{bis} AND {fuer}),
            coalesce((SELECT substr(n.text, 1, 160) FROM anfrage_verlauf n WHERE n.anfrage = a.id AND n.art = 'text' AND n.text != '' AND {andere} ORDER BY n.id DESC LIMIT 1), '')
        FROM anfragen a JOIN nutzer p ON p.id = a.nutzer WHERE (a.nutzer = ?1 OR ?2) AND (?3 IS NULL OR a.id = ?3)
        ORDER BY (SELECT max(n.id) FROM anfrage_verlauf n WHERE n.anfrage = a.id) DESC"), params![n.0.id, n.0.admin, nur], |r| {
        Ok(AnfrageKurz { id: r.get(0)?, titel: r.get(1)?, fach: r.get(2)?, klasse: r.get(3)?, stand: AnfrageStand::aus(&r.get::<_, String>(4)?).unwrap_or(AnfrageStand::Neu), am: r.get(5)?,
            nutzer: if n.0.admin { Some((r.get(6)?, r.get(7)?)) } else { None }, ungelesen: r.get(8)?, letzte: r.get(9)? })
    })?)
}

pub async fn liste(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<AnfrageKurz>>> { Ok(Json(kurze(&m, &n, None)?)) }

fn ganz(m: &Mitte, n: &Nutzer, id: i64) -> R<Anfrage> {
    let person = meine(m, n, id)?;
    let kurz = kurze(m, n, Some(id))?.pop().ok_or_else(Fehler::fehlt)?;
    let (beschreibung, vorhaben, mut zettel, mut entwurf) = m.db.eins("SELECT a.beschreibung, a.vorhaben, z.id, z.titel, e.id, e.titel FROM anfragen a LEFT JOIN lernzettel z ON z.id = a.zettel LEFT JOIN lernzettel e ON e.vorhaben = a.vorhaben WHERE a.id = ?", [id], |r| {
        let paar = |i: usize| Ok::<_, rusqlite::Error>(r.get::<_, Option<i64>>(i)?.zip(r.get::<_, Option<String>>(i + 1)?));
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?, paar(2)?, paar(4)?))
    })?.ok_or_else(Fehler::fehlt)?;
    let sichtbar = match zettel.as_ref().or(entwurf.as_ref()) { Some((z, _)) => crate::freigabe::zugang(&m.db.sperre(), *z)?.contains(&person), None => false };
    if !n.0.admin {
        // Was noch nicht freigegeben ist, bleibt auch mit seinem Titel beim Admin.
        entwurf = None;
        if !sichtbar { zettel = None; }
    }
    let seiten = m.db.alle("SELECT id, eintrag, weg, nutzer FROM anfrage_material WHERE anfrage = ? ORDER BY id", [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?, r.get::<_, i64>(3)?)))?;
    let verlauf = m.db.alle("SELECT id, von_admin, art, stand, text, am FROM anfrage_verlauf WHERE anfrage = ? ORDER BY id", [id], |r| {
        let nr: i64 = r.get(0)?;
        Ok(Ereignis { id: nr, von_admin: r.get(1)?, art: EreignisArt::aus(&r.get::<_, String>(2)?), stand: r.get::<_, Option<String>>(3)?.and_then(|s| AnfrageStand::aus(&s)), text: r.get(4)?, am: r.get(5)?,
            material: seiten.iter().filter(|s| s.1 == nr && !s.2).map(|s| s.0).collect() })
    })?;
    Ok(Anfrage { kurz, beschreibung, verlauf, material: seiten.iter().filter(|s| !s.2 && s.3 == person).map(|s| s.0).collect(), material_weg: seiten.iter().any(|s| s.2),
        zettel, sichtbar, vorhaben: vorhaben.filter(|_| n.0.admin), entwurf })
}

pub async fn eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Anfrage>> { Ok(Json(ganz(&m, &n, id)?)) }

/// Gelesen bis zu diesem Eintrag. Was danach kam, bleibt ungelesen.
pub async fn gelesen(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(bis): Json<i64>) -> Leer {
    meine(&m, &n, id)?;
    let spalte = if n.0.admin { "gelesen_admin" } else { "gelesen_nutzer" };
    m.db.tu(&format!("UPDATE anfragen SET {spalte} = max({spalte}, min(?2, coalesce((SELECT max(id) FROM anfrage_verlauf WHERE anfrage = ?1), 0))) WHERE id = ?1"), [id, bis])?;
    OK
}

/// Die letzten Benachrichtigungen und wie viele davon neu sind.
pub async fn neues(State(m): State<Mitte>, n: Nutzer) -> R<Json<Neues>> {
    let (fuer, bis) = if n.0.admin { (FUER_ADMIN, "gelesen_admin") } else { (FUER_NUTZER, "gelesen_nutzer") };
    let von = format!("FROM anfrage_verlauf n JOIN anfragen a ON a.id = n.anfrage JOIN nutzer p ON p.id = a.nutzer WHERE (a.nutzer = ?1 OR ?2) AND {fuer}");
    let hinweise = m.db.alle(&format!("SELECT n.id, a.id, n.art, n.stand, a.titel, p.name, n.am, n.id > a.{bis} {von} ORDER BY n.id DESC LIMIT 30"), params![n.0.id, n.0.admin], |r| {
        let (art, stand, titel, name): (String, Option<String>, String, String) = (r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?);
        Ok(Hinweis { id: r.get(0)?, anfrage: r.get(1)?, text: hinweis_text(EreignisArt::aus(&art), stand.and_then(|s| AnfrageStand::aus(&s)), &titel, n.0.admin.then_some(&name)), am: r.get(6)?, neu: r.get(7)? })
    })?;
    let ungelesen = m.db.zahl(&format!("SELECT count(*) {von} AND n.id > a.{bis}"), params![n.0.id, n.0.admin])? as u32;
    let meldungen = if n.0.admin { crate::meldung::offene(&m)? } else { 0 };
    Ok(Json(Neues { ungelesen, hinweise, meldungen }))
}

// ── Schreiben ─────────────────────────────────────────────────────────────

pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(a): Json<NeueAnfrage>) -> R<Json<i64>> {
    if n.0.admin { return Err(Fehler::eingabe("Du kannst Lernzettel selbst erstellen.")); }
    let (titel, fach, klasse) = (zeile(&a.titel, TITEL_LAENGE), zeile(&a.fach, 40), zeile(&a.klasse, KLASSE_LAENGE));
    let (beschreibung, nachricht) = (text(&a.beschreibung)?, text(&a.nachricht)?);
    if titel.chars().count() < 3 { return Err(Fehler::eingabe("Schreib das Thema auf.")); }
    if fach.is_empty() { return Err(Fehler::eingabe("Wähle ein Fach.")); }
    if beschreibung.is_empty() { return Err(Fehler::eingabe("Beschreib kurz, was in den Lernzettel soll.")); }
    if m.db.zahl("SELECT count(*) FROM anfragen WHERE nutzer = ? AND stand NOT IN ('fertig', 'abgelehnt')", [n.0.id])? >= OFFEN { return Err(zuviel(format!("Du hast schon {OFFEN} offene Anfragen. Warte, bis eine davon fertig ist."))); }
    // Zuerst prüfen, was schiefgehen kann, dann erst zählen.
    if a.material.len() > MATERIAL_ZAHL { return Err(Fehler::eingabe(&format!("Höchstens {MATERIAL_ZAHL} Seiten auf einmal."))); }
    if m.db.zahl("SELECT count(*) FROM anfragen WHERE nutzer = ? AND am > ?", [n.0.id, jetzt() - TAG])? >= NEU_JE_TAG as i64 { return Err(zuviel(format!("Du hast heute schon {NEU_JE_TAG} Anfragen geschickt. Morgen geht es weiter."))); }
    let id = {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        t.execute("INSERT INTO anfragen (nutzer, titel, fach, klasse, beschreibung, stand, am) VALUES (?, ?, ?, ?, ?, 'neu', ?)", params![n.0.id, titel, fach, klasse, beschreibung, jetzt()])?;
        let id = t.last_insert_rowid();
        let eingang = eintrag(&t, id, false, EreignisArt::Eingang, Some(AnfrageStand::Neu), "")?;
        haenge_an(&t, n.0.id, id, eingang, &a.material)?;
        t.commit()?;
        id
    };
    schreibe_mail(&m, id, true)?;
    if !nachricht.is_empty() { eintrag(&m.db.sperre(), id, false, EreignisArt::Text, None, &nachricht)?; }
    Ok(Json(id))
}

pub async fn nachricht(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(x): Json<AnfrageNachricht>) -> Leer {
    meine(&m, &n, id)?;
    let inhalt = text(&x.text)?;
    if inhalt.is_empty() && x.material.is_empty() { return Err(Fehler::eingabe("Schreib eine Nachricht.")); }
    if !n.0.admin && let Err(dauer) = m.zaehler.nimm(n.0.id, "anfrage-nachricht", &NACHRICHTEN) {
        return Err(zuviel(if dauer < 3600 { "Das ging sehr schnell. Warte eine Minute.".into() } else { "Heute sind keine weiteren Nachrichten möglich. Morgen geht es weiter.".into() }));
    }
    {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        let e = eintrag(&t, id, n.0.admin, EreignisArt::Text, None, &inhalt)?;
        haenge_an(&t, n.0.id, id, e, &x.material)?;
        t.commit()?;
    }
    schreibe_mail(&m, id, !n.0.admin)?;
    OK
}

/// Eine Seite Material, erst einmal ohne Anfrage. Wird sie nicht abgeschickt, verschwindet sie nach einem Tag.
pub async fn material(State(m): State<Mitte>, n: Nutzer, bild: Bytes) -> R<Json<i64>> {
    api::ist_jpeg(&bild)?;
    if !n.0.admin && m.zaehler.nimm(n.0.id, "anfrage-material", &[(TAG, MATERIAL_JE_TAG)]).is_err() { return Err(zuviel(format!("Du hast heute schon {MATERIAL_JE_TAG} Seiten hochgeladen. Morgen geht es weiter."))); }
    let id = m.db.neu("INSERT INTO anfrage_material (nutzer, am) VALUES (?, ?)", [n.0.id, jetzt()])?;
    if tokio::fs::write(datei(&m, id), &bild).await.is_err() {
        m.db.tu("DELETE FROM anfrage_material WHERE id = ?", [id])?;
        return Err(Fehler::intern("Bild speichern"));
    }
    Ok(Json(id))
}

/// Der Admin sieht, was abgeschickt ist. Alle anderen nur eigenes Material und was zu ihrer Anfrage gehört.
pub async fn material_zeigen(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<impl IntoResponse> {
    m.db.eins("SELECT 1 FROM anfrage_material x LEFT JOIN anfragen a ON a.id = x.anfrage WHERE x.id = ?1 AND NOT x.weg AND (x.nutzer = ?2 OR a.nutzer = ?2 OR ?3 AND x.anfrage IS NOT NULL)", params![id, n.0.id, n.0.admin], |_| Ok(()))?.ok_or_else(Fehler::fehlt)?;
    let b = tokio::fs::read(datei(&m, id)).await.map_err(|_| Fehler::fehlt())?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg")], b))
}

// ── Nur für den Admin ─────────────────────────────────────────────────────

pub async fn stand(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(s): Json<AnfrageStand>) -> Leer {
    if s == AnfrageStand::Neu { return Err(Fehler::eingabe("Das geht nur beim Einreichen.")); }
    let geaendert = {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        if t.query_row("SELECT count(*) FROM anfragen WHERE id = ?", [id], |r| r.get::<_, i64>(0))? == 0 { return Err(Fehler::fehlt()); }
        let g = setze_stand(&t, id, s, EreignisArt::Stand)?;
        t.commit()?;
        g
    };
    if geaendert { schreibe_mail(&m, id, false)?; }
    OK
}

/// Verknüpft den fertigen Lernzettel. Wer ihn sieht, regelt weiter allein die Freigabe.
pub async fn verknuepfe(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(zettel): Json<i64>) -> Leer {
    {
        let mut c = m.db.sperre();
        let t = c.transaction()?;
        let da: Option<Option<i64>> = t.query_row("SELECT zettel FROM anfragen WHERE id = ?1 AND EXISTS (SELECT 1 FROM lernzettel WHERE id = ?2)", [id, zettel], |r| r.get(0)).optional()?;
        let bisher = da.ok_or_else(Fehler::fehlt)?;
        if bisher == Some(zettel) && t.query_row("SELECT stand = 'fertig' FROM anfragen WHERE id = ?", [id], |r| r.get(0))? { return OK; }
        t.execute("UPDATE anfragen SET zettel = ? WHERE id = ?", [zettel, id])?;
        setze_stand(&t, id, AnfrageStand::Fertig, EreignisArt::Zettel)?;
        t.commit()?;
    }
    schreibe_mail(&m, id, false)?;
    OK
}

/// Beginnt das übliche Erstellen mit den Angaben, die der Admin geprüft hat, auf Wunsch mit dem Material der Anfrage.
/// Die Seiten gehen denselben Weg wie Heftfotos, also nur zum eigenen KI-Rechner.
pub async fn erstellen(State(m): State<Mitte>, _: Admin, Path(id): Path<i64>, Json(x): Json<AusAnfrage>) -> R<Json<i64>> {
    let (person, stand) = m.db.eins("SELECT nutzer, stand FROM anfragen WHERE id = ?", [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.ok_or_else(Fehler::fehlt)?;
    if stand == AnfrageStand::Abgelehnt.kuerzel() { return Err(Fehler::eingabe("Diese Anfrage ist abgelehnt. Nimm sie erst an.")); }
    let seiten: Vec<i64> = if x.material { m.db.alle("SELECT id FROM anfrage_material WHERE anfrage = ? AND nutzer = ? AND NOT weg ORDER BY id", [id, person], |r| r.get(0))? } else { vec![] };
    let mut bilder = vec![];
    for s in seiten { bilder.push(tokio::fs::read(datei(&m, s)).await.map_err(|_| Fehler::intern("Material lesen"))?); }
    // Mit Material wartet das Erstellen auf der Seite mit den Fotos, damit sich noch welche ergänzen lassen.
    let v = api::vorhaben_anlegen(&m, gemeinsam::NeuesVorhaben { fotos: x.angaben.fotos || !bilder.is_empty(), ..x.angaben }).await?;
    for b in &bilder { let s = api::foto_dazu(&m, v, b).await?; m.db.tu("UPDATE seiten SET fremd = 1 WHERE id = ?", [s])?; }
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    t.execute("UPDATE anfragen SET vorhaben = ? WHERE id = ?", [v, id])?;
    let geaendert = setze_stand(&t, id, AnfrageStand::Arbeit, EreignisArt::Stand)?;
    t.commit()?;
    drop(c);
    if geaendert { schreibe_mail(&m, id, false)?; }
    m.neues.notify_one();
    Ok(Json(v))
}

/// Die Anfrage, aus der ein Vorhaben entstanden ist.
pub fn zu_vorhaben(m: &Mitte, vorhaben: i64) -> R<Option<(i64, String)>> { Ok(m.db.eins("SELECT id, titel FROM anfragen WHERE vorhaben = ? ORDER BY id DESC LIMIT 1", [vorhaben], |r| Ok((r.get(0)?, r.get(1)?)))?) }

/// Die Person sieht den Lernzettel neu, den sie sich gewünscht hat: Das erfährt sie.
pub fn jetzt_frei(c: &Connection, nutzer: i64, zettel: i64) -> rusqlite::Result<()> {
    let l: Vec<i64> = c.prepare("SELECT id FROM anfragen WHERE nutzer = ? AND zettel = ?")?.query_map([nutzer, zettel], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for a in l { eintrag(c, a, true, EreignisArt::Frei, None, "")?; }
    Ok(())
}

// ── Aufräumen ─────────────────────────────────────────────────────────────

/// Alle Bilder einer Person, um sie mit dem Konto zu löschen, auch was der Admin zu ihren Anfragen geschickt hat.
pub fn bilder_von(m: &Mitte, nutzer: i64) -> R<Vec<std::path::PathBuf>> {
    Ok(m.db.alle("SELECT x.id FROM anfrage_material x LEFT JOIN anfragen a ON a.id = x.anfrage WHERE x.nutzer = ?1 OR a.nutzer = ?1", [nutzer], |r| r.get(0))?.into_iter().map(|x| datei(m, x)).collect())
}

pub fn gebraucht(m: &Mitte, id: i64) -> bool { m.db.zahl("SELECT count(*) FROM anfrage_material WHERE id = ? AND NOT weg", [id]).unwrap_or(1) > 0 }

/// Nie abgeschicktes Material nach einem Tag, das von abgeschlossenen Anfragen nach `ERLEDIGT_TAGE`. Dann die erledigten Anfragen selbst.
pub fn aufraeumen(m: &Mitte) -> R<()> {
    let frei = m.db.alle("SELECT id FROM anfrage_material WHERE anfrage IS NULL AND am < ?", [jetzt() - TAG], |r| r.get::<_, i64>(0))?;
    let alt = m.db.alle("SELECT x.id FROM anfrage_material x JOIN anfragen a ON a.id = x.anfrage WHERE NOT x.weg AND a.geschlossen < ?", [jetzt() - ERLEDIGT_TAGE * TAG], |r| r.get::<_, i64>(0))?;
    for x in &frei { m.db.tu("DELETE FROM anfrage_material WHERE id = ? AND anfrage IS NULL", [*x])?; }
    for x in &alt { m.db.tu("UPDATE anfrage_material SET weg = 1 WHERE id = ?", [*x])?; }
    // Zwischendurch doch noch abgeschickt: Dann bleibt die Datei.
    for x in frei.iter().chain(&alt).filter(|x| !gebraucht(m, **x)) { let _ = std::fs::remove_file(datei(m, *x)); }
    for x in loesche_erledigte(m)? { let _ = std::fs::remove_file(datei(m, x)); }
    Ok(())
}

/// Löscht fertige und abgelehnte Anfragen samt Verlauf, sobald beide Seiten alles gelesen haben und die Person einen verknüpften Lernzettel auch sehen darf,
/// spätestens `ERLEDIGT_TAGE` nach dem letzten Eintrag. Der Lernzettel bleibt. Liefert das Material, dessen Dateien noch weg müssen.
fn loesche_erledigte(m: &Mitte) -> R<Vec<i64>> {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    let l: Vec<(i64, i64, Option<i64>, i64)> = t.prepare("SELECT a.id, a.nutzer, a.zettel, max(a.geschlossen, coalesce((SELECT max(n.am) FROM anfrage_verlauf n WHERE n.anfrage = a.id), 0)) FROM anfragen a WHERE a.geschlossen IS NOT NULL AND a.stand IN ('fertig', 'abgelehnt')")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut dateien = vec![];
    for (id, person, zettel, zuletzt) in l {
        let ruht = jetzt() - zuletzt;
        let bekannt = || Ok::<_, rusqlite::Error>(ungelesen(&t, id, false)? == 0 && ungelesen(&t, id, true)? == 0 && match zettel { Some(z) => crate::freigabe::zugang(&t, z)?.contains(&person), None => true });
        if ruht <= RUHE || ruht <= ERLEDIGT_TAGE * TAG && !bekannt()? { continue; }
        dateien.extend(t.prepare("SELECT id FROM anfrage_material WHERE anfrage = ?")?.query_map([id], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
        t.execute("DELETE FROM anfragen WHERE id = ?", [id])?;
    }
    t.commit()?;
    Ok(dateien)
}
