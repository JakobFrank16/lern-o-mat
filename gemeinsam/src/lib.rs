//! Datentypen und Regeln, die Backend und Frontend teilen.
pub mod anfragen;
pub mod api;
pub mod aufgaben;
pub mod durchgang;
pub mod geraet;
pub mod gestaltung;
pub mod grafik;
pub mod lernpfad;
pub mod quiz;
pub mod stichpunkte;
pub mod zettel;

pub use api::*;
pub use aufgaben::*;
pub use durchgang::*;
pub use gestaltung::*;
pub use quiz::*;
pub use zettel::*;
