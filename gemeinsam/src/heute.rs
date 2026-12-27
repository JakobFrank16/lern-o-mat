//! Der Tag im Überblick: Termine, was heute dran ist, das Fehlerheft und Meldungen zu falschen Aufgaben.
use crate::lernpfad::StationsArt;
use crate::zettel::Aufgabe;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Eine echte Arbeit in der Schule. Mit `pfad` kommt sie aus einem Lernpfad und folgt dessen Datum.
/// `note` und `dran` trägt die Person danach ein; sehen kann das nur sie.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Termin {
    pub id: i64,
    pub fach: String,
    pub titel: String,
    pub datum: NaiveDate,
    pub pfad: Option<i64>,
    /// Fortschritt im Lernpfad in Prozent.
    pub fortschritt: Option<u8>,
    pub note: String,
    pub dran: String,
    /// Note der letzten Probearbeit im Lernpfad, zum Vergleichen.
    pub probe: Option<String>,
}

pub const NOTE_LAENGE: usize = 12;
pub const DRAN_LAENGE: usize = 1000;

/// Zum Anlegen und Ändern. Kommt der Termin aus einem Lernpfad, zählen nur `note` und `dran`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerminNeu { pub fach: String, pub titel: String, pub datum: NaiveDate, #[serde(default)] pub note: String, #[serde(default)] pub dran: String }

/// Was heute in einem Lernpfad dran ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeuteSchritt { pub pfad: i64, pub titel: String, pub fach: String, pub was: Vec<String>, pub minuten: u32, /// Tage bis zur Arbeit, ohne Termin leer.
    pub tage: Option<i64> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Heute {
    pub schritte: Vec<HeuteSchritt>,
    /// Kommende Arbeiten, die nächste zuerst.
    pub termine: Vec<Termin>,
    /// Vergangene, die neueste zuerst.
    pub vorbei: Vec<Termin>,
    /// Fehler im Fehlerheft, die heute noch nicht geübt sind, und alle.
    pub fehler: u32,
    pub fehler_alle: u32,
    /// Fällige Vokabeln.
    pub vokabeln: u32,
    pub minuten: u32,
}

/// Geschätzte Minuten zum Üben.
pub fn minuten_fehler(n: u32) -> u32 { n.min(FEHLER_JE_RUNDE as u32) }
pub fn minuten_vokabeln(n: u32) -> u32 { n.min(20).div_ceil(4) }

// ── Fehlerheft ────────────────────────────────────────────────────────────

pub const FEHLER_JE_RUNDE: usize = 10;
/// An so vielen verschiedenen Tagen muss es danach stimmen, dann ist der Fehler weg.
pub const FEHLER_WEG_NACH: u8 = 2;

/// Eine Aufgabe, die schon einmal nicht gestimmt hat und noch nicht wieder sitzt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeftEintrag {
    pub schluessel: String,
    pub zettel: i64,
    pub titel: String,
    pub fach: String,
    pub thema: String,
    pub aufgabe: Aufgabe,
    /// Wann sie zuletzt falsch war und wie oft insgesamt.
    pub am: i64,
    pub mal: u32,
    /// An so vielen Tagen stimmte sie seitdem.
    pub gut: u8,
    /// Heute schon geübt.
    pub heute: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeftStand { pub offen: bool, pub am: i64, pub mal: u32, pub gut: u8, pub zuletzt: i64 }

impl HeftStand {
    /// Nimmt eine Antwort dazu, der Reihe nach. `tag` zählt Kalendertage, `am` ist der Zeitpunkt.
    pub fn nach(mut self, stimmt: bool, am: i64, tag: i64) -> Self {
        if !stimmt { self = Self { offen: true, am, mal: self.mal + 1, gut: 0, zuletzt: tag }; }
        else if self.offen {
            // Gleich danach richtig heißt nur: gerade gelesen. Es zählt erst an einem anderen Tag.
            if tag > self.zuletzt { self.gut += 1; self.zuletzt = tag; }
            if self.gut >= FEHLER_WEG_NACH { self.offen = false; }
        }
        self
    }
}

// ── Meldungen ─────────────────────────────────────────────────────────────

pub const MELDEGRUENDE: [&str; 5] = ["Die Lösung ist falsch", "Mehrere Antworten stimmen", "Die Aufgabe ist unklar", "Das kam im Unterricht nicht dran", "Etwas anderes"];
pub const MELDUNG_LAENGE: usize = 500;

/// Wo die Aufgabe gerade steht. Den Inhalt holt der Server selbst, damit nichts anderes gemeldet werden kann.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "wo", rename_all = "lowercase")]
pub enum MeldeOrt {
    Quiz { runde: i64, stelle: usize },
    Pfad { pfad: i64, einheit: u32, art: StationsArt, stelle: usize },
    Probe { bearbeitung: i64, stelle: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NeueMeldung { pub ort: MeldeOrt, pub grund: u8, #[serde(default)] pub text: String }

/// Für den Admin: die Aufgabe und was daran nicht stimmt, ohne zu sagen, wer es gemeldet hat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meldung {
    pub id: i64,
    pub zettel: i64,
    pub titel: String,
    pub thema: String,
    pub aufgabe: Aufgabe,
    /// Wie oft gemeldet, dazu die Gründe und Bemerkungen.
    pub mal: u32,
    pub gruende: Vec<String>,
    pub am: i64,
    /// Die Aufgabe lässt sich hier löschen.
    pub loeschbar: bool,
    /// Sie gehört zu dieser Probearbeit.
    pub probe: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehler_sind_erst_nach_zwei_tagen_weg() {
        let s = HeftStand::default().nach(true, 1, 1);
        assert!(!s.offen, "was immer stimmte, steht nicht im Heft");
        let s = s.nach(false, 2, 1).nach(true, 3, 1);
        assert_eq!((s.offen, s.gut), (true, 0), "gleich danach richtig zählt nicht");
        let s = s.nach(true, 4, 2).nach(true, 5, 2);
        assert_eq!((s.offen, s.gut), (true, 1));
        assert!(!s.nach(true, 6, 3).offen);
        let s = s.nach(false, 7, 3);
        assert_eq!((s.offen, s.gut, s.mal, s.am), (true, 0, 2, 7));
    }
}
