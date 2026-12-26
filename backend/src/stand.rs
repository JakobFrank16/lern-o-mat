//! Der gemeinsame Lernstand: Jede ausgewertete Antwort aus Quiz, Lernpfad und Probearbeit zählt. Daraus wird, was sitzt und was noch fehlt.
//! Alles hier sieht nur die Person selbst.
use crate::auth::Nutzer;
use crate::db::{aus_json, heute, jetzt};
use crate::{Mitte, R, api};
use axum::Json;
use axum::extract::{Path, State};
use gemeinsam::*;
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet};

pub struct Neu { pub kapitel: i64, pub frage: String, pub art: AufgabenArt, pub stufe: u8, pub anteil: f64 }

/// Hält Antworten fest. Zu derselben Frage aus demselben Quiz oder derselben Arbeit zählt nur die letzte Bewertung.
pub fn merke(m: &Mitte, nutzer: i64, quelle: &str, herkunft: i64, neu: &[Neu]) -> R<()> {
    let mut c = m.db.sperre();
    let t = c.transaction()?;
    for x in neu {
        if herkunft != 0 { t.execute("DELETE FROM leistungen WHERE nutzer = ? AND quelle = ? AND herkunft = ? AND frage = ?", params![nutzer, quelle, herkunft, x.frage])?; }
        // Das Kapitel kann inzwischen gelöscht sein.
        t.execute("INSERT INTO leistungen (nutzer, kapitel, frage, art, stufe, anteil, quelle, herkunft, am) SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9 WHERE EXISTS (SELECT 1 FROM zettel WHERE id = ?2)",
            params![nutzer, x.kapitel, x.frage, x.art.kuerzel(), x.stufe, x.anteil, quelle, herkunft, jetzt()])?;
    }
    t.commit()?;
    Ok(())
}

/// Themen, die im Quiz oder in der Arbeit nicht saßen, kommen im Lernpfad früher wieder dran.
pub fn passe_pfad_an(m: &Mitte, nutzer: i64, schwach: &[i64]) -> R<()> {
    let gestern = heute() - chrono::Duration::days(1);
    for k in schwach {
        // Was heute schon geübt wurde, bleibt für heute gut.
        let n = m.db.tu("UPDATE karten SET fach = min(fach, 1), zuletzt = ? WHERE nutzer = ? AND zettel = ? AND zuletzt < ?", params![gestern.to_string(), nutzer, k, heute().to_string()])?;
        if n > 0 { m.db.tu("DELETE FROM etappen WHERE tag = ? AND pfad IN (SELECT p.id FROM pfade p, json_each(p.zettel) j WHERE p.nutzer = ? AND j.value = ?)", params![heute().to_string(), nutzer, k])?; }
    }
    Ok(())
}

/// Die letzten Antworten einer Person, neueste zuerst.
pub fn leistungen(m: &Mitte, nutzer: i64) -> R<Vec<Leistung>> {
    Ok(m.db.alle("SELECT kapitel, art, stufe, anteil FROM leistungen WHERE nutzer = ? ORDER BY id DESC LIMIT 1500", [nutzer], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?)))?
        .into_iter().filter_map(|(kapitel, art, stufe, anteil)| Some(Leistung { kapitel, art: AufgabenArt::von(&art)?, stufe, anteil })).collect())
}

/// Je Kapitel, wie gut es gerade klappt.
pub fn koennen_je_kapitel(l: &[Leistung]) -> BTreeMap<i64, u8> {
    let kapitel: BTreeSet<i64> = l.iter().map(|x| x.kapitel).collect();
    kapitel.into_iter().filter_map(|k| Some((k, koennen(l.iter().filter(|x| x.kapitel == k))?))).collect()
}

fn themenstand(l: &[Leistung], zettel: i64, kapitel: i64, thema: String) -> Themenstand {
    let da: Vec<&Leistung> = l.iter().filter(|x| x.kapitel == kapitel).collect();
    let jetzt = koennen(da.iter().copied());
    // Vergleich mit dem Stand vor den letzten acht Antworten.
    let frueher = (da.len() >= 13).then(|| koennen(da[8..].iter().copied())).flatten();
    Themenstand { kapitel, zettel, thema, koennen: jetzt, frueher, lage: lage(jetzt, da.len()), zahl: da.len() as u32 }
}

/// Arten von Aufgaben, die mindestens dreimal vorkamen, die schwächste zuerst.
pub fn arten(l: &[Leistung]) -> Vec<ArtStand> {
    let mut aus: Vec<ArtStand> = AufgabenArt::ALLE.into_iter().filter_map(|art| {
        let da: Vec<&Leistung> = l.iter().filter(|x| x.art == art).collect();
        Some(ArtStand { art, koennen: koennen(da.iter().copied()).filter(|_| da.len() >= 3)?, zahl: da.len() as u32 })
    }).collect();
    aus.sort_by_key(|a| a.koennen);
    aus
}

/// Der eigene Lernpfad, in dem ein Thema vorkommt.
fn pfad_mit(m: &Mitte, nutzer: i64, kapitel: i64) -> R<Option<i64>> {
    Ok(m.db.eins("SELECT p.id FROM pfade p, json_each(p.zettel) j WHERE p.nutzer = ? AND j.value = ? ORDER BY p.benutzt DESC LIMIT 1", [nutzer, kapitel], |r| r.get(0))?)
}

/// Rat zu den Themen eines Ergebnisses, bei denen weniger als drei Viertel stimmten.
pub fn rat_zu(m: &Mitte, n: &Nutzer, themen: &[ThemaErgebnis]) -> R<Vec<Rat>> {
    let mut schwach: Vec<&ThemaErgebnis> = themen.iter().filter(|t| t.kapitel != 0 && t.moeglich > 0 && !sitzt(t.punkte, t.moeglich)).collect();
    schwach.sort_by(|a, b| (a.punkte / f64::from(a.moeglich)).total_cmp(&(b.punkte / f64::from(b.moeglich))));
    let mut aus = vec![];
    for t in schwach.into_iter().take(4) {
        let Ok(z) = api::zettel_kurz(m, n, t.zettel) else { continue };
        aus.push(Rat { kapitel: t.kapitel, zettel: t.zettel, thema: t.thema.clone(), grund: format!("{} von {} Punkten", punkte_text(t.punkte), t.moeglich), pfad: pfad_mit(m, n.0.id, t.kapitel)?, lesen: z.lesen });
    }
    Ok(aus)
}

/// Rat aus dem Lernstand: die schwächsten Themen zuerst.
fn rat_aus(m: &Mitte, n: &Nutzer, themen: &[Themenstand], darf_lesen: &BTreeSet<i64>) -> R<Vec<Rat>> {
    let mut schwach: Vec<&Themenstand> = themen.iter().filter(|t| t.lage == Lage::Ueben).collect();
    schwach.sort_by_key(|t| t.koennen);
    schwach.into_iter().take(3).map(|t| Ok(Rat { kapitel: t.kapitel, zettel: t.zettel, thema: t.thema.clone(), grund: format!("Zuletzt waren etwa {} % richtig", t.koennen.unwrap_or(0)), pfad: pfad_mit(m, n.0.id, t.kapitel)?, lesen: darf_lesen.contains(&t.zettel) })).collect()
}

/// Rat für die Themen eines Lernpfads.
pub fn rat_im_pfad(m: &Mitte, n: &Nutzer, pfad: i64, kapitel: &[(i64, i64, String)]) -> R<Vec<Rat>> {
    let l = leistungen(m, n.0.id)?;
    let themen: Vec<Themenstand> = kapitel.iter().map(|(z, k, t)| themenstand(&l, *z, *k, t.clone())).collect();
    let mut r = rat_aus(m, n, &themen, &kapitel.iter().map(|k| k.0).collect())?;
    for x in &mut r { x.pfad = Some(pfad); }
    Ok(r)
}

fn lernstand(m: &Mitte, n: &Nutzer, nur: Option<i64>) -> R<Lernstand> {
    let da: Vec<ZettelKurz> = api::sichtbare(m, n)?.into_iter().filter(|z| nur.is_none_or(|x| x == z.id)).collect();
    let l = leistungen(m, n.0.id)?;
    let mut themen = vec![];
    for z in &da { for (k, t) in m.db.alle("SELECT id, thema FROM zettel WHERE ganz = ? ORDER BY id", [z.id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? { themen.push(themenstand(&l, z.id, k, t)); } }
    let kapitel: BTreeSet<i64> = themen.iter().map(|t| t.kapitel).collect();
    let eigene: Vec<Leistung> = l.into_iter().filter(|x| kapitel.contains(&x.kapitel)).collect();
    let lesen = da.iter().filter(|z| z.lesen).map(|z| z.id).collect();
    let rat = rat_aus(m, n, &themen, &lesen)?;
    // Nur was die Person noch sehen darf.
    let ids: BTreeSet<i64> = da.iter().map(|z| z.id).collect();
    let mut verlauf = vec![];
    for r in crate::runde::letzte(m, n, 60)? {
        if r.zettel.iter().any(|z| ids.contains(z)) && r.fertig && let Some(a) = &r.auswertung { verlauf.push(Ergebnis { id: r.id, probe: false, titel: r.titel.clone(), am: r.am, prozent: a.prozent, note: None }); }
    }
    for (id, mit) in m.db.alle("SELECT b.id, CASE p.mit WHEN '[]' THEN json_array(p.zettel) ELSE p.mit END FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE b.nutzer = ? AND b.abgegeben ORDER BY b.id DESC LIMIT 40", [n.0.id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        if !aus_json::<Vec<i64>>(&mit).iter().any(|z| ids.contains(z)) { continue; }
        let Ok(b) = crate::arbeit::bearbeitung(m, n, id) else { continue };
        if b.note.is_none() { continue; }
        let hat: f64 = b.punkte.iter().flatten().sum();
        verlauf.push(Ergebnis { id, probe: true, titel: b.thema, am: m.db.zahl("SELECT am FROM bearbeitungen WHERE id = ?", [id])?, prozent: prozent(hat, b.aufgaben.iter().map(|a| f64::from(a.punkte)).sum()), note: b.note });
    }
    verlauf.sort_by_key(|e| std::cmp::Reverse(e.am));
    verlauf.truncate(30);
    let offen = crate::runde::letzte(m, n, 1)?.into_iter().find(|r| !r.fertig && r.zettel.iter().any(|z| ids.contains(z))).map(|r| r.id);
    Ok(Lernstand { themen, arten: arten(&eigene), verlauf, rat, offen })
}

pub async fn alles(State(m): State<Mitte>, n: Nutzer) -> R<Json<Lernstand>> { Ok(Json(lernstand(&m, &n, None)?)) }

pub async fn eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Lernstand>> {
    api::zettel_kurz(&m, &n, id)?;
    Ok(Json(lernstand(&m, &n, Some(id))?))
}
