//! Datentypen und Regeln, die Backend und Frontend teilen.
pub mod anfragen;
pub mod api;
pub mod aufgaben;
pub mod durchgang;
pub mod faecher;
pub mod geraet;
pub mod gestaltung;
pub mod grafik;
pub mod diagramme;
pub mod heute;
pub mod lernpfad;
pub mod muster;
pub mod quiz;
pub mod rechnen;
pub mod stichpunkte;
pub mod schreiben;
pub mod vokabeln;
pub mod zettel;

pub use api::*;
pub use aufgaben::*;
pub use durchgang::*;
pub use faecher::*;
pub use gestaltung::*;
pub use heute::*;
pub use quiz::*;
pub use zettel::*;
