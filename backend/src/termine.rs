//! Termine und der Tag im Überblick. Arbeiten mit Datum kommen aus den Lernpfaden, eigene lassen sich dazu eintragen. Note und was drankam, sieht nur die Person selbst.
use crate::auth::Nutzer;
use crate::db::{heute, jetzt};
use crate::{Fehler, Mitte, R, api, fehlerheft, pfad, stand, training};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::NaiveDate;
use gemeinsam::lernpfad::StationsArt;
use gemeinsam::*;
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet};

const HOECHSTENS: i64 = 200;
/// So steht ein Termin da, dessen Lernpfad kein Fach mehr hat.
const OHNE_FACH: &str = "Schule";

/// Hält den Termin eines Lernpfads aktuell. Eine Arbeit, die schon war, bleibt stehen, auch wenn der Pfad ein neues Datum bekommt.
pub fn gleiche_ab(m: &Mitte, pfad: i64) -> R<()> {
    let Some((nutzer, titel, datum, termin, fach)) = m.db.eins("SELECT nutzer, titel, datum, termin, coalesce((SELECT k.fach FROM json_each(pfade.zettel) j JOIN zettel k ON k.id = j.value ORDER BY j.key LIMIT 1), '') FROM pfade WHERE id = ?", [pfad],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, String>(4)?)))? else { return Ok(()) };
    let tag = heute().to_string();
    if let Some((id, alt)) = m.db.eins("SELECT id, datum FROM termine WHERE pfad = ?", [pfad], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        if termin && (alt >= tag || alt == datum) { m.db.tu("UPDATE termine SET fach = CASE WHEN ?1 = '' THEN fach ELSE ?1 END, titel = ?2, datum = ?3 WHERE id = ?4", params![fach, titel, datum, id])?; return Ok(()); }
        if alt >= tag { m.db.tu("DELETE FROM termine WHERE id = ?", [id])?; } else { m.db.tu("UPDATE termine SET pfad = NULL WHERE id = ?", [id])?; }
    }
    if termin && datum >= tag { m.db.tu("INSERT INTO termine (nutzer, fach, titel, datum, pfad, am) VALUES (?, ?, ?, ?, ?, ?)", params![nutzer, fach, titel, datum, pfad, jetzt()])?; }
    Ok(())
}

/// Der Pfad verschwindet gleich: Was noch kommt, geht mit. Was schon war oder eine Note hat, bleibt.
pub fn ohne_pfad(m: &Mitte, pfad: i64) -> R<()> { m.db.tu("DELETE FROM termine WHERE pfad = ? AND datum >= ? AND note = '' AND dran = ''", params![pfad, heute().to_string()])?; Ok(()) }

fn alle(m: &Mitte, nutzer: i64) -> R<Vec<Termin>> {
    Ok(m.db.alle("SELECT id, fach, titel, datum, pfad, note, dran, probe FROM termine WHERE nutzer = ? ORDER BY datum, id", [nutzer], |r| {
        Ok(Termin { id: r.get(0)?, fach: Some(r.get::<_, String>(1)?).filter(|f| !f.is_empty()).unwrap_or_else(|| OHNE_FACH.into()), titel: r.get(2)?, datum: r.get::<_, String>(3)?.parse().unwrap_or_default(), pfad: r.get(4)?, fortschritt: None, note: r.get(5)?, dran: r.get(6)?, probe: r.get(7)? })
    })?)
}

/// Was in einem Lernpfad heute dran ist, in der Reihenfolge des Wegs.
fn schritt(p: &Pfad) -> Option<HeuteSchritt> {
    let k = &p.kurz;
    if k.tage < 0 || k.heute_offen == 0 { return None; }
    let (tag, gelernt, knapp) = (heute(), k.einheiten > 0 && k.einheiten == k.einheiten_fertig, k.termin && k.tage <= 1);
    let (mut was, mut minuten) = (vec![], 0);
    for e in &p.einheiten {
        let offen = |art: &dyn Fn(StationsArt) -> bool| e.stationen.iter().filter(|s| s.stand != StationsStand::Geschafft && art(s.art)).map(|s| s.minuten).sum::<u32>();
        if e.stationen.iter().any(|s| s.art == StationsArt::Heute && s.stand != StationsStand::Geschafft) { was.push("Wiederholen".to_string()); minuten += offen(&|a| a == StationsArt::Heute); }
        if e.nr != 0 { if !e.fertig && e.tag == Some(tag) { was.push(e.titel.clone()); minuten += offen(&|a| a != StationsArt::Heute); } continue; }
        if gelernt && e.stationen.iter().any(|s| s.art == StationsArt::Pruefen && s.stand != StationsStand::Geschafft) { was.push("Alles noch einmal prüfen".into()); minuten += offen(&|a| a == StationsArt::Pruefen); }
        if (gelernt || knapp) && p.probe.bereit && !p.probe.geschrieben { was.push("Probearbeit".into()); minuten += offen(&|a| a == StationsArt::Aufgaben); }
    }
    (!was.is_empty()).then(|| HeuteSchritt { pfad: k.id, titel: k.titel.clone(), fach: p.zettel.first().map(|z| z.fach.clone()).unwrap_or_default(), was, minuten, tage: k.termin.then_some(k.tage) })
}

fn pfade(m: &Mitte, n: &Nutzer) -> R<Vec<Pfad>> {
    m.db.alle("SELECT id FROM pfade WHERE nutzer = ? ORDER BY id", [n.0.id], |r| r.get::<_, i64>(0))?.into_iter().map(|id| pfad::pfad_ganz(m, n, pfad::pfad_roh(m, n, id)?)).collect()
}

/// Alle Termine mit dem Stand ihres Lernpfads. Wer eine Arbeit einträgt und danach einen Lernpfad dafür plant, sieht sie nur einmal.
fn mit_stand(m: &Mitte, n: &Nutzer, pfade: &[Pfad]) -> R<Vec<Termin>> {
    let mut termine = alle(m, n.0.id)?;
    let geplant: Vec<_> = termine.iter().filter(|t| t.pfad.is_some()).map(|t| (t.fach.clone(), t.datum)).collect();
    termine.retain(|t| t.pfad.is_some() || !t.note.is_empty() || !t.dran.is_empty() || !geplant.contains(&(t.fach.clone(), t.datum)));
    for t in &mut termine { if let Some(p) = pfade.iter().find(|p| Some(p.kurz.id) == t.pfad) { t.fortschritt = Some(p.kurz.fortschritt); if t.probe.is_none() { t.probe = p.probe.note.clone(); } } }
    Ok(termine)
}

/// Für die Startseite „Fächer“, das Dringendste zuerst.
pub async fn faecher(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<FachKurz>>> {
    let (pfade, zettel) = (pfade(&m, &n)?, api::sichtbare(&m, &n)?);
    let termine: Vec<Termin> = mit_stand(&m, &n, &pfade)?.into_iter().filter(|t| t.datum >= heute()).collect();
    let (fehler, vokabeln) = (fehlerheft::je_fach(&m, &n)?, training::faellig_je_fach(&m, n.0.id)?);
    let koennen = stand::koennen_je_kapitel(&stand::leistungen(&m, n.0.id)?);
    let mut themen = BTreeMap::<i64, Vec<Option<u8>>>::new();
    for (k, z) in m.db.alle("SELECT id, ganz FROM zettel", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? { themen.entry(z).or_default().push(koennen.get(&k).copied()); }
    let namen: BTreeSet<&str> = zettel.iter().map(|z| z.fach.as_str()).chain(vokabeln.keys().map(String::as_str)).chain(termine.iter().map(|t| t.fach.as_str()).filter(|f| *f != OHNE_FACH)).collect();
    let mut aus: Vec<FachKurz> = namen.into_iter().map(|name| {
        let hier: Vec<i64> = zettel.iter().filter(|z| z.fach == name).map(|z| z.id).collect();
        let mut seine: Vec<FachPfad> = pfade.iter().filter(|p| p.zettel.iter().any(|z| z.fach == name)).map(|p| FachPfad { kurz: p.kurz.clone(), zettel: p.zettel.iter().map(|z| z.id).collect(), weiter: weiter(p) }).collect();
        seine.sort_by_key(|p| (p.vorbei(), !p.kurz.termin, p.kurz.tage.abs(), p.kurz.id));
        let laufend: Vec<(u8, u32)> = seine.iter().filter(|p| !p.vorbei()).map(|p| (p.kurz.fortschritt, p.kurz.einheiten)).collect();
        let stoff: Vec<Option<u8>> = hier.iter().filter_map(|z| themen.get(z)).flatten().copied().collect();
        FachKurz {
            name: name.into(), prozent: fach_prozent(&laufend, &stoff), zettel: hier.len() as u32, pfade: seine, arbeit: termine.iter().find(|t| t.fach == name).cloned(),
            fehler: fehler.get(name).copied().unwrap_or(0), vokabeln: vokabeln.get(name).copied().unwrap_or(0),
        }
    }).collect();
    // Was keine Arbeit hat, kommt danach: erst, was heute dran ist, dann, was schon angefangen ist.
    aus.sort_by_key(|f| (f.arbeit.as_ref().map_or(NaiveDate::MAX, |t| t.datum), !f.weiter().is_some_and(|w| w.1.heute), f.vokabeln == 0, f.prozent.is_none()));
    Ok(Json(aus))
}

/// Die Station, die in einem Lernpfad gerade dran ist.
fn weiter(p: &Pfad) -> Option<Weiter> {
    let (e, s) = p.einheiten.iter().find_map(|e| Some((e, e.stationen.iter().find(|s| s.stand == StationsStand::Dran)?)))?;
    Some(Weiter { titel: if s.art == StationsArt::Lernen { e.titel.clone() } else { s.name().into() }, minuten: s.minuten, heute: p.kurz.heute_offen > 0 })
}

pub async fn uebersicht(State(m): State<Mitte>, n: Nutzer) -> R<Json<Heute>> { Ok(Json(heute_fuer(&m, &n)?)) }

pub fn heute_fuer(m: &Mitte, n: &Nutzer) -> R<Heute> {
    let pfade = pfade(m, n)?;
    let termine = mit_stand(m, n, &pfade)?;
    let (mut vorbei, termine): (Vec<_>, Vec<_>) = termine.into_iter().partition(|t| t.datum < heute());
    vorbei.reverse();
    let mut schritte: Vec<HeuteSchritt> = pfade.iter().filter_map(schritt).collect();
    // Die nächste Arbeit zuerst, was keinen Termin hat zuletzt.
    schritte.sort_by_key(|s| s.tage.unwrap_or(i64::MAX));
    let ((fehler, fehler_alle), vokabeln) = (fehlerheft::zahlen(m, n)?, training::faellig(m, n.0.id)?);
    let minuten = schritte.iter().map(|s| s.minuten).sum::<u32>() + minuten_fehler(fehler) + minuten_vokabeln(vokabeln);
    Ok(Heute { schritte, termine, vorbei, fehler, fehler_alle, vokabeln, minuten })
}

fn pruefe(t: &TerminNeu) -> R<(String, String)> {
    let (fach, titel) = (t.fach.trim().to_string(), t.titel.trim().to_string());
    if fach.chars().count() > 40 { return Err(Fehler::eingabe("Wähle ein Fach.")); }
    if titel.chars().count() > 80 || t.note.trim().chars().count() > NOTE_LAENGE || t.dran.trim().chars().count() > DRAN_LAENGE { return Err(Fehler::eingabe("Das ist zu lang. Schreibe kürzer.")); }
    Ok((fach, if titel.is_empty() { "Klassenarbeit".into() } else { titel }))
}
fn kein_fach() -> Fehler { Fehler::eingabe("Wähle ein Fach.") }
fn datum_pruefen(d: NaiveDate) -> R<()> { if (-365..=365).contains(&(d - heute()).num_days()) { Ok(()) } else { Err(Fehler::eingabe("Das Datum darf höchstens ein Jahr entfernt sein.")) } }

pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(t): Json<TerminNeu>) -> R<Json<i64>> {
    let (fach, titel) = pruefe(&t)?;
    if fach.is_empty() { return Err(kein_fach()); }
    datum_pruefen(t.datum)?;
    if m.db.zahl("SELECT count(*) FROM termine WHERE nutzer = ?", [n.0.id])? >= HOECHSTENS { return Err(Fehler::eingabe("Du hast schon sehr viele Arbeiten eingetragen. Lösche zuerst alte.")); }
    Ok(Json(m.db.neu("INSERT INTO termine (nutzer, fach, titel, datum, note, dran, am) VALUES (?, ?, ?, ?, ?, ?, ?)", params![n.0.id, fach, titel, t.datum.to_string(), t.note.trim(), t.dran.trim(), jetzt()])?))
}

fn meiner(m: &Mitte, n: &Nutzer, id: i64) -> R<Termin> { alle(m, n.0.id)?.into_iter().find(|t| t.id == id).ok_or_else(Fehler::fehlt) }

pub async fn aendern(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(t): Json<TerminNeu>) -> R<StatusCode> {
    let da = meiner(&m, &n, id)?;
    let (fach, titel) = pruefe(&t)?;
    if let Some(p) = da.pfad {
        // Die Note der Probearbeit bleibt zum Vergleichen, auch wenn der Lernpfad später weg ist.
        let probe = pfad::pfad_ganz(&m, &n, pfad::pfad_roh(&m, &n, p)?)?.probe.note;
        m.db.tu("UPDATE termine SET note = ?, dran = ?, probe = coalesce(?, probe) WHERE id = ?", params![t.note.trim(), t.dran.trim(), probe, id])?;
    } else {
        if fach.is_empty() { return Err(kein_fach()); }
        if t.datum != da.datum { datum_pruefen(t.datum)?; }
        m.db.tu("UPDATE termine SET fach = ?, titel = ?, datum = ?, note = ?, dran = ? WHERE id = ?", params![fach, titel, t.datum.to_string(), t.note.trim(), t.dran.trim(), id])?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<StatusCode> {
    let t = meiner(&m, &n, id)?;
    if t.pfad.is_some() && t.datum >= heute() { return Err(Fehler::eingabe("Dieser Termin gehört zu einem Lernpfad. Ändere ihn dort.")); }
    m.db.tu("DELETE FROM termine WHERE id = ?", [id])?;
    Ok(StatusCode::NO_CONTENT)
}
