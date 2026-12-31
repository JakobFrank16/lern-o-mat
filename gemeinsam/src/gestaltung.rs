//! Wie die App für Mitschüler aussieht. Der Admin stellt es ein, es gilt für alle normalen Konten.
//! Nur Aussehen und Aufbau: Rechte, Inhalte und die Einstellungen der Personen hängen nicht davon ab.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Name, Farbe für Knöpfe und helle Flächen, Farbe im Dunkeln. Nur Farben mit genug Kontrast. Die Reihenfolge ist gespeichert: Neue hinten anfügen.
pub const FARBEN: &[(&str, &str, &str)] = &[
    ("Blau", "#0066d6", "#4da3ff"), ("Grün", "#147a3d", "#5fd48a"), ("Türkis", "#00707a", "#4fd0dc"), ("Violett", "#7a3fd1", "#b794ff"),
    ("Rosa", "#b81f66", "#ff8fbe"), ("Rot", "#b92b2b", "#ff8f87"), ("Orange", "#9c4c00", "#ffab5c"), ("Grau", "#4a5568", "#a9b8cf"),
];
pub const HINTERGRUND: &[&str] = &["Farbig", "Zart", "Ruhig"];
pub const ABSTAND: &[&str] = &["Eng", "Normal", "Weit"];
pub const ECKEN: &[&str] = &["Wenig", "Mittel", "Rund"];
pub const GROESSE: &[&str] = &["Klein", "Normal", "Groß"];
pub const WILLKOMMEN_LAENGE: usize = 200;
pub const TEXT_LAENGE: usize = 40;

/// Beschriftungen, die der Admin ändern kann: Kürzel, üblicher Text und wo er steht.
pub const TEXTE: &[(&str, &str, &str)] = &[
    ("seitenweise", "Seite für Seite lesen", "Knopf unter dem Lernzettel"),
    ("wichtigstes", "Das Wichtigste", "Überschrift im Lernzettel"),
    ("begriffe", "Begriffe", "Überschrift im Lernzettel"),
    ("schritte", "Schritt für Schritt erklärt", "Zum Aufklappen im Lernzettel"),
    ("seite-chat", "Frag die KI", "Überschrift im Chat"),
    ("gespraech", "Neues Gespräch", "Knopf im Chat"),
    ("seite-fortschritt", "Fortschritt", "Überschrift der Seite Fortschritt"),
];

/// Blöcke im Lernzettel zwischen Überblick und dem Aufklappbaren.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZettelTeil { Grafiken, Wichtigstes, Begriffe }
impl ZettelTeil {
    pub const ALLE: [Self; 3] = [Self::Grafiken, Self::Wichtigstes, Self::Begriffe];
    pub fn name(self) -> &'static str { match self { Self::Grafiken => "Grafiken", Self::Wichtigstes => "Das Wichtigste", Self::Begriffe => "Begriffe" } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gestaltung {
    /// Stellen in den Listen oben.
    pub farbe: usize,
    pub hintergrund: usize,
    pub abstand: usize,
    pub ecken: usize,
    pub groesse: usize,
    pub zettelseite: Vec<ZettelTeil>,
    /// Begrüßung auf der Startseite, leer für keine. „{Name}“ wird zum Namen der Person.
    pub willkommen: String,
    /// Nur geänderte Beschriftungen, nach dem Kürzel aus `TEXTE`.
    pub texte: BTreeMap<String, String>,
}

impl Default for Gestaltung {
    fn default() -> Self {
        Self { farbe: 0, hintergrund: 0, abstand: 1, ecken: 2, groesse: 1,
            zettelseite: ZettelTeil::ALLE.to_vec(), willkommen: String::new(), texte: BTreeMap::new() }
    }
}

/// Jedes genau einmal, Fehlendes hinten.
fn vollstaendig<T: Copy + PartialEq>(da: &[T], alle: &[T]) -> Vec<T> {
    let mut aus = vec![];
    for x in da.iter().chain(alle) { if !aus.contains(x) { aus.push(*x); } }
    aus
}

fn kuerze(s: &str, laenge: usize) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(laenge).collect::<String>().trim().into() }

impl Gestaltung {
    /// Bringt alles in erlaubte Grenzen. Danach lässt sich die App immer bedienen, egal was gespeichert war.
    pub fn geprueft(mut self) -> Self {
        let s = Self::default();
        let stelle = |x: usize, l: usize, sonst: usize| if x < l { x } else { sonst };
        self.farbe = stelle(self.farbe, FARBEN.len(), s.farbe);
        self.hintergrund = stelle(self.hintergrund, HINTERGRUND.len(), s.hintergrund);
        self.abstand = stelle(self.abstand, ABSTAND.len(), s.abstand);
        self.ecken = stelle(self.ecken, ECKEN.len(), s.ecken);
        self.groesse = stelle(self.groesse, GROESSE.len(), s.groesse);
        self.zettelseite = vollstaendig(&self.zettelseite, &ZettelTeil::ALLE);
        self.willkommen = kuerze(&self.willkommen, WILLKOMMEN_LAENGE);
        self.texte = TEXTE.iter().filter_map(|(k, ueblich, _)| Some((k.to_string(), kuerze(self.texte.get(*k)?, TEXT_LAENGE))).filter(|(_, t)| !t.is_empty() && t != ueblich)).collect();
        self
    }

    pub fn wort(&self, kuerzel: &str) -> String {
        self.texte.get(kuerzel).filter(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| TEXTE.iter().find(|t| t.0 == kuerzel).map_or(kuerzel, |t| t.1).into())
    }

}

/// Zur Auswahl in der Vorschau: ein freigeschaltetes Konto und wie viel dafür freigegeben ist. `id` 0 steht für ein neues Konto ohne Gruppe und Link.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VorschauPerson { pub id: i64, pub name: String, pub gruppen: Vec<String>, pub zettel: u32, pub quiz: u32, pub proben: u32 }

/// Eine geöffnete Vorschau. Alle Anfragen daraus gehen an /vorschau/{nr}/api/….
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VorschauStart { pub nr: String }

#[cfg(test)]
mod tests {
    use super::*;

    fn helligkeit(h: &str) -> f64 {
        let k = |i: usize| { let x = f64::from(u8::from_str_radix(&h[i..i + 2], 16).unwrap()) / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * k(1) + 0.7152 * k(3) + 0.0722 * k(5)
    }
    fn kontrast(a: &str, b: &str) -> f64 { let (a, b) = (helligkeit(a), helligkeit(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }

    #[test]
    fn farben_sind_lesbar() {
        for (n, hell, dunkel) in FARBEN {
            assert!(kontrast(hell, "#ffffff") >= 4.5, "{n} hell {}", kontrast(hell, "#ffffff"));
            assert!(kontrast(dunkel, "#1c1c1e") >= 4.5, "{n} dunkel");
        }
    }

    #[test]
    fn unsinn_macht_die_app_nicht_unbenutzbar() {
        // „ansicht“, „tabs“, „lernseite“ und „quiz“ stammen aus der früheren Ansicht und zählen nicht mehr.
        let g: Gestaltung = serde_json::from_str(r#"{"ansicht": 1, "farbe": 99, "groesse": 7, "tabs": [{"tab": "chat", "da": false}], "lernseite": ["proben"], "liste": 1,
            "zettelseite": ["begriffe", "begriffe"], "texte": {"begriffe": "Wörter", "quiz": "Los", "seitenweise": "  "}}"#).unwrap();
        let g = g.geprueft();
        assert_eq!((g.farbe, g.groesse), (0, 1));
        assert_eq!(g.zettelseite, [ZettelTeil::Begriffe, ZettelTeil::Grafiken, ZettelTeil::Wichtigstes]);
        assert_eq!((g.wort("begriffe"), g.wort("seitenweise"), g.texte.len()), ("Wörter".into(), "Seite für Seite lesen".into(), 1));
        assert_eq!(Gestaltung::default().geprueft(), Gestaltung::default());
        assert_eq!(serde_json::from_str::<Gestaltung>("{}").unwrap(), Gestaltung::default());
    }
}
