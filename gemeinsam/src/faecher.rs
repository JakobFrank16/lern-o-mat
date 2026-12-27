//! Die Startseite „Fächer“: je Fach der Stand in Prozent, die nächste Arbeit und was als Nächstes dran ist.
use crate::{PfadKurz, Termin};
use serde::{Deserialize, Serialize};

/// Was in einem Lernpfad gerade dran ist. `heute`: Es ist für heute geplant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Weiter { pub titel: String, pub minuten: u32, pub heute: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FachPfad {
    pub kurz: PfadKurz,
    /// Lernzettel, um die es darin geht.
    pub zettel: Vec<i64>,
    pub weiter: Option<Weiter>,
}
impl FachPfad {
    /// Die Arbeit dazu ist schon geschrieben.
    pub fn vorbei(&self) -> bool { self.kurz.termin && self.kurz.tage < 0 }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FachKurz {
    pub name: String,
    /// Wie weit die Person ist: im Lernpfad, ohne Lernpfad wie gut die Themen sitzen. Leer, wenn noch nichts gelernt ist.
    pub prozent: Option<u8>,
    pub zettel: u32,
    /// Der Lernpfad mit der nächsten Arbeit zuerst, vergangene am Ende.
    pub pfade: Vec<FachPfad>,
    /// Die nächste Arbeit in diesem Fach.
    pub arbeit: Option<Termin>,
    /// Offene Aufgaben im Fehlerheft.
    pub fehler: u32,
    /// Vokabeln, die heute dran sind.
    pub vokabeln: u32,
}
impl FachKurz {
    pub fn weiter(&self) -> Option<(&FachPfad, &Weiter)> { self.pfade.iter().filter(|p| !p.vorbei()).find_map(|p| Some((p, p.weiter.as_ref()?))) }
}

/// Stand eines Fachs in Prozent. `pfade`: Fortschritt und Einheiten der laufenden Lernpfade, `themen`: wie gut jedes Thema sitzt.
/// Ein langer Lernpfad zählt mehr als ein kurzer, ein ungeübtes Thema zählt als 0.
pub fn fach_prozent(pfade: &[(u8, u32)], themen: &[Option<u8>]) -> Option<u8> {
    let einheiten: u32 = pfade.iter().map(|p| p.1).sum();
    if let Some(p) = pfade.iter().map(|p| u32::from(p.0) * p.1).sum::<u32>().checked_div(einheiten) { return Some(p as u8); }
    if themen.iter().all(Option::is_none) { return None; }
    Some((themen.iter().map(|t| u32::from(t.unwrap_or(0))).sum::<u32>() / themen.len() as u32) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prozent_im_fach() {
        assert_eq!(fach_prozent(&[], &[]), None);
        assert_eq!(fach_prozent(&[], &[None, None]), None, "nichts geübt ist nicht 0 %");
        assert_eq!(fach_prozent(&[], &[Some(80), None]), Some(40));
        assert_eq!(fach_prozent(&[(100, 1), (20, 3)], &[Some(90)]), Some(40), "der Lernpfad geht vor");
        assert_eq!(fach_prozent(&[(0, 0)], &[Some(90)]), Some(90), "ein leerer Lernpfad zählt nicht");
    }
}
