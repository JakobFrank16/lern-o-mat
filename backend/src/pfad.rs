//! Lernpfad: Planen, Stationen, Fortschritt. Gerechnet wird in `gemeinsam::lernpfad`, hier stehen Speicher und Rechte.
use crate::api::{self, bearbeitung, beginne, kapitel, zettel_kurz};
use crate::auth::Nutzer;
use crate::db::{als_json, aus_json, heute, jetzt};
use crate::{Fehler, Mitte, R, lernen};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::NaiveDate;
use gemeinsam::lernpfad::{self, Einheit, FrageRef, Schritt, SchrittRef, Stand, StationsArt, Stoff};
use gemeinsam::*;
use rusqlite::{Row, params};
use std::collections::{BTreeMap, BTreeSet, HashSet};

type Leer = R<StatusCode>;
const OK: Leer = Ok(StatusCode::NO_CONTENT);

pub struct PfadRoh {
    id: i64, titel: String, datum: NaiveDate, ziel: u8, zettel: Vec<i64>, erstellt: i64, auto: Option<i64>, termin: bool, benutzt: i64,
    plan: Vec<Einheit>, minuten: u32, wuensche: Vec<String>,
}

fn pfad_aus(r: &Row) -> rusqlite::Result<PfadRoh> {
    let (datum, termin): (NaiveDate, bool) = (r.get::<_, String>(2)?.parse().unwrap_or_default(), r.get(7)?);
    // Ohne Termin läuft der Plan nie ab.
    let datum = if termin { datum } else { datum.max(heute() + chrono::Duration::days(3)) };
    Ok(PfadRoh {
        id: r.get(0)?, titel: r.get(1)?, datum, ziel: r.get(3)?, zettel: aus_json(&r.get::<_, String>(4)?), erstellt: r.get(5)?, auto: r.get(6)?, termin, benutzt: r.get(8)?,
        plan: aus_json(&r.get::<_, String>(9)?), minuten: r.get(10)?, wuensche: aus_json(&r.get::<_, String>(11)?),
    })
}
const PFAD: &str = "SELECT id, titel, datum, ziel, zettel, erstellt, auto, termin, coalesce((SELECT l.benutzt FROM lernstoff l WHERE l.nutzer = pfade.nutzer AND l.zettel = pfade.auto), pfade.benutzt), plan, minuten, wuensche FROM pfade";

// ── Stoff ─────────────────────────────────────────────────────────────────

/// Die gewählten Kapitel, soweit die Person sie lesen und üben darf, in der gewählten Reihenfolge.
struct Material { zettel: Vec<ZettelKurz>, kapitel: Vec<(i64, Kapitel)> }

fn material(m: &Mitte, n: &Nutzer, ids: &[i64]) -> R<Material> {
    // Gelöschte oder zurückgezogene Zettel fallen einfach heraus.
    let mut zettel = api::zettel_mit_quiz(m, n, ids)?;
    let mut alle = Vec::<(i64, Kapitel)>::new();
    zettel.retain(|z| z.lesen && z.quiz);
    for z in &zettel { alle.extend(kapitel(m, z.id)?.into_iter().filter(|k| ids.contains(&k.id)).map(|k| (z.id, k))); }
    alle.sort_by_key(|(_, k)| ids.iter().position(|z| *z == k.id));
    Ok(Material { zettel, kapitel: alle })
}

impl Material {
    fn stoff(&self) -> Vec<Stoff> {
        self.kapitel.iter().map(|(_, k)| Stoff {
            zettel: k.id,
            // Eine Erklärung liest man langsamer als eine Geschichte: rund 110 Wörter in der Minute.
            lesen: k.inhalt.erklaerschritte.iter().map(|s| (s.split_whitespace().count() as u32).div_ceil(110).max(1)).collect(),
            fragen: k.inhalt.fragen.iter().zip(k.inhalt.schritt_je_frage()).map(|(f, s)| (f.id, f.stufe, s)).collect(),
        }).collect()
    }

    /// Überschrift und Themen je Einheit. Verteilt sich ein Thema auf mehrere Einheiten, bekommen sie Nummern.
    fn namen(&self, plan: &[Einheit]) -> Vec<(String, Vec<String>, Vec<String>)> {
        let je: Vec<Vec<i64>> = plan.iter().map(|e| { let mut k: Vec<i64> = e.schritte.iter().map(|s| s.zettel).collect(); k.dedup(); k }).collect();
        let mut teil = BTreeMap::<i64, u32>::new();
        je.iter().map(|k| {
            let von: Vec<&Kapitel> = k.iter().filter_map(|id| self.kapitel.iter().find(|x| x.1.id == *id).map(|x| &x.1)).collect();
            let themen: Vec<String> = von.iter().map(|k| k.thema.clone()).collect();
            let mut faecher: Vec<String> = k.iter().filter_map(|id| { let ganz = self.kapitel.iter().find(|x| x.1.id == *id)?.0; Some(self.zettel.iter().find(|z| z.id == ganz)?.fach.clone()) }).collect();
            faecher.dedup();
            let titel = match &themen[..] {
                [] => "Alles wiederholen".to_string(),
                [eins] => {
                    let allein = je.iter().filter(|x| x[..] == k[..]).count();
                    let t = teil.entry(k[0]).or_default();
                    *t += 1;
                    if allein > 1 { format!("{eins}, Teil {t}") } else { eins.clone() }
                }
                [a, b] => format!("{a} und {b}"),
                [a, rest @ ..] => format!("{a} und {} weitere Themen", rest.len()),
            };
            (titel, themen, faecher)
        }).collect()
    }
}

/// Alle Themen, aus denen ein Pfad entstehen kann.
fn themen_da(m: &Mitte, n: &Nutzer) -> R<Vec<PfadThema>> {
    let mut l = vec![];
    for z in api::sichtbare(m, n)?.into_iter().filter(|z| z.lesen && z.quiz && z.fragen > 0) {
        l.extend(m.db.alle("SELECT id, thema FROM zettel WHERE ganz = ? ORDER BY id", [z.id], |r| Ok(PfadThema { id: r.get(0)?, thema: r.get(1)?, zettel: z.id, titel: z.titel.clone(), fach: z.fach.clone(), klasse: z.klasse }))?);
    }
    Ok(l)
}

pub async fn themen(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<PfadThema>>> { Ok(Json(themen_da(&m, &n)?)) }

// ── Plan ──────────────────────────────────────────────────────────────────

/// Alles, was über den Stand eines Pfads gespeichert ist, und der Stoff dazu.
struct Lage {
    material: Material,
    stoff: Vec<Stoff>,
    schritte: Vec<Schritt>,
    refs: Vec<SchrittRef>,
    /// Gelernte Schritte mit ihren Sternen.
    gelesen: BTreeMap<SchrittRef, u8>,
    /// Geschaffte Stationen: Sterne und Tag.
    fertig: BTreeMap<(u32, StationsArt), (u8, Option<NaiveDate>)>,
}

impl Lage {
    fn lade(m: &Mitte, n: &Nutzer, p: &PfadRoh) -> R<Self> {
        let material = material(m, n, &p.zettel)?;
        let stoff = material.stoff();
        let schritte = lernpfad::schritte(&stoff, p.ziel);
        let refs = schritte.iter().map(|s| s.schritt).collect();
        let gelesen = m.db.alle("SELECT zettel, schritt, sterne FROM gelesen WHERE pfad = ?", [p.id], |r| Ok((SchrittRef { zettel: r.get(0)?, schritt: r.get(1)? }, r.get(2)?)))?.into_iter().collect();
        let fertig = m.db.alle("SELECT einheit, art, sterne, am FROM stationen WHERE pfad = ?", [p.id], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, u8>(2)?, r.get::<_, String>(3)?)))?
            .into_iter().filter_map(|(e, a, s, am)| Some(((e, StationsArt::aus(&a)?), (s, am.parse().ok())))).collect();
        Ok(Self { material, stoff, schritte, refs, gelesen, fertig })
    }
    fn begonnen(&self) -> BTreeSet<u32> { self.fertig.keys().map(|k| k.0).filter(|e| *e > 0).collect() }
    fn gelernt(&self) -> BTreeSet<SchrittRef> { self.gelesen.keys().copied().collect() }
    fn mindestens(&self, plan: &[Einheit]) -> u32 { lernpfad::mindestens(&self.refs, plan, &self.begonnen(), &self.gelernt()) }

    /// Plant neu und speichert. Geschafftes und Begonnenes bleibt.
    fn plane(&self, m: &Mitte, p: &PfadRoh, anzahl: u32) -> R<Vec<Einheit>> {
        let plan = lernpfad::plane(&self.refs, &p.plan, &self.begonnen(), &self.gelernt(), anzahl);
        m.db.tu("UPDATE pfade SET plan = ? WHERE id = ?", params![als_json(&plan), p.id])?;
        Ok(plan)
    }

    /// Der gespeicherte Plan. Fehlt er oder hat sich der Stoff geändert, entsteht er neu.
    fn plan(&self, m: &Mitte, p: &PfadRoh) -> R<Vec<Einheit>> {
        if self.refs.is_empty() { return Ok(vec![]); }
        let geplant: BTreeSet<_> = p.plan.iter().flat_map(|e| e.schritte.iter().copied()).collect();
        let da: BTreeSet<_> = self.refs.iter().copied().collect();
        if !p.plan.is_empty() && geplant == da { return Ok(p.plan.clone()); }
        let vorschlag = lernpfad::vorschlag(&self.schritte, p.minuten, p.termin.then(|| (p.datum - heute()).num_days()));
        let bisher = p.plan.len() as u32;
        let anzahl = if bisher == 0 { vorschlag } else if da.is_subset(&geplant) { bisher.min(da.len() as u32) } else { bisher.max(vorschlag) };
        self.plane(m, p, anzahl)
    }
}

pub fn pfad_ganz(m: &Mitte, n: &Nutzer, p: PfadRoh) -> R<Pfad> {
    let tag = heute();
    let l = Lage::lade(m, n, &p)?;
    let plan = l.plan(m, &p)?;
    let mindestens = l.mindestens(&plan);
    let zettel = l.material.zettel.clone();
    // Eine Arbeit für den ganzen Pfad: die eigene, bei nur einem Lernzettel dessen Arbeit.
    let einziger = if let [z] = &zettel[..] { z.id } else { 0 };
    let letzte = m.db.eins("SELECT b.id FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE b.nutzer = ? AND b.abgegeben AND b.am >= ? AND p.gesamt AND (p.pfad = ? OR p.zettel = ? AND p.pfad IS NULL) ORDER BY b.id DESC LIMIT 1", [n.0.id, p.erstellt, p.id, einziger], |r| r.get::<_, i64>(0))?;
    let geschrieben = letzte.is_some();
    let stand = Stand { gelesen: l.gelernt(), karten: api::karten(m, n.0.id)? };

    // Die Wiederholung von heute steht fest, sobald sie einmal berechnet ist, sonst wüchse sie beim Abarbeiten nach.
    let mut heutige: Vec<FrageRef> = match m.db.eins("SELECT inhalt FROM etappen WHERE pfad = ? AND tag = ?", params![p.id, tag.to_string()], |r| r.get::<_, String>(0))? {
        Some(e) => aus_json(&e),
        None => {
            let f = lernpfad::faellige(&l.stoff, &stand, p.ziel, tag, p.datum);
            m.db.tu("INSERT OR IGNORE INTO etappen VALUES (?, ?, ?)", params![p.id, tag.to_string(), als_json(&f)])?;
            f
        }
    };
    let da: HashSet<FrageRef> = l.schritte.iter().flat_map(|s| s.fragen.iter().copied()).collect();
    heutige.retain(|f| da.contains(f));
    let gekonnt = |f: &FrageRef| stand.karten.get(f).is_some_and(|k| k.zuletzt == Some(tag) && k.fach > 0);
    let offene: Vec<FrageRef> = heutige.iter().copied().filter(|f| !gekonnt(f)).collect();

    let mut bereit = !zettel.is_empty();
    let mut dauer = 0;
    for z in &zettel {
        match neueste_arbeit(m, n, z.id)? { Some(a) => dauer = dauer.max(m.db.zahl("SELECT minuten FROM probearbeiten WHERE id = ?", [a])?), None => bereit = false }
    }

    let namen = l.material.namen(&plan);
    let mut frueher = Vec::<(SchrittRef, Vec<FrageRef>)>::new();
    let mut einheiten: Vec<PfadEinheit> = plan.iter().zip(namen).enumerate().map(|(stelle, (e, (titel, themen, faecher)))| {
        let eigene: Vec<&Schritt> = e.schritte.iter().filter_map(|r| l.schritte.iter().find(|s| s.schritt == *r)).collect();
        let je: Vec<&[FrageRef]> = eigene.iter().map(|s| &s.fragen[..]).collect();
        let quiz = lernpfad::reihum(&je, lernpfad::FRAGEN_JE_QUIZ);
        let hat_frueher = frueher.iter().any(|f| !f.1.is_empty());
        let arten = lernpfad::stationen(e, stelle, !quiz.is_empty(), hat_frueher);
        let kapitel = e.schritte.first().map_or(0, |s| s.zettel);
        let alte = |k, zahl| lernpfad::auffrischen(&frueher, k, &stand.karten, tag, zahl);
        // Alles gelernt heißt: Die ganze Einheit ist geschafft, auch wenn jemand die Karten übersprungen hat.
        let gelernt = !e.schritte.is_empty() && e.schritte.iter().all(|s| stand.gelesen.contains(s));
        let hat = |a: StationsArt| gelernt || l.fertig.contains_key(&(e.nr, a));
        let schnitt = || { let s: Vec<u32> = e.schritte.iter().filter_map(|s| l.gelesen.get(s)).map(|s| u32::from(*s)).collect(); ((s.iter().sum::<u32>() + s.len() as u32 / 2) / (s.len() as u32).max(1)) as u8 };
        let stationen: Vec<Station> = arten.iter().map(|art| {
            let (fragen, auffrischen) = match art {
                StationsArt::Karten => (lernpfad::reihum(&je, lernpfad::KARTEN_JE_STATION), vec![]),
                StationsArt::Quiz => (quiz.clone(), alte(kapitel, lernpfad::AUFFRISCHEN)),
                StationsArt::Wiederholen => (alte(0, lernpfad::FRAGEN_ZUM_WIEDERHOLEN), vec![]),
                StationsArt::Pruefen => (alte(0, lernpfad::FRAGEN_ZUM_PRUEFEN), vec![]),
                _ => (vec![], vec![]),
            };
            let sterne = l.fertig.get(&(e.nr, *art)).map(|s| s.0).or_else(|| (gelernt && *art == StationsArt::Quiz).then(schnitt)).unwrap_or(0);
            Station {
                einheit: e.nr, art: *art, schritte: e.schritte.clone(), minuten: lernpfad::minuten(*art, eigene.iter().map(|s| s.lesen).sum(), fragen.len() + auffrischen.len()),
                fragen, auffrischen, sterne, stand: if hat(*art) { StationsStand::Geschafft } else { StationsStand::Gesperrt },
            }
        }).collect();
        let fertig = gelernt || stationen.iter().all(|s| s.stand == StationsStand::Geschafft);
        frueher.extend(eigene.iter().map(|s| (s.schritt, s.fragen.clone())));
        let am = l.fertig.iter().filter(|(k, _)| k.0 == e.nr).filter_map(|(_, s)| s.1).max();
        PfadEinheit { nr: e.nr, titel, faecher, themen, tag: am.filter(|_| fertig), fertig, stationen }
    }).collect();
    let anzahl = einheiten.len() as u32;
    let geschafft = einheiten.iter().filter(|e| e.fertig).count() as u32;

    // Tage für das, was noch offen ist.
    let heute_geschafft = einheiten.iter().filter(|e| e.fertig && e.tag == Some(tag)).count();
    let tage = lernpfad::tage((anzahl - geschafft) as usize, heute_geschafft, tag, p.termin.then_some(p.datum));
    for (e, t) in einheiten.iter_mut().filter(|e| !e.fertig).zip(tage) { e.tag = Some(t); }

    let tage_bis = (p.datum - tag).num_days();
    let alle_gelernt = anzahl > 0 && geschafft == anzahl;
    let geprueft = l.fertig.contains_key(&(0, StationsArt::Pruefen));
    let frei = geprueft || geschrieben || (p.termin && tage_bis <= 1) || (alle_gelernt && da.is_empty());
    if anzahl > 0 {
        let mut stationen = vec![];
        if !da.is_empty() {
            let fragen = lernpfad::auffrischen(&frueher, 0, &stand.karten, tag, lernpfad::FRAGEN_ZUM_PRUEFEN);
            stationen.push(Station { einheit: 0, art: StationsArt::Pruefen, schritte: vec![], minuten: lernpfad::minuten(StationsArt::Pruefen, 0, fragen.len()), fragen, auffrischen: vec![], sterne: l.fertig.get(&(0, StationsArt::Pruefen)).map_or(0, |s| s.0), stand: if geprueft { StationsStand::Geschafft } else { StationsStand::Gesperrt } });
        }
        stationen.push(Station { einheit: 0, art: StationsArt::Aufgaben, schritte: vec![], fragen: vec![], auffrischen: vec![], minuten: if dauer > 0 { dauer as u32 } else { 45 }, sterne: 0, stand: if geschrieben { StationsStand::Geschafft } else { StationsStand::Gesperrt } });
        let mut themen: Vec<String> = l.material.kapitel.iter().map(|k| k.1.thema.clone()).collect();
        let mut faecher: Vec<String> = zettel.iter().map(|z| z.fach.clone()).collect();
        themen.dedup();
        faecher.sort();
        faecher.dedup();
        einheiten.push(PfadEinheit { nr: 0, titel: "Ziel".into(), faecher, themen, tag: None, fertig: geprueft && geschrieben, stationen });
    }

    // Gezählt werden nur die festen Stationen. Eine Arbeit, die es noch nicht gibt, zählt nicht mit.
    let zaehlt = |s: &&Station| s.art != StationsArt::Aufgaben || bereit || geschrieben;
    let fest: Vec<&Station> = einheiten.iter().flat_map(|e| &e.stationen).filter(zaehlt).collect();
    let fortschritt = if fest.is_empty() { 0 } else { (100 * fest.iter().filter(|s| s.stand == StationsStand::Geschafft).count() / fest.len()) as u8 };
    let mit_sternen: Vec<&&Station> = fest.iter().filter(|s| s.art.mit_sternen()).collect();
    let (sterne, sterne_moeglich) = (mit_sternen.iter().map(|s| u32::from(s.sterne)).sum(), 3 * mit_sternen.len() as u32);
    let offen_in = |e: &PfadEinheit| e.stationen.iter().filter(|s| s.stand != StationsStand::Geschafft).filter(zaehlt).count();
    let heute_offen = match tage_bis {
        ..0 => 0,
        _ => usize::from(!offene.is_empty()) + einheiten.iter().filter(|e| if e.nr == 0 { alle_gelernt } else { !e.fertig && e.tag == Some(tag) }).map(offen_in).sum::<usize>()
            + usize::from(!alle_gelernt && p.termin && tage_bis <= 1 && bereit && !geschrieben),
    };

    // Erst wiederholen, dann die erste offene Station. Danach steht offen, was man schon vorziehen darf.
    let wo = einheiten.iter().position(|e| !e.fertig && offen_in(e) > 0);
    let mut dran_vergeben = !offene.is_empty();
    for e in &mut einheiten {
        let gelesen = e.stationen.iter().any(|s| s.art == StationsArt::Lesen && s.stand == StationsStand::Geschafft);
        for s in e.stationen.iter_mut().filter(|s| s.stand != StationsStand::Geschafft) {
            if s.art == StationsArt::Aufgaben {
                if bereit && frei { s.stand = if dran_vergeben { StationsStand::Offen } else { StationsStand::Dran }; dran_vergeben = true; }
            } else if !dran_vergeben { s.stand = StationsStand::Dran; dran_vergeben = true; }
            else if s.art == StationsArt::Quiz && gelesen && offene.is_empty() { s.stand = StationsStand::Offen; }
        }
    }
    if !heutige.is_empty() && let Some(e) = wo.or(einheiten.len().checked_sub(1)).and_then(|i| einheiten.get_mut(i)) {
        let fertig = offene.is_empty();
        let fragen = if fertig { heutige } else { offene };
        e.stationen.insert(0, Station { einheit: e.nr, art: StationsArt::Heute, schritte: vec![], minuten: lernpfad::minuten(StationsArt::Heute, 0, fragen.len()), fragen, auffrischen: vec![], sterne: 0, stand: if fertig { StationsStand::Geschafft } else { StationsStand::Dran } });
    }

    let neue_themen = if p.wuensche.is_empty() || p.auto.is_some() { vec![] } else {
        themen_da(m, n)?.into_iter().filter(|t| !p.zettel.contains(&t.id) && p.wuensche.iter().any(|w| lernpfad::meint(w, &t.thema))).collect()
    };
    let probe = PfadProbe { bereit, geschrieben, frei, note: letzte.and_then(|b| bearbeitung(m, n, b).ok()).and_then(|b| b.note) };
    let kurz = PfadKurz { id: p.id, titel: p.titel, datum: p.datum, ziel: p.ziel, tage: tage_bis, fortschritt, heute_offen: heute_offen as u32, sterne, sterne_moeglich, einheiten: anzahl, einheiten_fertig: geschafft,
        auto: p.auto, termin: p.termin, bleibt: ((p.benutzt + BEHALTEN_TAGE * lernen::TAG - jetzt()) / lernen::TAG).max(if p.termin { tage_bis } else { 0 }).max(0) };
    Ok(Pfad { kurz, minuten: p.minuten, mindestens, einheiten, probe, zettel, kapitel: l.material.kapitel.iter().map(|k| k.1.id).collect(), wuensche: p.wuensche, neue_themen })
}

pub fn pfad_roh(m: &Mitte, n: &Nutzer, id: i64) -> R<PfadRoh> {
    m.db.eins(&format!("{PFAD} WHERE id = ? AND nutzer = ?"), [id, n.0.id], pfad_aus)?.ok_or_else(Fehler::fehlt)
}

// ── Schnittstelle ─────────────────────────────────────────────────────────

pub async fn pfade(State(m): State<Mitte>, n: Nutzer) -> R<Json<Vec<PfadKurz>>> {
    let roh = m.db.alle(&format!("{PFAD} WHERE nutzer = ? ORDER BY datum"), [n.0.id], pfad_aus)?;
    Ok(Json(roh.into_iter().map(|p| pfad_ganz(&m, &n, p).map(|p| p.kurz)).collect::<R<_>>()?))
}

/// Prüft die Angaben zu einem Lernpfad und liefert seinen Titel.
pub fn pfad_pruefen(titel: &str, datum: Option<NaiveDate>, ziel: u8) -> R<String> {
    if datum.is_some_and(|d| !(0..=365).contains(&(d - heute()).num_days())) { return Err(Fehler::eingabe("Das Datum darf nicht vorbei sein und höchstens ein Jahr entfernt.")); }
    if !(1..=4).contains(&ziel) { return Err(Fehler::eingabe("Wähle eine Zielnote von 1 bis 4.")); }
    let titel: String = titel.trim().chars().take(80).collect();
    Ok(if titel.is_empty() { "Klassenarbeit".into() } else { titel })
}

fn zahl_pruefen(anzahl: Option<u32>, minuten: u32) -> R<()> {
    if anzahl.is_some_and(|a| !(1..=lernpfad::HOECHSTENS_EINHEITEN).contains(&a)) { return Err(Fehler::eingabe(&format!("Wähle 1 bis {} Lerneinheiten.", lernpfad::HOECHSTENS_EINHEITEN))); }
    if !(5..=180).contains(&minuten) { return Err(Fehler::eingabe("Wähle 5 bis 180 Minuten am Tag.")); }
    Ok(())
}

/// Höchstens so viele Themen in einem Pfad.
const THEMEN: usize = 60;

/// Prüft, ob die Person mit all diesen Kapiteln lernen darf.
fn kapitel_pruefen(m: &Mitte, n: &Nutzer, ids: &[i64]) -> R<Material> {
    if ids.is_empty() || ids.len() > THEMEN { return Err(Fehler::eingabe(&format!("Wähle 1 bis {THEMEN} Themen aus."))); }
    let x = material(m, n, ids)?;
    if x.kapitel.len() < ids.iter().collect::<HashSet<_>>().len() { return Err(Fehler::eingabe("Zu einem Thema fehlt dir der Lernzettel oder das Quiz. Lade die Seite neu und wähle noch einmal.")); }
    Ok(x)
}

/// Rechnet einen Plan aus, ohne ihn anzulegen.
pub async fn entwurf(State(m): State<Mitte>, n: Nutzer, Json(f): Json<EntwurfFrage>) -> R<Json<PfadEntwurf>> {
    pfad_pruefen("", f.datum, f.ziel)?;
    zahl_pruefen(f.anzahl, f.minuten)?;
    let x = kapitel_pruefen(&m, &n, &f.kapitel)?;
    let schritte = lernpfad::schritte(&x.stoff(), f.ziel);
    let refs: Vec<_> = schritte.iter().map(|s| s.schritt).collect();
    let vorschlag = lernpfad::vorschlag(&schritte, f.minuten, f.datum.map(|d| (d - heute()).num_days()));
    let plan = lernpfad::plane(&refs, &[], &BTreeSet::new(), &BTreeSet::new(), f.anzahl.unwrap_or(vorschlag));
    let tage = lernpfad::tage(plan.len(), 0, heute(), f.datum);
    let wiederholen = lernpfad::minuten(StationsArt::Wiederholen, 0, lernpfad::FRAGEN_ZUM_WIEDERHOLEN) + lernpfad::minuten(StationsArt::Pruefen, 0, lernpfad::FRAGEN_ZUM_PRUEFEN);
    let einheiten = plan.iter().zip(x.namen(&plan)).zip(tage).map(|((e, (titel, ..)), tag)| {
        let eigene: Vec<&Schritt> = schritte.iter().filter(|s| e.schritte.contains(&s.schritt)).collect();
        EntwurfEinheit { titel, tag, minuten: if eigene.is_empty() { wiederholen } else { lernpfad::lernzeit(&eigene) } }
    }).collect();
    Ok(Json(PfadEntwurf { vorschlag, einheiten }))
}

pub async fn pfad_neu(State(m): State<Mitte>, n: Nutzer, Json(p): Json<NeuerPfad>) -> R<Json<i64>> {
    let titel = pfad_pruefen(&p.titel, p.datum, p.ziel)?;
    zahl_pruefen(p.anzahl, p.minuten)?;
    let wuensche: Vec<String> = p.wuensche.iter().map(|w| w.trim().chars().take(120).collect::<String>()).filter(|w| !w.is_empty()).take(20).collect();
    let mut ids = p.kapitel.clone();
    if p.zettel.len() > 40 { return Err(Fehler::eingabe("Wähle höchstens 40 Lernzettel aus.")); }
    for z in &p.zettel {
        let k = zettel_kurz(&m, &n, *z)?;
        if !k.lesen || !k.quiz { return Err(Fehler::eingabe(&format!("Für einen Lernpfad brauchst du Lernzettel und Quiz. Bei „{}“ ist nicht beides freigegeben.", k.titel))); }
        ids.extend(kapitel(&m, *z)?.into_iter().map(|k| k.id));
    }
    let mut schon = HashSet::new();
    ids.retain(|k| schon.insert(*k));
    let x = kapitel_pruefen(&m, &n, &ids)?;
    // Zu einem ganzen Lernzettel gibt es den Pfad schon: Er bekommt nur die neuen Angaben, der Lernstand bleibt.
    let ganzer = match &x.zettel[..] { [z] if wuensche.is_empty() && m.db.zahl("SELECT count(*) FROM zettel WHERE ganz = ?", [z.id])? as usize == ids.len() => Some(z.id), _ => None };
    // Jeder Pfad wird beim Öffnen der Übersicht neu berechnet; sehr viele hielten den Server für alle auf.
    if ganzer.is_none() && m.db.zahl("SELECT count(*) FROM pfade WHERE nutzer = ? AND auto IS NULL", [n.0.id])? >= 50 { return Err(Fehler::eingabe("Du hast schon 50 Lernpfade. Lösche zuerst einen alten.")); }
    lernen::benutzt(&m, n.0.id, &x.zettel.iter().map(|z| z.id).collect::<Vec<_>>())?;
    let id = match ganzer {
        Some(z) => { let id = lernen::auto_pfad(&m, n.0.id, z, &titel)?; lernen::setze_termin(&m, id, &titel, p.datum, p.ziel)?; id }
        None => m.db.neu("INSERT INTO pfade (nutzer, titel, datum, ziel, zettel, erstellt, benutzt, termin, wuensche) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![n.0.id, titel, p.datum.unwrap_or_else(lernen::ohne_termin).to_string(), p.ziel, als_json(&ids), jetzt(), jetzt(), p.datum.is_some(), als_json(&wuensche)])?,
    };
    m.db.tu("UPDATE pfade SET minuten = ? WHERE id = ?", params![p.minuten, id])?;
    umplanen(&m, &n, id, p.anzahl)?;
    Ok(Json(id))
}

/// Teilt den Stoff neu ein, ohne Angabe wie von der App vorgeschlagen.
fn umplanen(m: &Mitte, n: &Nutzer, id: i64, anzahl: Option<u32>) -> R<()> {
    let p = pfad_roh(m, n, id)?;
    let l = Lage::lade(m, n, &p)?;
    if l.refs.is_empty() { return Ok(()); }
    l.plane(m, &p, anzahl.unwrap_or_else(|| lernpfad::vorschlag(&l.schritte, p.minuten, p.termin.then(|| (p.datum - heute()).num_days()))))?;
    Ok(())
}

/// Der Lernpfad des Admins zu einem gerade fertigen Lernzettel, mit den Wünschen aus dem Formular.
pub fn mit_wunsch(m: &Mitte, admin: i64, zettel: i64, w: &PfadWunsch) -> R<()> {
    lernen::benutzt(m, admin, &[zettel])?;
    let id = lernen::auto_pfad(m, admin, zettel, &w.titel)?;
    // Kamen Kapitel erst beim zweiten Versuch dazu, steht der Rest schon da.
    if m.db.zahl("SELECT termin OR plan != '[]' FROM pfade WHERE id = ?", [id])? != 0 { return Ok(()); }
    lernen::setze_termin(m, id, &w.titel, w.datum, w.ziel)?;
    m.db.tu("UPDATE pfade SET minuten = ? WHERE id = ?", params![w.minuten, id])?;
    umplanen(m, &Nutzer(Ich { id: admin, name: String::new(), admin: true }), id, w.anzahl)
}

pub fn wunsch_pruefen(w: &mut PfadWunsch) -> R<()> {
    w.titel = pfad_pruefen(&w.titel, w.datum, w.ziel)?;
    zahl_pruefen(w.anzahl, w.minuten)
}

pub async fn pfad_eins(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Pfad>> {
    let p = pfad_ganz(&m, &n, pfad_roh(&m, &n, id)?)?;
    pfad_benutzt(&m, &n, &p)?;
    Ok(Json(p))
}

/// Mit dem Pfad wird gelernt: Er und alles zu seinen Lernzetteln bleibt weitere zehn Tage.
fn pfad_benutzt(m: &Mitte, n: &Nutzer, p: &Pfad) -> R<()> {
    m.db.tu("UPDATE pfade SET benutzt = ? WHERE id = ?", [jetzt(), p.kurz.id])?;
    lernen::benutzt(m, n.0.id, &p.zettel.iter().map(|z| z.id).collect::<Vec<_>>())
}

/// Termin, Zielnote, Zahl der Einheiten oder Themen ändern. Geschaffte und begonnene Einheiten bleiben.
pub async fn pfad_aendern(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(a): Json<PfadAenderung>) -> Leer {
    let p = pfad_roh(&m, &n, id)?;
    // Eine Prüfung, die schon war, darf beim Ändern anderer Angaben stehen bleiben.
    let gleich = p.termin && a.datum == Some(p.datum);
    pfad_pruefen(&p.titel, a.datum.filter(|_| !gleich), a.ziel)?;
    zahl_pruefen(a.anzahl, a.minuten.unwrap_or(p.minuten))?;
    if let Some(k) = &a.kapitel {
        if p.auto.is_some() { return Err(Fehler::eingabe("Dieser Lernpfad gehört fest zu seinem Lernzettel. Plane für mehrere Themen einen neuen.")); }
        kapitel_pruefen(&m, &n, k)?;
        let mut schon = HashSet::new();
        let k: Vec<i64> = k.iter().copied().filter(|x| schon.insert(*x)).collect();
        m.db.tu("UPDATE pfade SET zettel = ? WHERE id = ?", params![als_json(&k), id])?;
    }
    if !gleich || a.ziel != p.ziel { lernen::setze_termin(&m, id, &p.titel, a.datum, a.ziel)?; }
    if let Some(x) = a.minuten { m.db.tu("UPDATE pfade SET minuten = ? WHERE id = ?", params![x, id])?; }
    if a.anzahl.is_some() { umplanen(&m, &n, id, a.anzahl)?; }
    OK
}

pub async fn pfad_weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> Leer {
    // Der Pfad eines Lernzettels käme sonst beim nächsten Öffnen von selbst wieder.
    match pfad_roh(&m, &n, id)?.auto { Some(z) => lernen::raeume(&m, n.0.id, z)?, None => { m.db.tu("DELETE FROM pfade WHERE id = ? AND nutzer = ?", [id, n.0.id])?; } }
    OK
}

/// Die normale geht vor; nur wenn es keine gibt, die schwere.
fn neueste_arbeit(m: &Mitte, n: &Nutzer, zettel: i64) -> R<Option<i64>> {
    Ok(m.db.eins(&format!("SELECT p.id FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel WHERE z.id = ?2 AND p.gesamt AND p.pfad IS NULL AND {} ORDER BY p.schwer, p.id DESC LIMIT 1", api::probe_sichtbar("p")), [n.0.id, zettel], |r| r.get(0))?)
}

/// Öffnet die Probearbeit des Pfads. Bei mehreren Lernzetteln entsteht sie aus deren Aufgaben, ohne KI.
pub async fn pfad_probe(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Bearbeitung>> {
    let p = pfad_ganz(&m, &n, pfad_roh(&m, &n, id)?)?;
    if !p.probe.bereit { return Err(Fehler(StatusCode::CONFLICT, "Die Probearbeit wird noch geschrieben.".into())); }
    if !p.probe.frei { return Err(Fehler(StatusCode::CONFLICT, "Die Probearbeit ist noch gesperrt.".into())); }
    let mut quellen = vec![];
    for z in &p.zettel { quellen.extend(neueste_arbeit(&m, &n, z.id)?); }
    if let [eine] = quellen[..] { return beginne(&m, &n, eine); }
    let da = m.db.eins(&format!("SELECT p.id FROM probearbeiten p JOIN lernzettel z ON z.id = p.zettel WHERE p.pfad = ?2 AND {} ORDER BY p.id DESC LIMIT 1", api::arbeit_sichtbar()), [n.0.id, id], |r| r.get(0))?;
    let arbeit = match da {
        Some(a) => a,
        None => {
            let mut arbeiten = vec![];
            for q in &quellen { arbeiten.extend(m.db.eins("SELECT aufgaben FROM probearbeiten WHERE id = ?", [q], |r| r.get::<_, String>(0))?.map(|a| aus_json::<Vec<Aufgabe>>(&a))); }
            let aufgaben = ganze_arbeit(arbeiten);
            m.db.neu("INSERT INTO probearbeiten (zettel, titel, schwer, minuten, aufgaben, gesamt, pfad, quellen) VALUES (?, ?, 0, ?, ?, 1, ?, ?)", params![p.zettel[0].id, p.kurz.titel, minuten(&aufgaben), als_json(&aufgaben), id, als_json(&quellen)])?
        }
    };
    beginne(&m, &n, arbeit)
}

/// Schließt eine Station ab, wenn sie offen ist und ihre Fragen sitzen. Antwort: 0 heißt noch nicht geschafft, sonst die Sterne (ohne Sterne: 1).
/// Geschaffte Stationen lassen sich wiederholen; der beste Versuch zählt.
pub async fn station(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>, Json(e): Json<StationsErgebnis>) -> R<Json<u8>> {
    let p = pfad_ganz(&m, &n, pfad_roh(&m, &n, id)?)?;
    let s = p.einheiten.iter().flat_map(|x| &x.stationen).find(|s| s.einheit == e.einheit && s.art == e.art).ok_or_else(Fehler::fehlt)?;
    if s.stand == StationsStand::Gesperrt { return Err(Fehler(StatusCode::CONFLICT, "Diese Station ist noch gesperrt.".into())); }
    // Die Wiederholung von heute ergibt sich aus den Karten, die Probearbeit aus der Abgabe.
    match e.art { StationsArt::Heute => return Ok(Json(u8::from(s.stand == StationsStand::Geschafft))), StationsArt::Aufgaben => return Err(Fehler::eingabe("Gib die Probearbeit ab, dann ist die Station geschafft.")), _ => {} }
    let eigene = s.fragen.len() as u32;
    let dazu = if e.art == StationsArt::Quiz { lernpfad::AUFFRISCHEN as u32 } else { 0 };
    if e.richtig > e.gesamt || !(eigene..=eigene + dazu).contains(&e.gesamt) { return Err(Fehler::eingabe("Ungültiges Ergebnis.")); }
    let k = api::karten(&m, n.0.id)?;
    let heute_geuebt = |f: &FrageRef| k.get(f).is_some_and(|k| k.zuletzt == Some(heute()));
    let heute_gekonnt = |f: &FrageRef| k.get(f).is_some_and(|k| k.fach > 0 && k.zuletzt == Some(heute()));
    let sterne = match e.art {
        StationsArt::Lesen => 1,
        StationsArt::Karten => u8::from(s.fragen.iter().all(heute_geuebt)),
        StationsArt::Quiz => if s.fragen.iter().all(heute_gekonnt) { lernpfad::sterne(e.richtig, e.gesamt) } else { 0 },
        // Welche Fragen dran sind, hängt vom Stand der Karten ab und ändert sich beim Üben. Es zählt, dass genug davon heute sitzen.
        _ => {
            let gekonnt = k.keys().filter(|f| p.kapitel.contains(&f.zettel)).filter(|f| heute_gekonnt(f)).count() as u32;
            match (gekonnt >= e.gesamt, e.art) { (false, _) => 0, (_, StationsArt::Pruefen) => lernpfad::sterne(e.richtig, e.gesamt), _ => 1 }
        }
    };
    if sterne == 0 { return Ok(Json(0)); }
    let wert = if e.art.mit_sternen() { sterne } else { 0 };
    // Wer Geschafftes wiederholt, verschiebt damit nicht den Tag, an dem es fertig war.
    let am = if s.stand == StationsStand::Geschafft { String::new() } else { heute().to_string() };
    m.db.tu("INSERT INTO stationen (pfad, einheit, art, sterne, am) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET sterne = max(sterne, excluded.sterne)", params![id, e.einheit, e.art.kuerzel(), wert, am])?;
    let ohne_quiz = !p.einheiten.iter().any(|x| x.nr == e.einheit && x.stationen.iter().any(|s| s.art == StationsArt::Quiz));
    if e.art == StationsArt::Quiz || e.art == StationsArt::Lesen && ohne_quiz {
        for r in &s.schritte { m.db.tu("INSERT INTO gelesen (pfad, zettel, schritt, sterne) VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET sterne = max(sterne, excluded.sterne)", params![id, r.zettel, r.schritt, wert])?; }
    }
    Ok(Json(sterne))
}

// ── Themen aus Fotos ──────────────────────────────────────────────────────

/// So viele Seiten liest die App je Person und Tag, um Themen zu finden.
const SEITEN_JE_TAG: usize = 20;

/// Ein Foto vom Lernstoff: Der eigene KI-Rechner sucht die Themen heraus. Danach ist es weg.
pub async fn seite_lesen(State(m): State<Mitte>, n: Nutzer, bild: Bytes) -> R<Json<i64>> {
    api::ist_jpeg(&bild)?;
    if !n.0.admin && m.zaehler.nimm(n.0.id, "themen", &[(lernen::TAG, SEITEN_JE_TAG)]).is_err() { return Err(Fehler(StatusCode::TOO_MANY_REQUESTS, format!("Du hast heute schon {SEITEN_JE_TAG} Seiten eingelesen. Tippe die Themen ein."))); }
    // Erst das Foto, dann der wartende Auftrag, damit er es sicher vorfindet.
    let id = m.db.neu("INSERT INTO auftraege (art, status, ziel, erstellt) VALUES ('themen', 'neu', ?, ?)", [n.0.id, jetzt()])?;
    tokio::fs::write(m.fotos().join(format!("t{id}.jpg")), &bild).await.map_err(|_| Fehler::intern("Foto speichern"))?;
    m.db.tu("UPDATE auftraege SET status = 'wartet' WHERE id = ?", [id])?;
    m.neues.notify_one();
    Ok(Json(id))
}

/// None, solange die KI noch liest. Ist ihr Rechner aus, gibt es sofort Bescheid.
pub async fn seite_stand(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> R<Json<Option<Vec<String>>>> {
    let (status, fehler, ergebnis, meldung) = m.db.eins("SELECT status, coalesce(fehler, ''), coalesce(ergebnis, '[]'), fortschritt FROM auftraege WHERE id = ? AND art = 'themen' AND ziel = ?", [id, n.0.id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?.ok_or_else(Fehler::fehlt)?;
    match status.as_str() {
        "fertig" => Ok(Json(Some(aus_json(&ergebnis)))),
        "fehler" => Err(Fehler::eingabe(&fehler)),
        "wartet" if !meldung.is_empty() => Err(Fehler(StatusCode::SERVICE_UNAVAILABLE, "Der KI-Rechner ist gerade aus. Tippe die Themen ein.".into())),
        _ => Ok(Json(None)),
    }
}

/// Niemand wartet mehr darauf: Auftrag und Foto löschen.
pub async fn seite_weg(State(m): State<Mitte>, n: Nutzer, Path(id): Path<i64>) -> Leer {
    if m.db.tu("DELETE FROM auftraege WHERE id = ? AND art = 'themen' AND ziel = ?", [id, n.0.id])? > 0 { let _ = std::fs::remove_file(m.fotos().join(format!("t{id}.jpg"))); }
    OK
}
