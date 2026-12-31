//! Themen eines Lernzettels: welche Zeilen der Aufschriebe dazugehören und wann zwei Titel dasselbe meinen.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Zusammenhängende Zeilen einer Seite, `von` bis ausschließlich `bis`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Textteil {
    pub seite: i64,
    pub von: usize,
    pub bis: usize,
    /// So viele Zeilen hatte die Seite beim Zuordnen. Stimmt das nicht mehr, hat jemand den Text geändert, und es zählt die ganze Seite.
    pub zeilen: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Thema {
    pub titel: String,
    pub seiten: Vec<i64>,
    /// Was von den Seiten dazugehört. Fehlt eine Seite hier, zählt sie ganz.
    #[serde(default)]
    pub teile: Vec<Textteil>,
}

impl Thema {
    /// Ohne Internet braucht ein Thema Aufschriebe, sonst gibt es nichts zu schreiben.
    pub fn geht(&self, internet: bool) -> bool { internet || !self.seiten.is_empty() }

    /// Der Text aus den Aufschrieben zu diesem Thema.
    pub fn stoff<'a>(&self, texte: impl IntoIterator<Item = (i64, &'a str)>) -> String {
        texte.into_iter().filter(|(s, _)| self.seiten.contains(s)).map(|(s, text)| {
            let zeilen: Vec<&str> = text.lines().collect();
            let teile: Vec<&Textteil> = self.teile.iter().filter(|t| t.seite == s).collect();
            if teile.is_empty() || teile.iter().any(|t| t.zeilen != zeilen.len() || t.von >= t.bis || t.bis > zeilen.len()) { return text.to_string(); }
            teile.iter().map(|t| zeilen[t.von..t.bis].join("\n")).collect::<Vec<_>>().join("\n\n")
        }).collect::<Vec<_>>().join("\n\n")
    }
}

/// Woran man denselben Titel erkennt: Großschreibung, Artikel, Endungen und Schreibweisen wie Photo und Foto zählen nicht.
pub fn thema_schluessel(titel: &str) -> String {
    let klein = titel.to_lowercase().replace("ph", "f").replace("1.", "erster ").replace("2.", "zweiter ");
    klein.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !matches!(*w, "der" | "die" | "das" | "des" | "dem" | "den" | "ein" | "eine")).map(|w| {
        let n = w.chars().count();
        if n < 5 { return w.to_string(); }
        let stamm = ["en", "er", "es", "e", "n", "s"].iter().find_map(|e| w.strip_suffix(e)).unwrap_or(w);
        if stamm.chars().count() >= 4 { stamm.to_string() } else { w.to_string() }
    }).collect::<Vec<_>>().join(" ")
}

/// Trennt Titel, die nur einmal vorkommen, von denen, die sich wiederholen. Der erste zählt, so wie er dasteht.
pub fn ohne_doppelte(titel: &[String]) -> (Vec<String>, Vec<String>) {
    let mut da = BTreeSet::new();
    titel.iter().cloned().partition(|t| da.insert(thema_schluessel(t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gleiche_titel() {
        for (a, b) in [("Fotosynthese", "Photosynthese"), ("Die Zelle", "Zellen"), ("Enzym", "Enzyme"), ("1. Weltkrieg", "Erster Weltkrieg"), ("zellatmung.", "Zellatmung")] { assert_eq!(thema_schluessel(a), thema_schluessel(b), "{a} = {b}"); }
        for (a, b) in [("Erster Weltkrieg", "Zweiter Weltkrieg"), ("Lichtreaktion", "Dunkelreaktion"), ("Zelle", "Zellatmung"), ("Meiose", "Mitose"), ("Satz des Pythagoras", "Satz des Thales"), ("Lineare Funktionen", "Quadratische Funktionen")] { assert_ne!(thema_schluessel(a), thema_schluessel(b), "{a} ≠ {b}"); }
        let t = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(ohne_doppelte(&t(&["Photosynthese", "Enzyme", "Fotosynthese"])), (t(&["Photosynthese", "Enzyme"]), t(&["Fotosynthese"])));
    }

    #[test]
    fn nur_die_passenden_zeilen() {
        let teil = |von, bis| Textteil { seite: 1, von, bis, zeilen: 5 };
        let mut t = Thema { titel: "A".into(), seiten: vec![1, 2], teile: vec![teil(0, 2), teil(4, 5)] };
        let texte = |eins: &'static str| [(1, eins), (2, "ganz"), (3, "fremd")];
        assert_eq!(t.stoff(texte("a\nb\nc\nd\ne")), "a\nb\n\ne\n\nganz");
        assert_eq!(t.stoff(texte("a\nb\nc")), "a\nb\nc\n\nganz", "nach einer Änderung zählt die ganze Seite");
        t.seiten.clear();
        assert!(t.stoff(texte("a")).is_empty() && !t.geht(false) && t.geht(true));
    }
}
