//! Lernpfad: verteilt Erklärschritte und Fragen auf die Tage bis zur Arbeit. Rechnet ohne KI.
//!
//! Jeden Tag entsteht beim ersten Öffnen eine Etappe aus dem, was noch offen ist. Verpasstes und
//! falsch Beantwortetes ist weiterhin offen und wird dadurch von selbst neu verteilt.
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Eine Frage, eindeutig über Zettel hinweg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FrageRef {
    pub zettel: i64,
    pub frage: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SchrittRef {
    pub zettel: i64,
    pub schritt: u32,
}

/// Was ein Zettel zum Pfad beiträgt.
#[derive(Clone, Debug)]
pub struct Stoff {
    pub zettel: i64,
    /// Kapitel mit gleicher Nummer teilen sich eine Probearbeit.
    pub ganz: i64,
    pub schritte: u32,
    /// (Frage, Stufe, Erklärschritt)
    pub fragen: Vec<(u32, u8, u32)>,
}

/// Karteikasten: Fach 0 = neu oder zuletzt falsch, jedes „richtig“ rückt eins weiter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kartenstand {
    pub fach: u8,
    pub zuletzt: Option<NaiveDate>,
}

pub const HOECHSTES_FACH: u8 = 4;

impl Kartenstand {
    pub fn nach_antwort(self, richtig: bool, heute: NaiveDate) -> Self {
        // Am selben Tag rückt eine Karte nur einmal vor, sonst wäre Auswendiglernen am Stück genug.
        let schon_heute = self.zuletzt == Some(heute) && self.fach > 0;
        let fach = match (richtig, schon_heute) {
            (false, _) => 0,
            (true, true) => self.fach,
            (true, false) => (self.fach + 1).min(HOECHSTES_FACH),
        };
        Self { fach, zuletzt: Some(heute) }
    }

    /// Selbst eingeschätzt: 1 nochmal, 2 schwer (bleibt stehen), 3 gut, 4 einfach (rückt zwei vor).
    pub fn nach_bewertung(self, bewertung: u8, heute: NaiveDate) -> Self {
        let mut neu = self.nach_antwort(bewertung > 1, heute);
        if bewertung == 2 { neu.fach = self.fach.max(1); }
        if bewertung == 4 && neu.fach > self.fach { neu.fach = (neu.fach + 1).min(HOECHSTES_FACH); }
        neu
    }

    pub fn faellig(self, heute: NaiveDate) -> bool {
        let pause = [1, 1, 2, 4, 7][self.fach.min(HOECHSTES_FACH) as usize];
        self.zuletzt.is_none_or(|z| z + Days::new(pause) <= heute)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Etappe {
    pub lesen: Vec<SchrittRef>,
    pub fragen: Vec<FrageRef>,
    /// Probearbeiten, die heute dran sind (siehe `Stoff::ganz`).
    pub probearbeiten: Vec<i64>,
}

impl Etappe {
    pub fn leer(&self) -> bool {
        self.lesen.is_empty() && self.fragen.is_empty() && self.probearbeiten.is_empty()
    }
    pub fn umfang(&self) -> usize {
        self.lesen.len() + self.fragen.len() + self.probearbeiten.len()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub gelesen: BTreeSet<SchrittRef>,
    pub karten: BTreeMap<FrageRef, Kartenstand>,
    pub probearbeiten: BTreeSet<i64>,
}

/// Höchste Stufe, die zur Zielnote gehört, nötiges Kartenfach und Wiederholungen je Tag.
fn anspruch(ziel: u8) -> (u8, u8, usize) {
    match ziel {
        0 | 1 => (3, 3, 18),
        2 => (3, 2, 14),
        3 => (2, 2, 10),
        _ => (1, 2, 8),
    }
}

/// Fragen des Zettels, die zum Ziel gehören, den Schritten zugeordnet.
pub fn einheiten(stoff: &[Stoff], ziel: u8) -> Vec<(SchrittRef, Vec<FrageRef>)> {
    let (stufe, _, _) = anspruch(ziel);
    let mut aus = vec![];
    for s in stoff {
        let mut fragen: Vec<_> = s.fragen.iter().filter(|f| f.1 <= stufe).collect();
        fragen.sort_by_key(|f| (f.1, f.0));
        for n in 0..s.schritte.max(1) {
            let teil = fragen.iter().filter(|f| f.2 == n);
            aus.push((SchrittRef { zettel: s.zettel, schritt: n }, teil.map(|f| FrageRef { zettel: s.zettel, frage: f.0 }).collect()));
        }
    }
    aus
}

/// Etappe für `heute`. Leer am Tag der Arbeit und danach.
pub fn etappe(stoff: &[Stoff], stand: &Stand, ziel: u8, heute: NaiveDate, arbeit: NaiveDate) -> Etappe {
    let tage = (arbeit - heute).num_days();
    if tage <= 0 || stoff.is_empty() {
        return Etappe::default();
    }
    let (_, soll, je_tag) = anspruch(ziel);
    let alle = einheiten(stoff, ziel);
    let offen: Vec<_> = alle.iter().filter(|e| !stand.gelesen.contains(&e.0)).collect();
    // Die letzten Tage gehören Wiederholung und Probearbeit, wenn genug Zeit bleibt.
    let puffer = match tage { 1..=2 => 0, 3..=7 => 1, _ => 2 };
    let lerntage = (tage - puffer).max(1) as usize;
    let neu: Vec<_> = offen.iter().take(offen.len().div_ceil(lerntage)).collect();

    let mut e = Etappe { lesen: neu.iter().map(|x| x.0).collect(), ..Default::default() };
    // Wiederholen: schon gelernter Stoff, Schwieriges und lange nicht Geübtes zuerst.
    let mut wieder: Vec<_> = alle.iter()
        .filter(|x| stand.gelesen.contains(&x.0))
        .flat_map(|x| &x.1)
        .map(|f| (stand.karten.get(f).copied().unwrap_or_default(), *f))
        .filter(|(k, _)| k.faellig(heute) && (k.fach < soll || tage <= puffer))
        .collect();
    wieder.sort_by_key(|(k, f)| (k.fach, k.zuletzt, *f));
    // Liegt mehr an, als bis zur Arbeit in das Tagesmaß passt, wird das Maß größer.
    let menge = je_tag.max(wieder.len().div_ceil(tage as usize));
    e.fragen = wieder.into_iter().take(menge).map(|x| x.1).collect();
    e.fragen.extend(neu.iter().flat_map(|x| x.1.iter().copied()));
    e.fragen.dedup();

    if tage <= puffer.max(1) || (offen.is_empty() && tage <= puffer + 1) {
        let mut offene: Vec<_> = stoff.iter().map(|s| s.ganz).filter(|z| !stand.probearbeiten.contains(z)).collect();
        offene.dedup();
        e.probearbeiten = offene.iter().copied().take(offene.len().div_ceil(tage as usize)).collect();
    }
    e
}

/// Fragen der Etappe zu schon gelerntem Stoff. Sie kommen vor allem Neuen dran.
pub fn wiederholung(stoff: &[Stoff], e: &Etappe, ziel: u8) -> Vec<FrageRef> {
    let neu: BTreeSet<_> = einheiten(stoff, ziel).into_iter().filter(|x| e.lesen.contains(&x.0)).flat_map(|x| x.1).collect();
    e.fragen.iter().copied().filter(|f| !neu.contains(f)).collect()
}

/// Station geschafft? Zwei Drittel beim ersten Versuch richtig; alles andere muss danach noch richtig beantwortet sein.
pub fn verstanden(richtig: u32, gesamt: u32) -> bool { richtig * 3 >= gesamt * 2 }

/// Sterne für eine Station nach dem ersten Versuch; 0 heißt: noch nicht geschafft.
pub fn sterne(richtig: u32, gesamt: u32) -> u8 {
    if !verstanden(richtig, gesamt) { 0 } else if richtig >= gesamt { 3 } else if richtig * 5 >= gesamt * 4 { 2 } else { 1 }
}

/// Fragen aus früheren Stationen zum Festigen: je Station eine, was am schlechtesten sitzt und am längsten her ist, zuerst.
/// Andere Kapitel gehen vor, damit sich die Themen mischen.
pub fn auffrischen(frueher: &[(SchrittRef, Vec<FrageRef>)], kapitel: i64, karten: &BTreeMap<FrageRef, Kartenstand>, heute: NaiveDate, hoechstens: usize) -> Vec<FrageRef> {
    let wert = |f: &FrageRef| { let k = karten.get(f).copied().unwrap_or_default(); (k.zuletzt == Some(heute) && k.fach > 0, k.fach, k.zuletzt, *f) };
    let mut runden: Vec<_> = frueher.iter().flat_map(|(s, fragen)| {
        let mut f: Vec<_> = fragen.iter().map(wert).collect();
        f.sort();
        f.into_iter().enumerate().map(move |(runde, w)| (runde, s.zettel == kapitel, w))
    }).collect();
    runden.sort();
    runden.into_iter().take(hoechstens).map(|x| x.2.3).collect()
}

/// Stand, nachdem eine Etappe ganz und richtig bearbeitet wurde.
fn erledigt(mut stand: Stand, e: &Etappe, tag: NaiveDate) -> Stand {
    stand.gelesen.extend(&e.lesen);
    stand.probearbeiten.extend(&e.probearbeiten);
    for f in &e.fragen {
        let k = stand.karten.entry(*f).or_default();
        *k = k.nach_antwort(true, tag);
    }
    stand
}

/// Vorschau: alle Tage von `heute` bis zur Arbeit, wenn alles klappt. `heutige` ist die schon festgelegte Etappe.
pub fn vorschau(stoff: &[Stoff], stand: &Stand, ziel: u8, heute: NaiveDate, arbeit: NaiveDate, heutige: Option<&Etappe>) -> Vec<(NaiveDate, Etappe)> {
    let (mut stand, mut tag, mut aus) = (stand.clone(), heute, vec![]);
    while tag < arbeit && aus.len() < 366 {
        let e = match heutige { Some(h) if tag == heute => h.clone(), _ => etappe(stoff, &stand, ziel, tag, arbeit) };
        stand = erledigt(stand, &e, tag);
        aus.push((tag, e));
        tag = tag + Days::new(1);
    }
    aus
}

/// Anteil 0 bis 100: gelesene Schritte und Karten im nötigen Fach.
pub fn fortschritt(stoff: &[Stoff], stand: &Stand, ziel: u8) -> u8 {
    let (_, soll, _) = anspruch(ziel);
    let alle = einheiten(stoff, ziel);
    let (mut hat, mut von) = (0.0, 0.0);
    for (s, fragen) in &alle {
        von += 1.0;
        hat += f64::from(stand.gelesen.contains(s));
        for f in fragen {
            von += 1.0;
            hat += f64::from(stand.karten.get(f).map_or(0, |k| k.fach).min(soll)) / f64::from(soll);
        }
    }
    if von == 0.0 { 0 } else { (100.0 * hat / von).floor() as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(t: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2027, 1, t).unwrap() }
    fn stoff() -> Vec<Stoff> {
        (1..=3).map(|z| Stoff { zettel: z, ganz: z, schritte: 4, fragen: (0..24).map(|f| (f, (f / 8 + 1) as u8, f % 4)).collect() }).collect()
    }

    #[test]
    fn alles_kommt_rechtzeitig_dran() {
        for tage in [1, 2, 3, 5, 8, 14, 28] {
            for ziel in 1..=4 {
                let plan = vorschau(&stoff(), &Stand::default(), ziel, tag(1), tag(1) + Days::new(tage), None);
                assert_eq!(plan.len(), tage as usize);
                let gelesen: BTreeSet<_> = plan.iter().flat_map(|p| p.1.lesen.clone()).collect();
                assert_eq!(gelesen.len(), 12, "{tage} Tage, Ziel {ziel}");
                assert_eq!(plan.iter().map(|p| p.1.lesen.len()).sum::<usize>(), 12, "nichts doppelt");
                let arbeiten: BTreeSet<_> = plan.iter().flat_map(|p| p.1.probearbeiten.clone()).collect();
                assert_eq!(arbeiten.len(), 3, "{tage} Tage, Ziel {ziel}");
            }
        }
    }

    #[test]
    fn bessere_zielnote_heisst_mehr_ueben() {
        let menge = |ziel| vorschau(&stoff(), &Stand::default(), ziel, tag(1), tag(15), None).iter().map(|p| p.1.fragen.len()).sum::<usize>();
        assert!(menge(1) > menge(2) && menge(2) > menge(3) && menge(3) > menge(4), "{} {} {} {}", menge(1), menge(2), menge(3), menge(4));
        let schwer = |ziel| vorschau(&stoff(), &Stand::default(), ziel, tag(1), tag(15), None).iter().any(|p| p.1.fragen.iter().any(|f| f.frage >= 16));
        assert!(schwer(2) && !schwer(3));
    }

    #[test]
    fn falsches_kommt_am_naechsten_tag_wieder() {
        let mut s = Stand::default();
        let e = etappe(&stoff(), &s, 2, tag(1), tag(15));
        s.gelesen.extend(&e.lesen);
        for f in &e.fragen { s.karten.insert(*f, Kartenstand::default().nach_antwort(*f != e.fragen[0], tag(1))); }
        let morgen = etappe(&stoff(), &s, 2, tag(2), tag(15));
        assert_eq!(morgen.fragen[0], e.fragen[0]);
    }

    #[test]
    fn verpasste_tage_werden_neu_verteilt() {
        let frueh = etappe(&stoff(), &Stand::default(), 2, tag(1), tag(11)).lesen.len();
        let spaet = etappe(&stoff(), &Stand::default(), 2, tag(8), tag(11)).lesen.len();
        assert!(spaet > frueh, "{spaet} {frueh}");
        assert!(etappe(&stoff(), &Stand::default(), 2, tag(11), tag(11)).leer());
    }

    #[test]
    fn selbst_bewerten() {
        let k = |fach| Kartenstand { fach, zuletzt: Some(tag(1)) };
        assert_eq!([1, 2, 3, 4].map(|b| k(2).nach_bewertung(b, tag(3)).fach), [0, 2, 3, 4]);
        assert_eq!([1, 2, 3, 4].map(|b| k(0).nach_bewertung(b, tag(3)).fach), [0, 1, 1, 2]);
        assert_eq!(k(2).nach_bewertung(4, tag(1)).fach, 2, "am selben Tag nur einmal");
    }

    #[test]
    fn sterne_und_alte_themen() {
        assert_eq!([(5, 5), (4, 5), (4, 6), (3, 6), (0, 0)].map(|(r, g)| sterne(r, g)), [3, 2, 1, 0, 3]);
        let s = |zettel, schritt| SchrittRef { zettel, schritt };
        let f = |zettel, frage| FrageRef { zettel, frage };
        let frueher = [(s(1, 0), vec![f(1, 0), f(1, 1)]), (s(1, 1), vec![f(1, 2)]), (s(2, 0), vec![f(2, 0), f(2, 1)])];
        let karten = BTreeMap::from([(f(1, 0), Kartenstand { fach: 2, zuletzt: Some(tag(1)) }), (f(1, 1), Kartenstand { fach: 0, zuletzt: Some(tag(2)) }), (f(2, 0), Kartenstand { fach: 1, zuletzt: Some(tag(3)) }), (f(2, 1), Kartenstand { fach: 3, zuletzt: Some(tag(1)) })]);
        // Kapitel 2 ist gerade dran: erst Kapitel 1, dort die falsche vor der gekonnten Frage; heute Gekonntes zuletzt.
        assert_eq!(auffrischen(&frueher, 2, &karten, tag(3), 3), [f(1, 2), f(1, 1), f(2, 1)]);
        assert!(auffrischen(&[], 2, &karten, tag(3), 3).is_empty());
    }

    #[test]
    fn wiederholung_ohne_neues() {
        let mut s = Stand::default();
        let e = etappe(&stoff(), &s, 2, tag(1), tag(15));
        assert!(wiederholung(&stoff(), &e, 2).is_empty());
        s = erledigt(s, &e, tag(1));
        let e2 = etappe(&stoff(), &s, 2, tag(2), tag(15));
        assert_eq!(wiederholung(&stoff(), &e2, 2), e2.fragen.iter().copied().filter(|f| e.fragen.contains(f)).collect::<Vec<_>>());
        assert!(!wiederholung(&stoff(), &e2, 2).is_empty());
        assert!(verstanden(2, 3) && verstanden(0, 0) && !verstanden(1, 2));
    }

    #[test]
    fn karte_rueckt_nur_einmal_am_tag_vor() {
        let k = Kartenstand::default().nach_antwort(true, tag(1)).nach_antwort(true, tag(1));
        assert_eq!(k.fach, 1);
        assert_eq!(k.nach_antwort(true, tag(2)).fach, 2);
        assert_eq!(k.nach_antwort(false, tag(2)).fach, 0);
    }

    #[test]
    fn fortschritt_von_null_bis_hundert() {
        let mut s = Stand::default();
        assert_eq!(fortschritt(&stoff(), &s, 2), 0);
        for (t, _) in vorschau(&stoff(), &s, 2, tag(1), tag(28), None) {
            let e = etappe(&stoff(), &s, 2, t, tag(28));
            s = erledigt(s, &e, t);
        }
        assert_eq!(fortschritt(&stoff(), &s, 2), 100);
    }
}
