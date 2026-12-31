//! Mitschüler wünschen sich Lernzettel. Erstellen und freigeben kann sie nur der Admin.
use crate::api::NeuesVorhaben;
use serde::{Deserialize, Serialize};

pub const TITEL_LAENGE: usize = 120;
pub const KLASSE_LAENGE: usize = 40;
pub const TEXT_LAENGE: usize = 4000;
/// Seiten Material auf einmal.
pub const MATERIAL_ZAHL: usize = 20;
/// So lange bleibt eine fertige oder abgelehnte Anfrage höchstens stehen, und so lange ihr Material.
pub const ERLEDIGT_TAGE: i64 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnfrageStand { Neu, Pruefung, Angenommen, Arbeit, Fertig, Abgelehnt }

impl AnfrageStand {
    pub const ALLE: [Self; 6] = [Self::Neu, Self::Pruefung, Self::Angenommen, Self::Arbeit, Self::Fertig, Self::Abgelehnt];
    pub fn name(self) -> &'static str {
        match self { Self::Neu => "Neu eingereicht", Self::Pruefung => "Wird geprüft", Self::Angenommen => "Angenommen", Self::Arbeit => "In Bearbeitung", Self::Fertig => "Fertiggestellt", Self::Abgelehnt => "Abgelehnt" }
    }
    pub fn kuerzel(self) -> &'static str {
        match self { Self::Neu => "neu", Self::Pruefung => "pruefung", Self::Angenommen => "angenommen", Self::Arbeit => "arbeit", Self::Fertig => "fertig", Self::Abgelehnt => "abgelehnt" }
    }
    pub fn aus(s: &str) -> Option<Self> { Self::ALLE.into_iter().find(|x| x.kuerzel() == s) }
    pub fn abgeschlossen(self) -> bool { matches!(self, Self::Fertig | Self::Abgelehnt) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EreignisArt {
    /// Die Anfrage ist angekommen.
    Eingang,
    /// Eine geschriebene Nachricht.
    Text,
    /// Der Admin hat den Stand geändert.
    Stand,
    /// Der Admin hat den fertigen Lernzettel verknüpft.
    Zettel,
    /// Die Person kann den verknüpften Lernzettel jetzt öffnen.
    Frei,
}
impl EreignisArt {
    pub fn kuerzel(self) -> &'static str { match self { Self::Eingang => "eingang", Self::Text => "text", Self::Stand => "stand", Self::Zettel => "zettel", Self::Frei => "frei" } }
    pub fn aus(s: &str) -> Self { [Self::Eingang, Self::Stand, Self::Zettel, Self::Frei].into_iter().find(|x| x.kuerzel() == s).unwrap_or(Self::Text) }
}

/// Eintrag im Verlauf einer Anfrage: Nachricht oder Änderung. Verschwindet mit der Anfrage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ereignis {
    pub id: i64,
    pub von_admin: bool,
    pub art: EreignisArt,
    pub stand: Option<AnfrageStand>,
    pub text: String,
    pub am: i64,
    pub material: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnfrageKurz {
    pub id: i64,
    pub titel: String,
    pub fach: String,
    /// Klassenstufe oder Kurs, leer, wenn nicht angegeben.
    pub klasse: String,
    pub stand: AnfrageStand,
    pub am: i64,
    /// Wer angefragt hat, nur für den Admin.
    pub nutzer: Option<(i64, String)>,
    /// Ungelesenes von der anderen Seite.
    pub ungelesen: u32,
    /// Letzte geschriebene Nachricht der anderen Seite, gekürzt.
    pub letzte: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anfrage {
    pub kurz: AnfrageKurz,
    pub beschreibung: String,
    pub verlauf: Vec<Ereignis>,
    /// Alle Seiten Material der Person, die noch da sind.
    pub material: Vec<i64>,
    /// Material wurde nach dem Abschluss gelöscht.
    pub material_weg: bool,
    /// Der verknüpfte Lernzettel. Für die Person nur, wenn sie ihn auch sehen darf.
    pub zettel: Option<(i64, String)>,
    /// Darf die Person den Lernzettel sehen, den verknüpften oder sonst den `entwurf`?
    pub sichtbar: bool,
    /// Nur für den Admin: das Erstellen, das aus dieser Anfrage entstanden ist, und sein Lernzettel.
    pub vorhaben: Option<i64>,
    pub entwurf: Option<(i64, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NeueAnfrage {
    pub titel: String,
    pub fach: String,
    #[serde(default)]
    pub klasse: String,
    pub beschreibung: String,
    #[serde(default)]
    pub nachricht: String,
    #[serde(default)]
    pub material: Vec<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AnfrageNachricht { pub text: String, #[serde(default)] pub material: Vec<i64> }

/// Erstellen aus einer Anfrage. `material`: ihre Seiten mitnehmen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AusAnfrage { pub angaben: NeuesVorhaben, pub material: bool }

/// Eine Benachrichtigung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hinweis { pub id: i64, pub anfrage: i64, pub text: String, pub am: i64, pub neu: bool }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Neues { pub ungelesen: u32, pub hinweise: Vec<Hinweis>, /// Gemeldete Aufgaben, nur für den Admin.
    #[serde(default)] pub meldungen: u32 }

/// Text einer Benachrichtigung. `name`: wer angefragt hat, wenn sie an den Admin geht.
pub fn hinweis_text(art: EreignisArt, stand: Option<AnfrageStand>, titel: &str, name: Option<&str>) -> String {
    match (art, stand, name) {
        (EreignisArt::Eingang, _, Some(n)) => format!("Neue Anfrage von {n}: „{titel}“"),
        (_, _, Some(n)) => format!("Neue Nachricht von {n} zu „{titel}“"),
        (EreignisArt::Eingang, ..) => format!("Deine Anfrage „{titel}“ ist eingegangen."),
        (EreignisArt::Text, ..) => format!("Neue Antwort zu deiner Anfrage „{titel}“"),
        (EreignisArt::Zettel, ..) => format!("Der Lernzettel zu deiner Anfrage „{titel}“ ist fertig."),
        (EreignisArt::Frei, ..) => format!("Der Lernzettel zu „{titel}“ ist jetzt für dich freigegeben."),
        (EreignisArt::Stand, Some(AnfrageStand::Angenommen), _) => format!("Deine Anfrage „{titel}“ wurde angenommen."),
        (EreignisArt::Stand, Some(AnfrageStand::Abgelehnt), _) => format!("Deine Anfrage „{titel}“ wurde abgelehnt."),
        (EreignisArt::Stand, s, _) => format!("Deine Anfrage „{titel}“: {}", s.map_or("geändert", AnfrageStand::name)),
    }
}

/// Themen für das Erstellen: der Titel, bei Stichpunkten in der Beschreibung je Stichpunkt ein Thema mit dem Titel davor.
pub fn themen_vorschlag(titel: &str, beschreibung: &str) -> Vec<String> {
    let punkt = |z: &str| -> Option<String> {
        let z = z.trim();
        let rest = z.strip_prefix(['-', '*', '•', '–']).or_else(|| { let (n, r) = z.split_once(['.', ')'])?; (!n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()) && r.starts_with(' ')).then_some(r) })?.trim();
        (!rest.is_empty()).then(|| format!("{}: {rest}", titel.trim()).chars().take(200).collect())
    };
    let l: Vec<String> = beschreibung.lines().filter_map(punkt).take(40).collect();
    if l.is_empty() { vec![titel.trim().into()] } else { l }
}

/// Klassenstufe aus „10b“, „Klasse 9“ oder „Kurs 12 LK“.
pub fn klasse_aus(s: &str) -> Option<u8> {
    s.split(|c: char| !c.is_ascii_digit()).filter_map(|z| z.parse().ok()).find(|k| (5..=13).contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stichpunkte_werden_themen() {
        assert_eq!(themen_vorschlag(" Winkel ", "Bitte alles erklären.\nMit Beispielen."), ["Winkel"]);
        assert_eq!(themen_vorschlag("Winkel", "Wichtig sind:\n- Stufenwinkel\n• Nebenwinkel\n2. Wechselwinkel\n-\n1.5 cm sind egal\n1848. Revolution"), ["Winkel: Stufenwinkel", "Winkel: Nebenwinkel", "Winkel: Wechselwinkel"]);
        assert_eq!(themen_vorschlag("ä", &format!("- {}", "ö".repeat(500)))[0].chars().count(), 200);
    }

    #[test]
    fn klasse_wird_erkannt() {
        assert_eq!([klasse_aus("10b"), klasse_aus("Klasse 9"), klasse_aus("Mathe-LK 2, Klasse 12"), klasse_aus("Leistungskurs"), klasse_aus("2026")], [Some(10), Some(9), Some(12), None, None]);
    }

    #[test]
    fn kuerzel_passen_zur_schnittstelle() {
        for s in AnfrageStand::ALLE { assert_eq!((serde_json::to_string(&s).unwrap(), AnfrageStand::aus(s.kuerzel())), (format!("\"{}\"", s.kuerzel()), Some(s))); }
    }
}
