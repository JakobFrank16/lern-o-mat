//! Vokabel- und Rechentrainer: Hier stehen nur Listen und Stände, gerechnet wird in `gemeinsam`. Beides gehört der Person allein und kommt ohne KI aus.
use crate::auth::Nutzer;
use crate::db::{als_json, aus_json, heute, jetzt};
use crate::{Fehler, Mitte, R};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use gemeinsam::lernpfad::Kartenstand;
use gemeinsam::rechnen::{self, Rechenantwort, Rechenstand};
use gemeinsam::vokabeln::{self, LISTEN, Richtung, SPRACHEN, VOKABELN_JE_LISTE, Vokabel, VokabelAntwort, VokabelKarte, VokabelListe, VokabelText};
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet};

// ── Vokabeln ──────────────────────────────────────────────────────────────

struct Liste { id: i64, titel: String, fach: String, vokabeln: Vec<Vokabel> }
type Staende = BTreeMap<(String, String, Richtung), Kartenstand>;

fn kuerzel(r: Richtung) -> &'static str { match r { Richtung::Deutsch => "deutsch", Richtung::Fremd => "fremd" } }

fn listen(m: &Mitte, nutzer: i64) -> R<Vec<Liste>> {
    Ok(m.db.alle("SELECT id, titel, fach, vokabeln FROM vokabellisten WHERE nutzer = ? ORDER BY fach, id DESC", [nutzer], |r| Ok(Liste { id: r.get(0)?, titel: r.get(1)?, fach: r.get(2)?, vokabeln: aus_json(&r.get::<_, String>(3)?) }))?)
}
fn staende(m: &Mitte, nutzer: i64) -> R<Staende> {
    Ok(m.db.alle("SELECT fach, wort, richtung, stand, zuletzt FROM vokabelstand WHERE nutzer = ?", [nutzer], |r| {
        Ok(((r.get(0)?, r.get(1)?, if r.get::<_, String>(2)? == "fremd" { Richtung::Fremd } else { Richtung::Deutsch }), Kartenstand { fach: r.get(3)?, zuletzt: r.get::<_, String>(4)?.parse().ok() }))
    })?.into_iter().collect())
}
fn karten(l: &Liste, s: &Staende) -> Vec<VokabelKarte> { vokabeln::runde(&l.vokabeln, |w, r| s.get(&(l.fach.clone(), w.into(), r)).copied(), heute()) }
fn zeige(l: Liste, s: &Staende) -> VokabelListe {
    let hat = |v: &Vokabel, r| s.get(&(l.fach.clone(), vokabeln::schluessel(&v.fremd), r)).copied();
    let sitzt = l.vokabeln.iter().filter(|v| vokabeln::sitzt(hat(v, Richtung::Deutsch), hat(v, Richtung::Fremd))).count() as u32;
    VokabelListe { faellig: karten(&l, s).len() as u32, sitzt, id: l.id, titel: l.titel, fach: l.fach, vokabeln: l.vokabeln }
}

/// Wie viele Vokabeln heute in allen Listen dran sind. Unberührte Listen drängen niemanden.
pub fn faellig(m: &Mitte, nutzer: i64) -> R<u32> { Ok(faellig_je_fach(m, nutzer)?.values().sum()) }

/// Dasselbe je Sprache, in der es Listen gibt.
pub fn faellig_je_fach(m: &Mitte, nutzer: i64) -> R<BTreeMap<String, u32>> {
    let (s, mut aus) = (staende(m, nutzer)?, BTreeMap::new());
    for l in listen(m, nutzer)? { *aus.entry(l.fach.clone()).or_default() += karten(&l, &s).iter().filter(|k| !k.neu).count() as u32; }
    Ok(aus)
}

pub async fn alle(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<VokabelListe>>> { let s = staende(&m, n.0.id)?; Ok(Json(listen(&m, n.0.id)?.into_iter().map(|l| zeige(l, &s)).collect())) }

fn meine(m: &Mitte, n: &Nutzer, id: i64) -> R<Liste> { listen(m, n.0.id)?.into_iter().find(|l| l.id == id).ok_or_else(Fehler::fehlt) }

pub async fn eine(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<VokabelListe>> { Ok(Json(zeige(meine(&m, &n, id)?, &staende(&m, n.0.id)?))) }
pub async fn runde(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Vec<VokabelKarte>>> { Ok(Json(karten(&meine(&m, &n, id)?, &staende(&m, n.0.id)?))) }

fn pruefe(t: &VokabelText) -> R<(String, Vec<Vokabel>)> {
    let titel: String = t.titel.trim().chars().take(80).collect();
    if !SPRACHEN.contains(&t.fach.as_str()) { return Err(Fehler::eingabe("Wähle eine Sprache.")); }
    let (v, nicht) = vokabeln::lies(&t.text);
    if let Some(z) = nicht.first() { return Err(Fehler::eingabe(&format!("Diese Zeile verstehe ich nicht: „{}“. Schreibe das fremde Wort, dann =, dann das deutsche.", z.chars().take(60).collect::<String>()))); }
    if v.is_empty() || v.len() > VOKABELN_JE_LISTE { return Err(Fehler::eingabe(&format!("Eine Liste hat 1 bis {VOKABELN_JE_LISTE} Vokabeln."))); }
    Ok((if titel.is_empty() { format!("{} Vokabeln", v.len()) } else { titel }, v))
}

/// Stände zu Wörtern, die in keiner Liste mehr stehen, braucht niemand.
fn raeume(m: &Mitte, nutzer: i64) -> R<()> {
    let da: BTreeSet<(String, String)> = listen(m, nutzer)?.into_iter().flat_map(|l| { let f = l.fach; l.vokabeln.into_iter().map(move |v| (f.clone(), vokabeln::schluessel(&v.fremd))) }).collect();
    for (fach, wort, _) in staende(m, nutzer)?.into_keys() { if !da.contains(&(fach.clone(), wort.clone())) { m.db.tu("DELETE FROM vokabelstand WHERE nutzer = ? AND fach = ? AND wort = ?", params![nutzer, fach, wort])?; } }
    Ok(())
}

pub async fn neu(State(m): State<Mitte>, n: Nutzer, Json(t): Json<VokabelText>) -> R<Json<i64>> {
    let (titel, v) = pruefe(&t)?;
    if m.db.zahl("SELECT count(*) FROM vokabellisten WHERE nutzer = ?", [n.0.id])? >= LISTEN { return Err(Fehler::eingabe(&format!("Du hast schon {LISTEN} Listen. Lösche zuerst eine alte."))); }
    Ok(Json(m.db.neu("INSERT INTO vokabellisten (nutzer, titel, fach, vokabeln, am) VALUES (?, ?, ?, ?, ?)", params![n.0.id, titel, t.fach, als_json(&v), jetzt()])?))
}

pub async fn aendern(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(t): Json<VokabelText>) -> R<StatusCode> {
    meine(&m, &n, id)?;
    let (titel, v) = pruefe(&t)?;
    m.db.tu("UPDATE vokabellisten SET titel = ?, fach = ?, vokabeln = ? WHERE id = ?", params![titel, t.fach, als_json(&v), id])?;
    raeume(&m, n.0.id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<StatusCode> {
    meine(&m, &n, id)?;
    m.db.tu("DELETE FROM vokabellisten WHERE id = ?", [id])?;
    raeume(&m, n.0.id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Prüft eine Antwort und merkt sich, wie gut das Wort sitzt. Der getippte Text wird nicht gespeichert.
pub async fn antwort(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(a): Json<VokabelAntwort>) -> R<StatusCode> {
    if a.antwort.chars().count() > 4 * vokabeln::VOKABEL_LAENGE { return Err(Fehler::eingabe("Deine Antwort ist zu lang.")); }
    let l = meine(&m, &n, id)?;
    let v = l.vokabeln.iter().find(|v| v.fremd == a.fremd).ok_or_else(Fehler::fehlt)?;
    let wort = vokabeln::schluessel(&v.fremd);
    let stand = staende(&m, n.0.id)?.get(&(l.fach.clone(), wort.clone(), a.richtung)).copied().unwrap_or_default().nach_antwort(vokabeln::pruefe(v, a.richtung, &a.antwort) == vokabeln::Treffer::Richtig, heute());
    m.db.tu("INSERT OR REPLACE INTO vokabelstand (nutzer, fach, wort, richtung, stand, zuletzt) VALUES (?, ?, ?, ?, ?, ?)", params![n.0.id, l.fach, wort, kuerzel(a.richtung), stand.fach, heute().to_string()])?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Rechnen ───────────────────────────────────────────────────────────────

fn rechenstaende(m: &Mitte, nutzer: i64) -> R<Vec<Rechenstand>> {
    Ok(m.db.alle("SELECT stand FROM rechenstand WHERE nutzer = ? ORDER BY am DESC", [nutzer], |r| Ok(aus_json(&r.get::<_, String>(0)?)))?)
}
pub async fn rechenstand(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<Rechenstand>>> { Ok(Json(rechenstaende(&m, n.0.id)?)) }

pub async fn gerechnet(State(m): State<Mitte>, n: Nutzer, Json(a): Json<Rechenantwort>) -> R<Json<Rechenstand>> {
    let t = rechnen::thema(&a.thema).ok_or_else(Fehler::fehlt)?;
    let s = rechenstaende(&m, n.0.id)?.into_iter().find(|s| s.thema == a.thema).unwrap_or_else(|| Rechenstand { thema: t.kuerzel.into(), ..Default::default() }).auf(a.stufe).nach(a.stimmt, a.fehler_davor);
    m.db.tu("INSERT OR REPLACE INTO rechenstand (nutzer, thema, stand, am) VALUES (?, ?, ?, ?)", params![n.0.id, t.kuerzel, als_json(&s), jetzt()])?;
    Ok(Json(s))
}
