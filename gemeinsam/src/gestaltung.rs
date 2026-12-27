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
pub const LISTE: &[&str] = &["Liste", "Karten"];
/// Aufbau der App. Bei „Früher“ gelten Menü, Übersicht und Lernseite von vor den Fächern.
pub const ANSICHT: &[&str] = &["Fächer", "Früher"];

pub const WILLKOMMEN_LAENGE: usize = 200;
pub const TAB_LAENGE: usize = 12;
pub const TEXT_LAENGE: usize = 40;

/// Beschriftungen, die der Admin ändern kann: Kürzel, üblicher Text und wo er steht.
pub const TEXTE: &[(&str, &str, &str)] = &[
    ("seite-zettel", "Zettel", "Überschrift der Seite Zettel"),
    ("damit-lernen", "Damit lernen", "Knopf unter dem Lernzettel"),
    ("seitenweise", "Seite für Seite lesen", "Knopf unter dem Lernzettel"),
    ("wichtigstes", "Das Wichtigste", "Überschrift im Lernzettel"),
    ("begriffe", "Begriffe", "Überschrift im Lernzettel"),
    ("schritte", "Schritt für Schritt erklärt", "Zum Aufklappen im Lernzettel"),
    ("seite-lernen", "Lernen", "Überschrift der Seite Lernen"),
    ("pfad", "Lernpfad", "Überschrift beim Lernen"),
    ("pfad-start", "Lernpfad starten", "Knopf beim Lernen"),
    ("karten", "Quiz", "Überschrift beim Lernen"),
    ("quiz", "Quiz starten", "Knopf beim Lernen"),
    ("proben", "Probearbeiten", "Überschrift beim Lernen"),
    ("ki-dazu", "Frag die KI dazu", "Knopf beim Lernen"),
    ("seite-chat", "Frag die KI", "Überschrift im Chat"),
    ("gespraech", "Neues Gespräch", "Knopf im Chat"),
    ("seite-fortschritt", "Fortschritt", "Überschrift der Seite Fortschritt"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab { Zettel, Lernen, Chat, Fortschritt, Profil }

impl Tab {
    pub const ALLE: [Tab; 5] = [Tab::Zettel, Tab::Lernen, Tab::Chat, Tab::Fortschritt, Tab::Profil];
    pub fn name(self) -> &'static str { match self { Tab::Zettel => "Zettel", Tab::Lernen => "Lernen", Tab::Chat => "Chat", Tab::Fortschritt => "Fortschritt", Tab::Profil => "Profil" } }
    /// Teil der Adresse nach dem #.
    pub fn weg(self) -> &'static str { match self { Tab::Zettel => "zettel", Tab::Lernen => "lernen", Tab::Chat => "chat", Tab::Fortschritt => "fortschritt", Tab::Profil => "profil" } }
    /// Ohne diese Seiten kommt niemand an sein Material, an die KI oder zum Abmelden.
    pub fn pflicht(self) -> bool { matches!(self, Tab::Zettel | Tab::Chat | Tab::Profil) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabWahl { pub tab: Tab, #[serde(default)] pub name: String, #[serde(default = "ja")] pub da: bool }
fn ja() -> bool { true }

/// Blöcke im Lernzettel zwischen Überblick und dem Aufklappbaren.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZettelTeil { Grafiken, Wichtigstes, Begriffe }
impl ZettelTeil {
    pub const ALLE: [Self; 3] = [Self::Grafiken, Self::Wichtigstes, Self::Begriffe];
    pub fn name(self) -> &'static str { match self { Self::Grafiken => "Grafiken", Self::Wichtigstes => "Das Wichtigste", Self::Begriffe => "Begriffe" } }
}

/// Blöcke auf der Lernseite eines Zettels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LernTeil { Pfad, Karten, Proben, Ki }
impl LernTeil {
    pub const ALLE: [Self; 4] = [Self::Pfad, Self::Karten, Self::Proben, Self::Ki];
    pub fn name(self) -> &'static str { match self { Self::Pfad => "Lernpfad", Self::Karten => "Quiz", Self::Proben => "Probearbeiten", Self::Ki => "Frag die KI" } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gestaltung {
    /// Stelle in `ANSICHT`. Gilt als Einziges auch für den Admin.
    pub ansicht: usize,
    /// Stellen in den Listen oben.
    pub farbe: usize,
    pub hintergrund: usize,
    pub abstand: usize,
    pub ecken: usize,
    pub groesse: usize,
    pub liste: usize,
    /// Reihenfolge der Tab-Leiste. Der erste Tab ist die Startseite.
    pub tabs: Vec<TabWahl>,
    pub zettelseite: Vec<ZettelTeil>,
    pub lernseite: Vec<LernTeil>,
    /// Begrüßung auf der Startseite, leer für keine. „{Name}“ wird zum Namen der Person.
    pub willkommen: String,
    /// Nur geänderte Beschriftungen, nach dem Kürzel aus `TEXTE`.
    pub texte: BTreeMap<String, String>,
}

impl Default for Gestaltung {
    fn default() -> Self {
        Self { ansicht: 0, farbe: 0, hintergrund: 0, abstand: 1, ecken: 2, groesse: 1, liste: 0, tabs: Tab::ALLE.map(|tab| TabWahl { tab, name: tab.name().into(), da: true }).to_vec(),
            zettelseite: ZettelTeil::ALLE.to_vec(), lernseite: LernTeil::ALLE.to_vec(), willkommen: String::new(), texte: BTreeMap::new() }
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
        self.ansicht = stelle(self.ansicht, ANSICHT.len(), s.ansicht);
        self.farbe = stelle(self.farbe, FARBEN.len(), s.farbe);
        self.hintergrund = stelle(self.hintergrund, HINTERGRUND.len(), s.hintergrund);
        self.abstand = stelle(self.abstand, ABSTAND.len(), s.abstand);
        self.ecken = stelle(self.ecken, ECKEN.len(), s.ecken);
        self.groesse = stelle(self.groesse, GROESSE.len(), s.groesse);
        self.liste = stelle(self.liste, LISTE.len(), s.liste);
        let reihe = vollstaendig(&self.tabs.iter().map(|t| t.tab).collect::<Vec<_>>(), &Tab::ALLE);
        self.tabs = reihe.into_iter().map(|tab| {
            let alt = self.tabs.iter().find(|t| t.tab == tab);
            let name = alt.map(|t| kuerze(&t.name, TAB_LAENGE)).filter(|n| !n.is_empty()).unwrap_or_else(|| tab.name().into());
            TabWahl { tab, name, da: tab.pflicht() || alt.is_none_or(|t| t.da) }
        }).collect();
        self.zettelseite = vollstaendig(&self.zettelseite, &ZettelTeil::ALLE);
        self.lernseite = vollstaendig(&self.lernseite, &LernTeil::ALLE);
        self.willkommen = kuerze(&self.willkommen, WILLKOMMEN_LAENGE);
        self.texte = TEXTE.iter().filter_map(|(k, ueblich, _)| Some((k.to_string(), kuerze(self.texte.get(*k)?, TEXT_LAENGE))).filter(|(_, t)| !t.is_empty() && t != ueblich)).collect();
        self
    }

    pub fn wort(&self, kuerzel: &str) -> String {
        self.texte.get(kuerzel).filter(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| TEXTE.iter().find(|t| t.0 == kuerzel).map_or(kuerzel, |t| t.1).into())
    }

    /// Die gezeigten Tabs. Nie leer.
    pub fn sichtbare_tabs(&self) -> Vec<TabWahl> {
        let l: Vec<_> = self.tabs.iter().filter(|t| t.da || t.tab.pflicht()).cloned().collect();
        if l.is_empty() { Self::default().tabs } else { l }
    }
    /// Die Ansicht nach Fächern gilt.
    pub fn nach_faechern(&self) -> bool { self.ansicht == 0 }
    pub fn start(&self) -> Tab { self.sichtbare_tabs()[0].tab }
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
        let g: Gestaltung = serde_json::from_str(r#"{"ansicht": 5, "farbe": 99, "groesse": 7, "tabs": [{"tab": "chat", "name": "  ", "da": false}, {"tab": "fortschritt", "name": "Mein   Stand und noch mehr", "da": false}, {"tab": "chat"}],
            "lernseite": ["proben", "proben"], "texte": {"quiz": "Los", "gibtesnicht": "x", "pfad": "  "}}"#).unwrap();
        let g = g.geprueft();
        assert_eq!((g.ansicht, g.farbe, g.groesse), (0, 0, 1));
        assert_eq!(g.tabs.iter().map(|t| (t.tab, t.name.as_str(), t.da)).collect::<Vec<_>>(),
            [(Tab::Chat, "Chat", true), (Tab::Fortschritt, "Mein Stand u", false), (Tab::Zettel, "Zettel", true), (Tab::Lernen, "Lernen", true), (Tab::Profil, "Profil", true)]);
        assert_eq!((g.start(), g.sichtbare_tabs().len()), (Tab::Chat, 4));
        assert_eq!(g.lernseite, [LernTeil::Proben, LernTeil::Pfad, LernTeil::Karten, LernTeil::Ki]);
        assert_eq!((g.wort("quiz"), g.wort("pfad"), g.texte.len()), ("Los".into(), "Lernpfad".into(), 1));
        assert_eq!(Gestaltung::default().geprueft(), Gestaltung::default());
        assert_eq!(serde_json::from_str::<Gestaltung>("{}").unwrap(), Gestaltung::default());
    }
}
