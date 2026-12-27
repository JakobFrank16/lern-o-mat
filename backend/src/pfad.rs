//! Lernpfad: Planen, Stationen, Fortschritt. Was in einer Station passiert, steht in `durchgang`. Gerechnet wird in `gemeinsam::lernpfad`, hier stehen Speicher und Rechte.
use crate::api::{self, kapitel, zettel_kurz};
use crate::arbeit::{bearbeitung, oeffne};
use crate::auth::Nutzer;
use crate::db::{als_json, aus_json, heute, jetzt};
use crate::{Fehler, Mitte, R, durchgang, lernen, termine};
use axum::Json;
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
    id: i64, titel: String, datum: NaiveDate, pub ziel: u8, zettel: Vec<i64>, erstellt: i64, auto: Option<i64>, termin: bool, benutzt: i64,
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
pub struct Material { zettel: Vec<ZettelKurz>, pub kapitel: Vec<(i64, Kapitel)> }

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
pub struct Fortgang {
    pub material: Material,
    stoff: Vec<Stoff>,
    pub schritte: Vec<Schritt>,
    refs: Vec<SchrittRef>,
    /// Gelernte Schritte mit ihren Sternen.
    gelesen: BTreeMap<SchrittRef, u8>,
    /// Geschaffte Stationen mit ihren Sternen.
    fertig: BTreeMap<(u32, StationsArt), u8>,
    /// Einheiten, in denen schon etwas geschafft ist, mit dem letzten Tag. Dazu zählen auch die früheren Stationen „lesen“, „karten“, „quiz“ und „wiederholen“.
    bearbeitet: BTreeMap<u32, Option<NaiveDate>>,
    /// Angefangene Durchgänge.
    laufend: BTreeMap<(u32, StationsArt), Durchgang>,
}

impl Fortgang {
    pub fn lade(m: &Mitte, n: &Nutzer, p: &PfadRoh) -> R<Self> {
        let material = material(m, n, &p.zettel)?;
        let stoff = material.stoff();
        let schritte = lernpfad::schritte(&stoff, p.ziel);
        let refs = schritte.iter().map(|s| s.schritt).collect();
        let gelesen = m.db.alle("SELECT zettel, schritt, sterne FROM gelesen WHERE pfad = ?", [p.id], |r| Ok((SchrittRef { zettel: r.get(0)?, schritt: r.get(1)? }, r.get(2)?)))?.into_iter().collect();
        let zeilen: Vec<(u32, String, u8, Option<NaiveDate>)> = m.db.alle("SELECT einheit, art, sterne, am FROM stationen WHERE pfad = ?", [p.id], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, u8>(2)?, r.get::<_, String>(3)?.parse().ok())))?;
        let mut bearbeitet = BTreeMap::<u32, Option<NaiveDate>>::new();
        for (e, _, _, am) in &zeilen { let x = bearbeitet.entry(*e).or_default(); *x = (*x).max(*am); }
        let fertig = zeilen.into_iter().filter_map(|(e, a, s, _)| Some(((e, StationsArt::aus(&a)?), s))).collect();
        let tag = heute().to_string();
        let laufend = durchgang::angefangen(m, p.id)?.into_iter().filter(|x| x.3.erledigt() > 0 && (x.1 != StationsArt::Heute || x.2 == tag)).map(|(e, a, _, d)| ((e, a), d)).collect();
        Ok(Self { material, stoff, schritte, refs, gelesen, fertig, bearbeitet, laufend })
    }
    fn begonnen(&self) -> BTreeSet<u32> { self.bearbeitet.keys().copied().chain(self.laufend.keys().map(|k| k.0)).filter(|e| *e > 0).collect() }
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
    let l = Fortgang::lade(m, n, &p)?;
    let plan = l.plan(m, &p)?;
    let mindestens = l.mindestens(&plan);
    // Trägt ein, was in einer Station drankommt und wie weit sie ist. Wurde die Einheit inzwischen anders eingeteilt, zählt ein angefangener Durchgang nicht.
    let stoff = durchgang::stoff(m, &l.material)?;
    let mit_stand = |mut s: Station| {
        let platz = if s.art == StationsArt::Heute { 0 } else { s.einheit };
        match l.laufend.get(&(platz, s.art)).filter(|d| d.schritte() == s.schritte) {
            Some(d) => (s.aufgaben, s.erledigt, s.teile, s.gelernt) = (d.aufgaben(), d.geschafft(), d.stuecke.len() as u32, d.gelernt()),
            None => s.aufgaben = durchgang::stuecke(&s, &l.schritte, &stoff, p.ziel, &mut Wuerfel(0)).iter().filter(|x| x.uebung.is_some()).count() as u32,
        }
        let lesen = s.schritte.iter().filter_map(|r| l.schritte.iter().find(|x| x.schritt == *r)).map(|x| x.lesen).sum();
        s.minuten = lernpfad::minuten(s.art, lesen, s.aufgaben as usize);
        s
    };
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
    let mut einheiten: Vec<PfadEinheit> = plan.iter().zip(namen).map(|(e, (titel, themen, faecher))| {
        let eigene: Vec<&Schritt> = e.schritte.iter().filter_map(|r| l.schritte.iter().find(|s| s.schritt == *r)).collect();
        let je: Vec<&[FrageRef]> = eigene.iter().map(|s| &s.fragen[..]).collect();
        let alte = |k, zahl| lernpfad::auffrischen(&frueher, k, &stand.karten, tag, zahl);
        let art = lernpfad::station(e, frueher.iter().any(|f| !f.1.is_empty()));
        let gelernt = !e.schritte.is_empty() && e.schritte.iter().all(|s| stand.gelesen.contains(s));
        let schnitt = || { let s: Vec<u32> = e.schritte.iter().filter_map(|s| l.gelesen.get(s)).map(|s| u32::from(*s)).collect(); ((s.iter().sum::<u32>() + s.len() as u32 / 2) / (s.len() as u32).max(1)) as u8 };
        let stationen: Vec<Station> = art.iter().map(|art| {
            let (fragen, auffrischen) = match art {
                StationsArt::Lernen => (lernpfad::reihum(&je, lernpfad::UEBUNGEN), alte(e.schritte[0].zettel, lernpfad::AUFFRISCHEN)),
                _ => (alte(0, lernpfad::FRAGEN_ZUM_PRUEFEN), vec![]),
            };
            let sterne = l.fertig.get(&(e.nr, *art)).copied();
            let geschafft = gelernt || e.schritte.is_empty() && sterne.is_some();
            let s = Station {
                einheit: e.nr, art: *art, schritte: e.schritte.clone(), minuten: 0, aufgaben: 0, erledigt: 0, teile: 0, gelernt: vec![],
                fragen, auffrischen, sterne: if geschafft { sterne.unwrap_or_else(schnitt) } else { 0 }, stand: if geschafft { StationsStand::Geschafft } else { StationsStand::Gesperrt },
            };
            mit_stand(s)
        }).collect();
        let fertig = stationen.iter().all(|s| s.stand == StationsStand::Geschafft);
        frueher.extend(eigene.iter().map(|s| (s.schritt, s.fragen.clone())));
        PfadEinheit { nr: e.nr, titel, faecher, themen, tag: l.bearbeitet.get(&e.nr).copied().flatten().filter(|_| fertig), fertig, stationen }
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
            stationen.push(mit_stand(Station { einheit: 0, art: StationsArt::Pruefen, schritte: vec![], minuten: 0, aufgaben: 0, erledigt: 0, teile: 0, gelernt: vec![], fragen, auffrischen: vec![], sterne: l.fertig.get(&(0, StationsArt::Pruefen)).copied().unwrap_or(0), stand: if geprueft { StationsStand::Geschafft } else { StationsStand::Gesperrt } }));
        }
        stationen.push(Station { einheit: 0, art: StationsArt::Aufgaben, schritte: vec![], fragen: vec![], auffrischen: vec![], minuten: if dauer > 0 { dauer as u32 } else { 45 }, aufgaben: 0, erledigt: 0, teile: 0, gelernt: vec![], sterne: 0, stand: if geschrieben { StationsStand::Geschafft } else { StationsStand::Gesperrt } });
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

    // Erst wiederholen, dann die erste offene Station. Nur die Probearbeit darf man vorziehen.
    let wo = einheiten.iter().position(|e| !e.fertig && offen_in(e) > 0);
    let mut dran_vergeben = !offene.is_empty();
    for s in einheiten.iter_mut().flat_map(|e| &mut e.stationen).filter(|s| s.stand != StationsStand::Geschafft) {
        if s.art == StationsArt::Aufgaben {
            if bereit && frei { s.stand = if dran_vergeben { StationsStand::Offen } else { StationsStand::Dran }; dran_vergeben = true; }
        } else if !dran_vergeben { s.stand = StationsStand::Dran; dran_vergeben = true; }
    }
    if !heutige.is_empty() && let Some(e) = wo.or(einheiten.len().checked_sub(1)).and_then(|i| einheiten.get_mut(i)) {
        let fertig = offene.is_empty();
        let fragen = if fertig { heutige } else { offene };
        e.stationen.insert(0, mit_stand(Station { einheit: e.nr, art: StationsArt::Heute, schritte: vec![], minuten: 0, aufgaben: 0, erledigt: 0, teile: 0, gelernt: vec![], fragen, auffrischen: vec![], sterne: 0, stand: if fertig { StationsStand::Geschafft } else { StationsStand::Dran } }));
    }

    let neue_themen = if p.wuensche.is_empty() || p.auto.is_some() { vec![] } else {
        themen_da(m, n)?.into_iter().filter(|t| !p.zettel.contains(&t.id) && p.wuensche.iter().any(|w| lernpfad::meint(w, &t.thema))).collect()
    };
    let probe = PfadProbe { bereit, geschrieben, frei, note: letzte.and_then(|b| bearbeitung(m, n, b).ok()).and_then(|b| b.note) };
    let kurz = PfadKurz { id: p.id, titel: p.titel, datum: p.datum, ziel: p.ziel, tage: tage_bis, fortschritt, heute_offen: heute_offen as u32, sterne, sterne_moeglich, einheiten: anzahl, einheiten_fertig: geschafft,
        auto: p.auto, termin: p.termin, bleibt: ((p.benutzt + BEHALTEN_TAGE * lernen::TAG - jetzt()) / lernen::TAG).max(if p.termin { tage_bis } else { 0 }).max(0) };
    let rat = crate::stand::rat_im_pfad(m, n, p.id, &l.material.kapitel.iter().map(|(z, k)| (*z, k.id, k.thema.clone())).collect::<Vec<_>>())?;
    Ok(Pfad { rat, kurz, minuten: p.minuten, mindestens, einheiten, probe, zettel, kapitel: l.material.kapitel.iter().map(|k| k.1.id).collect(), wuensche: p.wuensche, neue_themen })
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
    let wiederholen = lernpfad::minuten(StationsArt::Pruefen, 0, lernpfad::FRAGEN_ZUM_PRUEFEN);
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
    // Zu einem ganzen Lernzettel gibt es je Person nur einen Pfad: Ein vorhandener bekommt die neuen Angaben, der Lernstand bleibt.
    let ganzer = match &x.zettel[..] { [z] if wuensche.is_empty() && m.db.zahl("SELECT count(*) FROM zettel WHERE ganz = ?", [z.id])? as usize == ids.len() => Some(z.id), _ => None };
    // Jeder Pfad wird beim Öffnen der Übersicht neu berechnet; sehr viele hielten den Server für alle auf.
    if ganzer.is_none() && m.db.zahl("SELECT count(*) FROM pfade WHERE nutzer = ? AND auto IS NULL", [n.0.id])? >= 50 { return Err(Fehler::eingabe("Du hast schon 50 Lernpfade. Lösche zuerst einen alten.")); }
    lernen::benutzt(&m, n.0.id, &x.zettel.iter().map(|z| z.id).collect::<Vec<_>>())?;
    let id = match ganzer {
        Some(z) => { let id = lernen::auto_pfad(&m, n.0.id, z, &titel)?; lernen::setze_termin(&m, id, &titel, p.datum, p.ziel)?; id }
        None => m.db.neu("INSERT INTO pfade (nutzer, titel, datum, ziel, zettel, erstellt, benutzt, termin, wuensche) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![n.0.id, titel, p.datum.unwrap_or_else(lernen::ohne_termin).to_string(), p.ziel, als_json(&ids), jetzt(), jetzt(), p.datum.is_some(), als_json(&wuensche)])?,
    };
    termine::gleiche_ab(&m, id)?;
    m.db.tu("UPDATE pfade SET minuten = ? WHERE id = ?", params![p.minuten, id])?;
    umplanen(&m, &n, id, p.anzahl)?;
    Ok(Json(id))
}

/// Teilt den Stoff neu ein, ohne Angabe wie von der App vorgeschlagen.
fn umplanen(m: &Mitte, n: &Nutzer, id: i64, anzahl: Option<u32>) -> R<()> {
    let p = pfad_roh(m, n, id)?;
    let l = Fortgang::lade(m, n, &p)?;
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
    pfad_roh(&m, &n, id)?;
    termine::ohne_pfad(&m, id)?;
    m.db.tu("DELETE FROM pfade WHERE id = ? AND nutzer = ?", [id, n.0.id])?;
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
    if let [eine] = quellen[..] { return oeffne(&m, &n, eine); }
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
    oeffne(&m, &n, arbeit)
}
