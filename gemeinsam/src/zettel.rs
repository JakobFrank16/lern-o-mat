//! Lernzettel, Fragen und Probearbeiten. Das Lesen verzeiht, was lokale Modelle ungenau liefern.
use crate::stichpunkte::{Art, art};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Liste aus Texten; nimmt auch einen durchgehenden Text und teilt ihn in Absätze.
pub(crate) fn texte<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(als_texte(&Value::deserialize(d)?))
}

fn als_texte(v: &Value) -> Vec<String> {
    let roh: Vec<String> = match v {
        Value::Null => vec![],
        Value::String(s) => absaetze(s),
        Value::Array(a) => a.iter().map(als_text).collect(),
        Value::Object(o) => o.iter().map(|(k, w)| format!("{k}: {}", als_text(w))).collect(),
        andere => vec![andere.to_string()],
    };
    roh.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

pub(crate) fn als_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Null => String::new(),
        Value::Object(o) => o.values().map(als_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(": "),
        Value::Array(a) => a.iter().map(als_text).collect::<Vec<_>>().join(", "),
        andere => andere.to_string(),
    }
}

pub(crate) fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(als_text(&Value::deserialize(d)?))
}

fn zeilen<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<String>>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(a) => a.iter().map(|z| match z {
            Value::Array(zellen) => zellen.iter().map(als_text).collect(),
            Value::Object(o) => o.values().map(als_text).collect(),
            andere => vec![als_text(andere)],
        }).collect(),
        _ => vec![],
    })
}

/// Teilt an Zeilenumbrüchen, sonst zu lange Texte nach etwa zwei Sätzen.
fn absaetze(s: &str) -> Vec<String> {
    let teile: Vec<String> = s.lines().map(str::trim).filter(|z| !z.is_empty()).map(String::from).collect();
    if teile.len() != 1 || teile[0].chars().count() < 240 {
        return teile;
    }
    let mut aus = vec![String::new()];
    for satz in teile[0].split_inclusive(". ") {
        if aus.last().is_some_and(|a| a.chars().count() > 160) {
            aus.push(String::new());
        }
        aus.last_mut().unwrap().push_str(satz);
    }
    aus
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GrafikTyp {
    Ablauf,
    Zeitstrahl,
    #[default]
    Mindmap,
    Vergleich,
    Kreislauf,
    /// Figuren oder Begriffe mit beschrifteten Pfeilen.
    Beziehungen,
    Saeulen,
    Linien,
    /// Schaubild aus Termen in x.
    Funktion,
    /// Kraftpfeile an einem Körper.
    Kraefte,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kante {
    #[serde(deserialize_with = "text")]
    pub von: String,
    #[serde(deserialize_with = "text")]
    pub zu: String,
    #[serde(deserialize_with = "text")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wert {
    #[serde(deserialize_with = "text")]
    pub name: String,
    #[serde(deserialize_with = "zahl")]
    pub wert: f64,
    /// Nur bei Kräften: oben, unten, links, rechts, auch kombiniert.
    #[serde(deserialize_with = "text")]
    pub richtung: String,
}

fn zahl<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => s.trim().replace(',', ".").split_whitespace().next().and_then(|z| z.parse().ok()).unwrap_or(f64::NAN),
        _ => f64::NAN,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grafik {
    pub typ: GrafikTyp,
    #[serde(deserialize_with = "text")]
    pub titel: String,
    #[serde(deserialize_with = "text")]
    pub mitte: String,
    #[serde(deserialize_with = "texte")]
    pub punkte: Vec<String>,
    /// Eine leere erste Überschrift darf fehlen, siehe `kopf`.
    #[serde(deserialize_with = "texte")]
    pub spalten: Vec<String>,
    #[serde(deserialize_with = "zeilen")]
    pub zeilen: Vec<Vec<String>>,
    pub kanten: Vec<Kante>,
    pub werte: Vec<Wert>,
    #[serde(deserialize_with = "text")]
    pub x_achse: String,
    #[serde(deserialize_with = "text")]
    pub y_achse: String,
    #[serde(deserialize_with = "texte")]
    pub terme: Vec<String>,
    #[serde(deserialize_with = "zahl")]
    pub x_von: f64,
    #[serde(deserialize_with = "zahl")]
    pub x_bis: f64,
}

/// Grafik zu einem Erklärschritt (ab 0).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Abbildung { pub schritt: usize, pub grafik: Grafik }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Beispiel { pub schritt: usize, pub text: String }

/// Lernstoff nach einem Muster aus `ki/muster.json`. Wie er aussieht, steht in `muster.rs`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Darstellung {
    /// Kennung im Katalog.
    pub muster: String,
    pub name: String,
    pub titel: String,
    /// Passt zu diesem Erklärschritt (ab 0).
    pub schritt: usize,
    /// Felder wie im Katalog.
    pub daten: Value,
    /// Nur beim Muster „bild“.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bild: Option<Bildnachweis>,
}

/// Woher ein Bild kommt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bildherkunft {
    /// Fertig aus Wikipedia, mit freier Lizenz.
    #[default]
    Wikipedia,
    /// Vom Admin: eigenes Bild oder eine Zeichnung aus dem Heft.
    Eigen,
    /// Von der KI gemalt, weil es nichts Fertiges gab.
    Gemalt,
}

/// Wo ein Teil im Bild ist, in Prozent der Breite und Höhe. Mit Breite und Höhe verdeckt die Stelle einen gedruckten Namen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bildpunkt { pub name: String, pub x: f32, pub y: f32, pub b: f32, pub h: f32 }

/// So viele Stellen kann ein Bild haben, mehr passen nicht in eine Aufgabe.
pub const BILDPUNKTE: usize = 8;

impl Bildpunkt {
    pub fn gueltig(&self) -> bool {
        let drin = |x: f32| (0.0..=100.0).contains(&x);
        !self.name.trim().is_empty() && self.name.chars().count() <= 60 && [self.x, self.y, self.b, self.h, self.x + self.b, self.y + self.h].into_iter().all(drin)
    }
}

/// Ein Bild im Lernzettel. Freie Lizenzen verlangen Urheber und Link.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bildnachweis {
    pub id: i64,
    pub titel: String,
    pub urheber: String,
    pub lizenz: String,
    pub lizenz_url: String,
    /// Seite, auf der das Bild beschrieben ist.
    pub seite: String,
    /// Wofür die Nummern im Bild stehen, wenn es welche hat.
    pub hinweis: String,
    pub herkunft: Bildherkunft,
    /// Wo die Teile sind, vom Admin angetippt. Daraus wird eine Aufgabe zum Beschriften.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub punkte: Vec<Bildpunkt>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frage {
    /// Fortlaufend im Zettel, bleibt gleich, solange der Zettel lebt.
    pub id: u32,
    /// 1 leicht, 2 mittel, 3 schwer
    pub stufe: u8,
    #[serde(deserialize_with = "text")]
    pub frage: String,
    #[serde(deserialize_with = "text")]
    pub antwort: String,
    #[serde(deserialize_with = "texte")]
    pub falsch: Vec<String>,
}

impl Frage {
    pub fn brauchbar(&self) -> bool {
        let gleich = |a: &str, b: &str| normal(a) == normal(b);
        !self.frage.is_empty()
            && !self.antwort.is_empty()
            && self.falsch.len() >= 2
            && !self.falsch.iter().any(|f| gleich(f, &self.antwort))
            && !gleich(&self.falsch[0], &self.falsch[1])
    }
}

/// Teilt „Stichwort: Erklärung“. Ohne kurzes Stichwort vorn bleibt der Text ganz.
pub fn stichwort(s: &str) -> (Option<&str>, &str) {
    match s.split_once(": ") { Some((w, t)) if (2..=50).contains(&w.trim().chars().count()) && !t.trim().is_empty() => (Some(w.trim()), t.trim()), _ => (None, s) }
}

/// Für den Vergleich, ob zwei Texte dasselbe sagen: nur Buchstaben und Ziffern, klein.
pub fn normal(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Anfänge der längeren Wörter: So zählen „Verwandte“ und „Verwandten“ als gleich.
fn anfaenge(s: &str) -> std::collections::BTreeSet<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3).map(|w| w.to_lowercase().chars().take(6).collect()).collect()
}

/// Fragen zwei Sätze fast dasselbe? Verglichen werden die Anfänge der Inhaltswörter.
/// Fragefloskeln und Wörter aus dem Thema zählen nicht, die kommen überall vor.
pub fn aehnlich(a: &str, b: &str, thema: &str) -> bool {
    const FLOSKELN: &[&str] = &["welche", "welch", "warum", "wieso", "worum", "wofür", "wodurc", "rolle", "spielt", "spiele", "funkti", "bedeut", "haben", "wird", "werden", "wurde", "eine", "einem", "einen",
        "einer", "eines", "dass", "nicht", "oder", "sich", "beim", "zwisch", "gibt", "sind", "sein", "seine", "ihre", "ihren", "nach", "nennt", "versch", "diese", "dieser", "durch", "über", "wichti", "typisc"];
    let thema = anfaenge(thema);
    let woerter = |s: &str| anfaenge(s).into_iter().filter(|w| !FLOSKELN.contains(&w.as_str()) && !thema.contains(w)).collect::<std::collections::BTreeSet<_>>();
    let (a, b) = (woerter(a), woerter(b));
    let (gemeinsam, kurz, lang) = (a.intersection(&b).count(), a.len().min(b.len()), a.len().max(b.len()));
    // Gemessen an der kürzeren Frage: Ein angehängter Nebensatz macht noch keine neue.
    if kurz >= 2 { gemeinsam * 4 >= kurz * 3 } else { gemeinsam == 1 && lang == 1 }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inhalt {
    #[serde(deserialize_with = "text")]
    pub ueberblick: String,
    /// Zeilen im Aufbau von `stichpunkte`.
    #[serde(deserialize_with = "texte")]
    pub kernpunkte: Vec<String>,
    #[serde(deserialize_with = "texte")]
    pub begriffe: Vec<String>,
    #[serde(deserialize_with = "texte")]
    pub erklaerschritte: Vec<String>,
    /// Übersichtsgrafik älterer Zettel; neue haben Abbildungen an den Schritten.
    pub grafik: Grafik,
    pub abbildungen: Vec<Abbildung>,
    pub beispiele: Vec<Beispiel>,
    pub muster: Vec<Darstellung>,
    #[serde(deserialize_with = "text")]
    pub hinweis: String,
    pub fragen: Vec<Frage>,
    /// Seiten aus dem Internet, auf denen das Kapitel beruht oder mit denen es verglichen wurde.
    pub quellen: Vec<Quelle>,
    /// Was beim Vergleich mit den Quellen auffiel oder sich nicht prüfen ließ.
    #[serde(deserialize_with = "texte")]
    pub pruefung: Vec<String>,
    /// Laut Bildungsplan wichtig, steht aber nicht in den Aufschrieben. Gehört nicht zum eigentlichen Zettel.
    #[serde(deserialize_with = "texte")]
    pub empfehlungen: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quelle {
    pub titel: String,
    pub url: String,
    /// Institution oder Website. Leer bei älteren Zetteln, die nur Wikipedia kannten.
    pub herausgeber: String,
    /// Veröffentlicht oder zuletzt geändert, wie es die Seite angibt; leer, wenn sie nichts angibt.
    pub datum: String,
    pub abgerufen: String,
    /// Nur Bildungsplan: die benutzte Fassung.
    pub fassung: String,
}

impl Quelle {
    pub fn wikipedia(&self) -> bool { self.url.starts_with("https://de.wikipedia.org/") }

    /// Alles außer Titel und Adresse, für das Quellenverzeichnis.
    pub fn angaben(&self) -> String {
        let mut t = vec![];
        if self.wikipedia() { t.push("Wikipedia, CC BY-SA 4.0, gekürzt und umformuliert, keine geprüfte Fachquelle".to_string()) } else if !self.herausgeber.is_empty() { t.push(self.herausgeber.clone()) }
        if !self.fassung.is_empty() { t.push(self.fassung.clone()) }
        if !self.datum.is_empty() { t.push(format!("Stand: {}", self.datum)) }
        if !self.abgerufen.is_empty() { t.push(format!("abgerufen am {}", self.abgerufen)) }
        t.join(" · ")
    }
}


impl Inhalt {
    pub fn pruefe(&self) -> Result<(), &'static str> {
        if self.ueberblick.is_empty() {
            return Err("Überblick fehlt");
        }
        if crate::stichpunkte::aussagen(&self.kernpunkte).len() < 3 {
            return Err("zu wenige Kernpunkte");
        }
        if self.erklaerschritte.is_empty() {
            return Err("Erklärung fehlt");
        }
        Ok(())
    }

    /// Übersicht aus den Begriffen, ohne KI: So hat jedes Thema wenigstens eine Grafik.
    pub fn uebersicht(&self, thema: &str) -> Option<Grafik> {
        if self.grafik.brauchbar() || self.abbildungen.len() + self.muster.len() > 1 || self.abbildungen.iter().any(|a| a.grafik.typ == GrafikTyp::Mindmap) { return None; }
        let kurz = |v: &[String]| { let mut w: Vec<String> = v.iter().filter_map(|x| stichwort(x).0.map(String::from)).filter(|x| x.chars().count() <= 40).collect(); w.dedup(); w.truncate(8); w };
        let von = |a: Art| -> Vec<String> { self.kernpunkte.iter().map(|z| art(z)).filter(|x| x.0 == a).map(|x| x.1.replace("**", "")).collect() };
        let (b, abschnitte, k) = (kurz(&self.begriffe), von(Art::Titel).into_iter().filter(|t| t.chars().count() <= 40).take(8).collect::<Vec<_>>(), kurz(&von(Art::Punkt)));
        let punkte = if b.len() >= 3 { b } else if abschnitte.len() >= 3 { abschnitte } else { k };
        if punkte.len() < 3 { return None; }
        let mitte = if thema.chars().count() > 45 { thema.chars().take(43).chain(['…']).collect() } else { thema.to_string() };
        let g = Grafik { typ: GrafikTyp::Mindmap, titel: "Darum geht es".into(), mitte, punkte, ..Default::default() };
        g.brauchbar().then_some(g)
    }

    /// Zu welchem Erklärschritt ein Text gehört. None, wenn höchstens ein Wort übereinstimmt. Bei Gleichstand der spätere.
    pub fn schritt_zu(&self, text: &str) -> Option<u32> {
        let w = anfaenge(text);
        self.erklaerschritte.iter().enumerate().map(|(i, s)| (anfaenge(s).intersection(&w).count(), i as u32)).filter(|x| x.0 >= 2).max().map(|x| x.1)
    }

    /// Welcher Erklärschritt eine Frage beantwortet, in der Reihenfolge der Fragen. Der Lernpfad fragt damit nur ab, was schon erklärt ist.
    pub fn schritt_je_frage(&self) -> Vec<u32> {
        let n = self.erklaerschritte.len().max(1);
        let schritte: Vec<_> = self.erklaerschritte.iter().map(|s| anfaenge(s)).collect();
        let punkte: Vec<Vec<usize>> = self.fragen.iter().map(|f| {
            let w = anfaenge(&format!("{} {}", f.frage, f.antwort));
            (0..n).map(|s| schritte.get(s).map_or(0, |x| x.intersection(&w).count())).collect()
        }).collect();
        // Bei Gleichstand der spätere Schritt: Dann ist sicher alles Nötige erklärt.
        let mut aus: Vec<usize> = punkte.iter().map(|p| if p.iter().all(|x| *x == 0) { n - 1 } else { (0..n).max_by_key(|s| (p[*s], *s)).unwrap_or(0) }).collect();
        // Kein Schritt ohne Frage: Er bekommt die passendste von einem späteren oder vollen Schritt.
        for s in 0..n {
            if aus.contains(&s) { continue; }
            let frei = (0..aus.len()).filter(|i| aus.iter().filter(|x| **x == aus[*i]).count() >= 2).max_by_key(|i| (punkte[*i].get(s).copied(), aus.iter().filter(|x| **x == aus[*i]).count()));
            if let Some(i) = frei { aus[i] = s; }
        }
        aus.into_iter().map(|s| s as u32).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aufgabe {
    #[serde(deserialize_with = "text")]
    pub text: String,
    #[serde(deserialize_with = "punkte")]
    pub punkte: u32,
    /// Leer, solange die Arbeit nicht abgegeben ist.
    #[serde(deserialize_with = "text", alias = "lösung")]
    pub loesung: String,
    /// 1 leicht, 2 mittel, 3 schwer; 0 bei älteren Arbeiten.
    #[serde(deserialize_with = "stufe")]
    pub stufe: u8,
    #[serde(deserialize_with = "text")]
    pub thema: String,
    /// Kapitel, aus dem die Aufgabe stammt; 0 bei älteren Arbeiten.
    #[serde(skip_serializing_if = "null")]
    pub kapitel: i64,
    /// Gehört als Teilaufgabe zur Aufgabe davor.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub teil: bool,
    /// Überschrift, Material und Abbildung stehen bei der ersten Teilaufgabe und gelten für alle.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub titel: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub material: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grafik: Option<Grafik>,
    /// Ein echtes Bild zum Beschriften. Die Namen der Stellen sind leer, sie wären die Lösung.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bild: Option<Bildnachweis>,
    pub form: crate::aufgaben::Form,
    /// Erwartungshorizont freier Aufgaben: je Punkt eine Zeile. Leer bis zur Abgabe.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub erwartung: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tipp: String,
}

fn null(n: &i64) -> bool { *n == 0 }

fn stufe<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> { Ok(punkte(d)?.min(3) as u8) }

/// Welche Stufen ein Thema in der Probearbeit bekommt. Jedes Thema kommt vor, und zusammen kommen alle Stufen vor.
pub fn stufen_fuer(thema: usize, themen: usize) -> &'static [u8] {
    match (themen, thema % 3) {
        (0 | 1, _) => &[1, 1, 2, 2, 3, 3],
        (2 | 3, _) => &[1, 2, 3],
        (4 | 5, 0) => &[1, 2],
        (4 | 5, 1) => &[2, 3],
        (4 | 5, _) => &[1, 3],
        (_, 0) => &[1],
        (_, 1) => &[2],
        _ => &[3],
    }
}

/// Setzt aus den Probearbeiten mehrerer Lernzettel eine zusammen. Leichtes steht vorn, Teilaufgaben bleiben beisammen.
pub fn ganze_arbeit(arbeiten: Vec<Vec<Aufgabe>>) -> Vec<Aufgabe> {
    let mut themen: Vec<Vec<Vec<Aufgabe>>> = vec![];
    for arbeit in arbeiten {
        let ab = themen.len();
        for g in crate::aufgaben::gruppen(&arbeit) {
            let g = arbeit[g].to_vec();
            match themen[ab..].iter_mut().find(|t| t[0][0].thema == g[0].thema) { Some(t) => t.push(g), None => themen.push(vec![g]) }
        }
    }
    let n = themen.len();
    let schwer = |g: &[Aufgabe]| g.iter().map(|a| a.stufe).max().unwrap_or(0);
    let mut aus = vec![];
    for (i, mut da) in themen.into_iter().enumerate() {
        for s in stufen_fuer(i, n) {
            // Fehlt die Stufe, die nächstliegende.
            let Some(k) = (0..da.len()).min_by_key(|k| schwer(&da[*k]).abs_diff(*s)) else { break };
            aus.push(da.remove(k));
        }
    }
    aus.sort_by_key(|g| schwer(g));
    aus.into_iter().flatten().collect()
}

/// Punkte je Thema: (Thema, erreicht, möglich). Aufgaben ohne eingetragene Punkte zählen nicht mit.
pub fn auswertung(aufgaben: &[Aufgabe], punkte: &[Option<f64>], sonst: &str) -> Vec<(String, f64, u32)> {
    let mut aus = Vec::<(String, f64, u32)>::new();
    for (a, p) in aufgaben.iter().zip(punkte) {
        let Some(p) = p else { continue };
        let thema = if a.thema.is_empty() { sonst } else { &a.thema };
        match aus.iter_mut().find(|x| x.0 == thema) { Some(x) => { x.1 += p; x.2 += a.punkte } None => aus.push((thema.into(), *p, a.punkte)) }
    }
    aus
}

/// Ab drei Vierteln der Punkte sitzt ein Thema.
pub fn sitzt(erreicht: f64, moeglich: u32) -> bool { erreicht >= 0.75 * f64::from(moeglich) }

/// Bearbeitungszeit aus den Punkten, auf 5 Minuten gerundet.
pub fn minuten(aufgaben: &[Aufgabe]) -> u32 {
    let p: u32 = aufgaben.iter().map(|a| a.punkte).sum();
    ((p * 11 / 10).div_ceil(5) * 5).clamp(20, 180)
}

pub(crate) fn punkte<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u32,
        Value::String(s) => s.split_whitespace().next().and_then(|z| z.parse().ok()).unwrap_or(0),
        _ => 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arbeit_hat_alle_themen_und_stufen() {
        for themen in 3..12 {
            let mut da = std::collections::BTreeSet::<u8>::new();
            for t in 0..themen { da.extend(stufen_fuer(t, themen)); }
            assert_eq!(da.len(), 3);
        }
        let a = |thema: &str, stufe| Aufgabe { thema: thema.into(), stufe, punkte: 4, ..Default::default() };
        // Gleichnamige Themen verschiedener Zettel bleiben getrennt.
        let g = ganze_arbeit(vec![vec![a("Inhalt", 1), a("Inhalt", 2), a("Inhalt", 3), a("Theater", 1), a("Theater", 2), a("Theater", 3)], vec![a("Inhalt", 1), a("Inhalt", 3), a("Optik", 2)], vec![]]);
        assert_eq!(g.len(), 7, "4 Themen, je höchstens 2, Optik hat nur eine");
        assert!(g.windows(2).all(|p| p[0].stufe <= p[1].stufe) && [1, 2, 3].iter().all(|s| g.iter().any(|a| a.stufe == *s)) && g.iter().any(|a| a.thema == "Optik"));
        assert_eq!(minuten(&g), 30);
        let w = auswertung(&[a("X", 1), a("", 2), a("X", 3), a("Y", 1)], &[Some(4.0), Some(1.0), Some(2.0), None], "Rest");
        assert_eq!(w, [("X".to_string(), 6.0, 8), ("Rest".to_string(), 1.0, 4)]);
        assert!(sitzt(6.0, 8) && !sitzt(1.0, 4));
    }

    #[test]
    fn fragen_gehoeren_zum_erklaerten_schritt() {
        let f = |id, frage: &str, antwort: &str| Frage { id, frage: frage.into(), antwort: antwort.into(), ..Default::default() };
        let i = Inhalt {
            erklaerschritte: vec!["Drei Götter suchen einen guten Menschen.".into(), "Shen Te kauft einen Tabakladen.".into(), "Am Ende steht eine Gerichtsszene.".into()],
            fragen: vec![f(0, "Welchen Laden kauft sie?", "Einen Tabakladen"), f(1, "Wer sucht gute Menschen?", "Drei Götter"), f(2, "Was suchen die Götter?", "Einen guten Menschen"), f(3, "Unklar?", "Ja")],
            ..Default::default()
        };
        assert_eq!(i.schritt_je_frage(), [1, 0, 0, 2]);
        assert_eq!(Inhalt { fragen: i.fragen[..1].to_vec(), ..Default::default() }.schritt_je_frage(), [0]);
        let knapp = Inhalt { fragen: i.fragen[1..3].to_vec(), ..i.clone() }.schritt_je_frage();
        assert!(knapp.contains(&0) && knapp.iter().any(|s| *s > 0), "{knapp:?}");
    }

    #[test]
    fn jedes_thema_bekommt_eine_uebersicht() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut i = Inhalt { begriffe: t(&["ATP: Energieträger", "Glucose: Traubenzucker", "Mitochondrium: Kraftwerk der Zelle", "ohne Doppelpunkt"]), ..Default::default() };
        assert_eq!(i.uebersicht("Zellatmung").unwrap().punkte, ["ATP", "Glucose", "Mitochondrium"]);
        assert!(i.uebersicht(&"sehr langes Thema ".repeat(5)).unwrap().svg().is_some());
        i.abbildungen = vec![Abbildung::default(), Abbildung { schritt: 1, grafik: Grafik { typ: GrafikTyp::Ablauf, ..Default::default() } }];
        assert!(i.uebersicht("Zellatmung").is_none(), "genug eigene Grafiken");
        assert!(Inhalt { kernpunkte: t(&["Das ist ein Satz."]), ..Default::default() }.uebersicht("X").is_none());
        assert_eq!(stichwort("Um 12:30 Uhr"), (None, "Um 12:30 Uhr"));
    }

    #[test]
    fn aehnliche_fragen() {
        let gleich = |a, b| aehnlich(a, b, "Episches Theater");
        assert!(gleich("Warum erfindet Shen Te den Vetter Shui Ta?", "Warum erfindet Shen Te den Vetter Shui Ta, und was ist das Ergebnis?"));
        assert!(gleich("Welche Rolle spielt das Publikum im epischen Theater?", "Welche Funktion hat das Publikum im epischen Theater?"));
        assert!(!gleich("Welche Rolle spielt das Publikum im epischen Theater?", "Welche Rolle spielt die Musik im epischen Theater?"));
        assert!(!gleich("Was ist die Hauptstadt von Frankreich?", "Was ist die Hauptstadt von Spanien?"));
        assert!(!gleich("Welche Einheit hat die Kraft?", "Welche Einheit hat die Energie?"));
        assert!(!gleich("Warum?", "Wann?"));
    }

    #[test]
    fn erklaerung_als_text_wird_geteilt() {
        let i: Inhalt = serde_json::from_str(r#"{"erklaerschritte":"Erstens.\nZweitens.","begriffe":{"Fabel":"Handlung"},"kernpunkte":[1,{"a":"x"}]}"#).unwrap();
        assert_eq!(i.erklaerschritte, ["Erstens.", "Zweitens."]);
        assert_eq!(i.begriffe, ["Fabel: Handlung"]);
        assert_eq!(i.kernpunkte, ["1", "x"]);
        let lang = "Das ist ein Satz mit etwas Inhalt. ".repeat(20);
        assert!(absaetze(&lang).len() > 2);
    }

    #[test]
    fn unbrauchbare_fragen() {
        let f = |a: &str, x: &[&str]| Frage { frage: "?".into(), antwort: a.into(), falsch: x.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        assert!(f("a", &["b", "c"]).brauchbar());
        assert!(!f("a", &["A.", "c"]).brauchbar());
        assert!(!f("a", &["b"]).brauchbar());
        assert!(!f("a", &["b", "b"]).brauchbar());
    }

}
