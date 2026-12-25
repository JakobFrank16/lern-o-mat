//! Probearbeit als PDF mit Platz zum Schreiben, zum Ausdrucken oder für Notiz-Apps wie GoodNotes und OneNote.
use gemeinsam::{Aufgabe, Bearbeitung};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point};
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, TextDirection};

/// DejaVu enthält auch Formelzeichen wie √, ² und Δ (Lizenz: schrift/LIZENZ.txt).
static NORMAL: &[u8] = include_bytes!("../schrift/DejaVuSans.ttf");
static FETT: &[u8] = include_bytes!("../schrift/DejaVuSans-Bold.ttf");

// A4 in Punkt
const BREITE: f32 = 595.28;
const HOEHE: f32 = 841.89;
const RAND: f32 = 48.0;
const UNTEN: f32 = HOEHE - 54.0;
/// Karo mit 5 mm und Linien mit 9 mm Abstand
const KARO: f32 = 14.17;
const LINIE: f32 = 25.5;

enum Zeichen { Text { x: f32, y: f32, groesse: f32, fett: bool, grau: bool, text: String }, Strich([f32; 4]) }

struct Satz<'a> { seiten: Vec<Vec<Zeichen>>, y: f32, normal: ttf_parser::Face<'a>, fett: ttf_parser::Face<'a> }

impl Satz<'_> {
    fn breite(&self, text: &str, groesse: f32, fett: bool) -> f32 {
        let f = if fett { &self.fett } else { &self.normal };
        text.chars().map(|c| f32::from(f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).unwrap_or(1200))).sum::<f32>() * groesse / f32::from(f.units_per_em())
    }

    fn setze(&mut self, x: f32, groesse: f32, fett: bool, grau: bool, text: &str) {
        let y = self.y;
        self.seiten.last_mut().unwrap().push(Zeichen::Text { x, y, groesse, fett, grau, text: text.into() });
    }

    fn strich(&mut self, s: [f32; 4]) { self.seiten.last_mut().unwrap().push(Zeichen::Strich(s)); }

    fn neue_seite(&mut self) { self.seiten.push(vec![]); self.y = RAND + 14.0; }

    /// Bricht Text in Zeilen um. Absätze bleiben, zu lange Wörter werden geteilt.
    fn umbruch(&self, text: &str, groesse: f32, fett: bool) -> Vec<String> {
        let platz = BREITE - 2.0 * RAND;
        let mut aus = vec![];
        for absatz in text.lines().map(str::trim).filter(|a| !a.is_empty()) {
            let mut zeile = String::new();
            for wort in absatz.split_whitespace() {
                let probe = if zeile.is_empty() { wort.to_string() } else { format!("{zeile} {wort}") };
                if self.breite(&probe, groesse, fett) <= platz { zeile = probe; continue; }
                if !zeile.is_empty() { aus.push(std::mem::take(&mut zeile)); }
                for c in wort.chars() {
                    zeile.push(c);
                    if self.breite(&zeile, groesse, fett) > platz { zeile.pop(); aus.push(std::mem::replace(&mut zeile, c.to_string())); }
                }
            }
            aus.push(zeile);
        }
        aus
    }

    fn absatz(&mut self, text: &str, groesse: f32, fett: bool, grau: bool) {
        for z in self.umbruch(text, groesse, fett) {
            if self.y > UNTEN - 10.0 { self.neue_seite(); }
            self.setze(RAND, groesse, fett, grau, &z);
            self.y += groesse * 1.5;
        }
    }

    fn aufgabe(&mut self, nr: usize, a: &Aufgabe, karo: bool) {
        let kopf = format!("Aufgabe {nr}");
        let hoehe = 20.0 + self.umbruch(&a.text, 11.0, false).len() as f32 * 16.5;
        // Aufgabe und Anfang der Antwort bleiben zusammen, wenn sie auf eine Seite passen.
        if self.y + hoehe + 110.0 > UNTEN && self.y > RAND + 20.0 { self.neue_seite(); }
        self.setze(RAND, 13.0, true, false, &kopf);
        let punkte = format!("{}  ____ / {} {}", ["", "leicht", "mittel", "schwer"][usize::from(a.stufe.min(3))], a.punkte, if a.punkte == 1 { "Punkt" } else { "Punkte" });
        let x = BREITE - RAND - self.breite(&punkte, 10.0, false);
        self.setze(x, 10.0, false, true, &punkte);
        self.y += 20.0;
        self.absatz(&a.text, 11.0, false, false);
        let abstand = if karo { KARO } else { LINIE };
        let mut reihen = if karo { (a.punkte * 3 + 5).min(48) } else { (a.punkte * 2 + 1).min(24) };
        while reihen > 0 {
            let passt = ((UNTEN - self.y) / abstand) as u32;
            if passt < 3 {
                self.neue_seite();
                self.setze(RAND, 11.0, true, true, &format!("{kopf}, Fortsetzung"));
                self.y += 10.0;
                continue;
            }
            let n = reihen.min(passt);
            let (oben, unten) = (self.y, self.y + n as f32 * abstand);
            // Nur ganze Kästchen
            let spalten = ((BREITE - 2.0 * RAND) / KARO) as u32;
            let rechts = if karo { RAND + spalten as f32 * KARO } else { BREITE - RAND };
            for i in u32::from(!karo)..=n { let y = oben + i as f32 * abstand; self.strich([RAND, y, rechts, y]); }
            if karo { for i in 0..=spalten { let x = RAND + i as f32 * KARO; self.strich([x, oben, x, unten]); } }
            self.y = unten;
            reihen -= n;
        }
        self.y += 34.0;
    }
}

/// `karo`: kariert statt liniert, für Fächer mit Rechnungen.
pub fn probearbeit(b: &Bearbeitung, fach: &str, karo: bool) -> Result<Vec<u8>, String> {
    let gesicht = |d| ttf_parser::Face::parse(d, 0).map_err(|e| e.to_string());
    let mut s = Satz { seiten: vec![vec![]], y: RAND + 12.0, normal: gesicht(NORMAL)?, fett: gesicht(FETT)? };
    s.absatz(&format!("Probearbeit: {}", b.thema), 17.0, true, false);
    let punkte: u32 = b.aufgaben.iter().map(|a| a.punkte).sum();
    s.absatz(&format!("{fach}, Klasse {} · etwa {} Minuten · {punkte} Punkte", b.klasse, b.minuten), 10.0, false, true);
    s.y += 12.0;
    s.setze(RAND, 11.0, false, false, "Name: ______________________________      Datum: ______________");
    s.y += 34.0;
    for (i, a) in b.aufgaben.iter().enumerate() { s.aufgabe(i + 1, a, karo); }

    let schrift = |d: &'static [u8]| Font::new(d.into(), 0).ok_or("Schrift fehlt".to_string());
    let (normal, fett) = (schrift(NORMAL)?, schrift(FETT)?);
    let mut d = krilla::Document::new();
    let zahl = s.seiten.len();
    let farbe = |g: u8| Some(Fill { paint: rgb::Color::new(g, g, g).into(), ..Default::default() });
    for (i, zeichen) in s.seiten.iter().enumerate() {
        let mut seite = d.start_page_with(PageSettings::from_wh(BREITE, HOEHE).ok_or("Seitengröße")?);
        let mut f = seite.surface();
        // Alle Linien zuerst und als ein Pfad: Das hält die Datei klein.
        let mut p = PathBuilder::new();
        for z in zeichen { if let Zeichen::Strich([x1, y1, x2, y2]) = z { p.move_to(*x1, *y1); p.line_to(*x2, *y2); } }
        if let Some(p) = p.finish() {
            f.set_fill(None);
            f.set_stroke(Some(Stroke { paint: rgb::Color::new(178, 192, 212).into(), width: 0.5, ..Default::default() }));
            f.draw_path(&p);
            f.set_stroke(None);
        }
        for z in zeichen { if let Zeichen::Text { x, y, groesse, fett: dick, grau, text } = z {
            f.set_fill(farbe(if *grau { 95 } else { 20 }));
            f.draw_text(Point::from_xy(*x, *y), if *dick { fett.clone() } else { normal.clone() }, *groesse, text, false, TextDirection::LeftToRight);
        } }
        f.set_fill(farbe(95));
        f.draw_text(Point::from_xy(RAND, HOEHE - 28.0), normal.clone(), 9.0, &format!("Seite {} von {zahl} · Schreib jede Antwort unter ihre Aufgabe.", i + 1), false, TextDirection::LeftToRight);
        f.finish();
        seite.finish();
    }
    d.finish().map_err(|e| format!("{e:?}"))
}
