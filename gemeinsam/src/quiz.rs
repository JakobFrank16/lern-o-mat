//! Welche Frage im Quiz als Nächstes kommt, was jemand schon kann und welche Note daraus wird.
use crate::aufgaben::{AufgabenArt, Wuerfel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const STUFEN: [&str; 4] = ["Passt sich an", "Einfach", "Mittel", "Schwer"];
pub const FRAGEN_IM_QUIZ: [u32; 4] = [5, 10, 15, 20];

/// Stufe der nächsten Frage im angepassten Quiz: nach zwei richtigen schwerer, nach einer falschen leichter.
/// `bisher`: Stufe und Anteil der Antworten in ihrer Reihenfolge.
pub fn naechste_stufe(anfang: u8, bisher: &[(u8, f64)]) -> u8 {
    let (mut stufe, mut reihe) = (anfang.clamp(1, 3), 0);
    for (_, anteil) in bisher {
        if *anteil >= 0.75 { reihe += 1; if reihe == 2 { stufe = (stufe + 1).min(3); reihe = 0; } } else { reihe = 0; if *anteil < 0.5 { stufe = (stufe - 1).max(1); } }
    }
    stufe
}

/// Eine mögliche Frage. `gesehen`: vor wie vielen Tagen zuletzt und wie viel davon richtig war.
#[derive(Clone, Copy, Debug)]
pub struct Kandidat { pub kapitel: i64, pub stufe: u8, pub art: AufgabenArt, pub gesehen: Option<(i64, f64)> }

/// Wählt die nächste Frage: passende Stufe, Abwechslung bei Art und Thema, Neues vor Bekanntem, Schwaches öfter.
/// `koennen`: je Kapitel 0 bis 100. `schon`: Stellen, die in diesem Quiz schon vorkamen.
pub fn waehle(da: &[Kandidat], stufe: u8, koennen: &BTreeMap<i64, u8>, schon: &[usize], w: &mut Wuerfel) -> Option<usize> {
    let zahl = |f: &dyn Fn(&Kandidat) -> bool| schon.iter().filter(|s| f(&da[**s])).count() as i64;
    let letzte = schon.last().map(|s| da[*s].art);
    (0..da.len()).filter(|i| !schon.contains(i)).min_by_key(|i| {
        let k = &da[*i];
        let gesehen = match k.gesehen { None => 0, Some((_, a)) if a < 0.5 => 60, Some((t, _)) => 400 - 20 * t.clamp(0, 14) };
        let schwach = koennen.get(&k.kapitel).map_or(0, |p| i64::from(100 - (*p).min(100)));
        500 * i64::from(k.stufe.abs_diff(stufe)) + gesehen + 90 * zahl(&|x| x.art == k.art) + 120 * zahl(&|x| x.kapitel == k.kapitel) - schwach + if letzte == Some(k.art) { 150 } else { 0 } + w.bis(120) as i64
    })
}

// ── Lernstand ─────────────────────────────────────────────────────────────

/// Eine Antwort im Quiz, Lernpfad oder in einer Probearbeit, neueste zuerst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leistung { pub kapitel: i64, pub art: AufgabenArt, pub stufe: u8, pub anteil: f64 }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lage { Ueben, Unterwegs, Neu, Sitzt }

impl Lage {
    pub fn name(self) -> &'static str { match self { Self::Ueben => "Noch üben", Self::Unterwegs => "Fast da", Self::Neu => "Noch offen", Self::Sitzt => "Sitzt" } }
}

/// Wie gut etwas gerade klappt, 0 bis 100. Neues und Schweres zählt mehr.
pub fn koennen<'a>(l: impl Iterator<Item = &'a Leistung>) -> Option<u8> {
    let (mut summe, mut gewicht, mut alt) = (0.0, 0.0, 1.0);
    for x in l.take(20) { let g = alt * (0.6 + 0.2 * f64::from(x.stufe.clamp(1, 3))); summe += g * x.anteil; gewicht += g; alt *= 0.87; }
    (gewicht > 0.0).then(|| (100.0 * summe / gewicht).round() as u8)
}

pub fn lage(koennen: Option<u8>, zahl: usize) -> Lage {
    match koennen { None => Lage::Neu, Some(_) if zahl < 3 => Lage::Neu, Some(..60) => Lage::Ueben, Some(..80) => Lage::Unterwegs, _ => Lage::Sitzt }
}

// ── Noten ─────────────────────────────────────────────────────────────────

/// Welche Note es ab wie viel Prozent gibt, die beste zuerst. Darunter gilt `sonst`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notenschluessel { pub name: String, pub noten: Vec<(String, u8)>, pub sonst: String }

impl Default for Notenschluessel { fn default() -> Self { Self::vorlagen().swap_remove(0) } }

impl Notenschluessel {
    pub fn vorlagen() -> Vec<Self> {
        let baue = |name: &str, noten: &[(&str, u8)], sonst: &str| Self { name: name.into(), noten: noten.iter().map(|(n, p)| (n.to_string(), *p)).collect(), sonst: sonst.into() };
        vec![
            baue("Deutschland: Noten 1 bis 6", &[("1", 90), ("2", 77), ("3", 63), ("4", 50), ("5", 25)], "6"),
            baue("Oberstufe: 15 bis 0 Punkte", &[("15", 95), ("14", 90), ("13", 85), ("12", 80), ("11", 75), ("10", 70), ("9", 65), ("8", 60), ("7", 55), ("6", 50), ("5", 45), ("4", 40), ("3", 33), ("2", 27), ("1", 20)], "0"),
            baue("Österreich: Noten 1 bis 5", &[("1", 88), ("2", 75), ("3", 63), ("4", 50)], "5"),
            baue("Schweiz: Noten 6 bis 1", &[("6", 95), ("5,5", 85), ("5", 75), ("4,5", 65), ("4", 55), ("3,5", 45), ("3", 35), ("2,5", 25), ("2", 15), ("1,5", 5)], "1"),
        ]
    }

    pub fn gueltig(&self) -> bool {
        (1..=20).contains(&self.noten.len()) && self.name.chars().count() <= 60 && self.noten.iter().map(|n| &n.0).chain([&self.sonst]).all(|n| !n.trim().is_empty() && n.chars().count() <= 12)
            && self.noten.windows(2).all(|p| p[0].1 > p[1].1) && self.noten.iter().all(|n| (1..=100).contains(&n.1))
    }

    /// Die Note zu Punkten. Kleinste Rundungsfehler dürfen keine Note kosten.
    pub fn note(&self, erreicht: f64, moeglich: f64) -> Option<String> {
        if moeglich <= 0.0 { return None; }
        let p = 100.0 * erreicht / moeglich + 1e-9;
        Some(self.noten.iter().find(|n| p >= f64::from(n.1)).map_or(&self.sonst, |n| &n.0).clone())
    }
}

pub fn prozent(erreicht: f64, moeglich: f64) -> u8 { if moeglich > 0.0 { (100.0 * erreicht / moeglich).round().clamp(0.0, 100.0) as u8 } else { 0 } }

/// „2,5“ statt „2.5“, ganze Zahlen ohne Komma.
pub fn punkte_text(p: f64) -> String { if p.fract().abs() < 1e-9 { format!("{p:.0}") } else { format!("{p:.1}").replace('.', ",") } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schwerer_nach_zwei_richtigen_leichter_nach_einer_falschen() {
        assert_eq!(naechste_stufe(2, &[]), 2);
        assert_eq!(naechste_stufe(2, &[(2, 1.0)]), 2);
        assert_eq!(naechste_stufe(2, &[(2, 1.0), (2, 1.0)]), 3);
        assert_eq!(naechste_stufe(2, &[(2, 1.0), (2, 1.0), (3, 0.0)]), 2);
        assert_eq!(naechste_stufe(1, &[(1, 0.0), (1, 0.0)]), 1);
        assert_eq!(naechste_stufe(2, &[(2, 0.6), (2, 0.6)]), 2, "halb richtig ändert nichts");
    }

    #[test]
    fn auswahl_wechselt_ab_und_uebt_schwaches() {
        let k = |kapitel, stufe, art| Kandidat { kapitel, stufe, art, gesehen: None };
        let mut da = vec![];
        for kapitel in 1..=3 { for stufe in 1..=3 { for art in [AufgabenArt::Auswahl, AufgabenArt::Zuordnen, AufgabenArt::Luecken, AufgabenArt::Frei] { da.push(k(kapitel, stufe, art)); } } }
        for start in 0..20 {
            let mut schon = vec![];
            let mut w = Wuerfel(start);
            for _ in 0..8 { schon.push(waehle(&da, 2, &BTreeMap::new(), &schon, &mut w).unwrap()); }
            assert!(schon.iter().all(|s| da[*s].stufe == 2), "genug von der Stufe da");
            assert!(schon.windows(2).all(|p| da[p[0]].art != da[p[1]].art), "nie zweimal dieselbe Art hintereinander");
            assert!((1..=3).all(|x| schon.iter().any(|s| da[*s].kapitel == x)));
            let erste = waehle(&da, 1, &BTreeMap::from([(1, 95), (2, 10), (3, 90)]), &[], &mut w);
            let _ = erste.unwrap();
        }
        // Gerade richtig Beantwortetes kommt erst, wenn es sonst nichts gibt. Falsches kommt wieder.
        let g = |gesehen| Kandidat { gesehen, ..k(1, 1, AufgabenArt::Auswahl) };
        for start in 0..20 {
            assert_eq!(waehle(&[g(Some((0, 1.0))), g(None)], 1, &BTreeMap::new(), &[], &mut Wuerfel(start)), Some(1));
            assert_eq!(waehle(&[g(Some((0, 1.0))), g(Some((0, 0.0)))], 1, &BTreeMap::new(), &[], &mut Wuerfel(start)), Some(1));
        }
        assert_eq!(waehle(&da[..1], 3, &BTreeMap::new(), &[0], &mut Wuerfel(1)), None);
    }

    #[test]
    fn koennen_zaehlt_neues_mehr() {
        let l = |a: f64| Leistung { kapitel: 1, art: AufgabenArt::Frei, stufe: 2, anteil: a };
        let besser = koennen([l(1.0), l(1.0), l(0.0), l(0.0)].iter()).unwrap();
        let schlechter = koennen([l(0.0), l(0.0), l(1.0), l(1.0)].iter()).unwrap();
        assert!(besser > 50 && schlechter < 50);
        assert_eq!((lage(None, 0), lage(Some(100), 2), lage(Some(40), 5), lage(Some(70), 5), lage(Some(80), 5)), (Lage::Neu, Lage::Neu, Lage::Ueben, Lage::Unterwegs, Lage::Sitzt));
    }

    #[test]
    fn notenschluessel_rechnet_wie_die_vorlage() {
        let s = Notenschluessel::default();
        for (p, n) in [(40.0, "1"), (36.0, "1"), (35.5, "2"), (31.0, "2"), (25.5, "3"), (20.0, "4"), (10.0, "5"), (9.5, "6"), (0.0, "6")] { assert_eq!(s.note(p, 40.0).unwrap(), n, "{p}"); }
        assert_eq!(s.note(0.0, 0.0), None);
        for v in Notenschluessel::vorlagen() { assert!(v.gueltig(), "{}", v.name); }
        assert!(!Notenschluessel { noten: vec![("1".into(), 50), ("2".into(), 60)], ..s }.gueltig());
        assert_eq!((punkte_text(2.5), punkte_text(3.0), prozent(1.0, 3.0)), ("2,5".into(), "3".into(), 33));
    }
}
