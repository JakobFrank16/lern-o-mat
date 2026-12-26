//! Probearbeit als PDF mit Platz zum Schreiben, zum Ausdrucken oder für Notiz-Apps wie GoodNotes und OneNote.
use gemeinsam::{Aufgabe, AufgabenArt, Bearbeitung, Form, STUFEN, gruppen};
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

enum Zeichen {
    Text { x: f32, y: f32, groesse: f32, fett: bool, grau: bool, text: String },
    Strich([f32; 4]),
    /// Linienzug oder Fläche in Graustufen, für Kästchen und Abbildungen.
    Zug { punkte: Vec<(f32, f32)>, zu: bool, fuell: Option<u8>, rand: Option<(u8, f32)> },
}

/// Die Werte eines Attributs in unserem eigenen SVG, etwa `x="12.0"`.
fn attribut<'a>(tag: &'a str, name: &str) -> &'a str { tag.split_once(&format!(" {name}=\"")).and_then(|(_, r)| r.split_once('"')).map_or("", |x| x.0) }
fn wert(tag: &str, name: &str) -> f32 { attribut(tag, name).parse().unwrap_or(0.0) }
fn demaskiert(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&") }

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
    fn umbruch(&self, text: &str, groesse: f32, fett: bool, platz: f32) -> Vec<String> {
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

    fn platz(&mut self, hoehe: f32) { if self.y + hoehe > UNTEN && self.y > RAND + 20.0 { self.neue_seite(); } }

    fn absatz(&mut self, text: &str, groesse: f32, fett: bool, grau: bool) { self.absatz_ab(RAND, text, groesse, fett, grau, 1.5); }

    fn absatz_ab(&mut self, x: f32, text: &str, groesse: f32, fett: bool, grau: bool, abstand: f32) {
        for z in self.umbruch(text, groesse, fett, BREITE - RAND - x) {
            if self.y > UNTEN - 10.0 { self.neue_seite(); }
            self.setze(x, groesse, fett, grau, &z);
            self.y += groesse * abstand;
        }
    }

    fn zug(&mut self, punkte: Vec<(f32, f32)>, zu: bool, fuell: Option<u8>, rand: Option<(u8, f32)>) { self.seiten.last_mut().unwrap().push(Zeichen::Zug { punkte, zu, fuell, rand }); }
    fn rechteck(&mut self, x: f32, y: f32, b: f32, h: f32, fuell: Option<u8>, rand: Option<(u8, f32)>) { self.zug(vec![(x, y), (x + b, y), (x + b, y + h), (x, y + h)], true, fuell, rand); }

    /// Eine Zeile mit einem leeren Kästchen davor, zum Ankreuzen oder für Buchstaben und Zahlen.
    fn kasten_zeile(&mut self, x: f32, kasten: f32, text: &str) {
        let n = self.umbruch(text, 11.0, false, BREITE - RAND - x - kasten - 9.0).len() as f32;
        self.platz(n * 15.5 + 6.0);
        self.rechteck(x, self.y - 9.5, kasten, kasten.min(15.0), None, Some((60, 0.8)));
        self.absatz_ab(x + kasten + 9.0, text, 11.0, false, false, 1.4);
        self.y += 5.0;
    }

    /// So viel Platz braucht die Abbildung einer Aufgabe, damit ihr Auftrag auf derselben Seite steht.
    fn bildplatz(a: &Aufgabe) -> f32 {
        let Some(svg) = a.grafik.as_ref().and_then(|g| g.svg()) else { return 0.0 };
        let k: Vec<f32> = attribut(&svg, "viewBox").split(' ').filter_map(|z| z.parse().ok()).collect();
        match k[..] { [_, _, b, h] => h * (360.0 / b).min((HOEHE * 0.5) / h) + 12.0, _ => 0.0 }
    }

    /// Zeichnet unser eigenes SVG nach: Es kennt nur Rechtecke, Linien, Kreise, Vielecke und Text.
    fn abbildung(&mut self, svg: &str) {
        let kasten: Vec<f32> = attribut(svg, "viewBox").split(' ').filter_map(|z| z.parse().ok()).collect();
        let (Some(b), Some(h)) = (kasten.get(2).copied(), kasten.get(3).copied()) else { return };
        // Höchstens eine halbe Seite hoch.
        let m = (360.0 / b).min((HOEHE * 0.5) / h);
        self.platz(h * m + 12.0);
        let (x0, y0) = (RAND + (BREITE - 2.0 * RAND - b * m) / 2.0, self.y);
        let p = |x: f32, y: f32| (x0 + x * m, y0 + y * m);
        let mut rest = svg.split_once('>').map_or("", |x| x.1);
        while let Some((_, r)) = rest.split_once('<') {
            let Some((tag, danach)) = r.split_once('>') else { break };
            rest = danach;
            let klasse = attribut(tag, "class");
            let punkte = || attribut(tag, "points").split_whitespace().filter_map(|q| { let (x, y) = q.split_once(',')?; Some(p(x.parse().ok()?, y.parse().ok()?)) }).collect::<Vec<_>>();
            match tag.split([' ', '/']).next().unwrap_or("") {
                "rect" => {
                    let (o, u) = (p(wert(tag, "x"), wert(tag, "y")), (wert(tag, "width") * m, wert(tag, "height") * m));
                    let (fuell, rand) = match klasse { "g-schild" => (255, None), "g-mitte" => (232, Some((60, 0.9))), "g-saeule" => (170, None), _ => (255, Some((60, 0.9))) };
                    self.rechteck(o.0, o.1, u.0, u.1, Some(fuell), rand);
                }
                "line" => self.zug(vec![p(wert(tag, "x1"), wert(tag, "y1")), p(wert(tag, "x2"), wert(tag, "y2"))], false, None, Some((90, if klasse.starts_with("g-kurve") { 1.4 } else { 0.9 }))),
                "polyline" => self.zug(punkte(), false, None, Some((40, 1.4))),
                "polygon" => self.zug(punkte(), true, Some(60), None),
                "circle" => {
                    let r = wert(tag, "r");
                    self.zug((0..16).map(|i| { let w = std::f32::consts::TAU * i as f32 / 16.0; p(wert(tag, "cx") + r * w.cos(), wert(tag, "cy") + r * w.sin()) }).collect(), true, Some(60), None);
                }
                "text" => {
                    let text = demaskiert(danach.split_once('<').map_or("", |x| x.0));
                    let groesse = wert(tag, "font-size") * m;
                    let fett = klasse.contains("g-fett");
                    let (x, y) = p(wert(tag, "x"), wert(tag, "y"));
                    let weg = match attribut(tag, "text-anchor") { "middle" => 0.5, "end" => 1.0, _ => 0.0 } * self.breite(&text, groesse, fett);
                    self.seiten.last_mut().unwrap().push(Zeichen::Text { x: x - weg, y, groesse, fett, grau: false, text });
                }
                _ => {}
            }
        }
        self.y += h * m + 16.0;
    }

    /// Platz zum Schreiben, kariert oder liniert.
    fn felder(&mut self, kopf: &str, karo: bool, mut reihen: u32) {
        let abstand = if karo { KARO } else { LINIE };
        while reihen > 0 {
            let passt = ((UNTEN - self.y) / abstand) as u32;
            if passt < 3.min(reihen) {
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
    }

    fn rechts(&mut self, text: &str) { let x = BREITE - RAND - self.breite(text, 10.0, false); self.setze(x, 10.0, false, true, text); }

    /// Eine Hauptaufgabe mit Material, Abbildung und ihren Teilen.
    fn aufgabe(&mut self, nr: usize, teile: &[Aufgabe], karo: bool) {
        let punkte: u32 = teile.iter().map(|a| a.punkte).sum();
        let kopf = format!("Aufgabe {nr}");
        let erste = &teile[0];
        let zeilen = self.umbruch(&erste.material, 10.5, false, BREITE - 2.0 * RAND - 24.0).len() as f32;
        // Aufgabe und Anfang der Antwort bleiben zusammen, wenn sie auf eine Seite passen.
        self.platz((160.0 + zeilen * 15.0 + Self::bildplatz(erste)).min(620.0));
        self.setze(RAND, 13.0, true, false, &if erste.titel.is_empty() { kopf.clone() } else { format!("{kopf}: {}", erste.titel) });
        self.rechts(&format!("____ / {punkte} {}", if punkte == 1 { "Punkt" } else { "Punkte" }));
        self.y += 20.0;
        if !erste.material.is_empty() {
            let hoehe = zeilen * 15.0 + 14.0;
            self.platz(hoehe + 40.0);
            let oben = self.y - 11.0;
            if self.y + hoehe < UNTEN { self.rechteck(RAND, oben, BREITE - 2.0 * RAND, hoehe, Some(244), Some((200, 0.6))); }
            self.y += 4.0;
            for z in self.umbruch(&erste.material, 10.5, false, BREITE - 2.0 * RAND - 24.0) { if self.y > UNTEN - 10.0 { self.neue_seite(); } self.setze(RAND + 12.0, 10.5, false, false, &z); self.y += 15.0; }
            self.y += 16.0;
        }
        for (i, a) in teile.iter().enumerate() {
            let name = if teile.len() > 1 { format!("{nr}{}", char::from(b'a' + i as u8)) } else { nr.to_string() };
            self.teilaufgabe(&format!("Aufgabe {name}"), &if teile.len() > 1 { format!("{}) ", char::from(b'a' + i as u8)) } else { String::new() }, a, teile.len() > 1, karo);
        }
        self.y += 14.0;
    }

    fn teilaufgabe(&mut self, kopf: &str, buchstabe: &str, a: &Aufgabe, mit_punkten: bool, karo: bool) {
        let zeilen = self.umbruch(&format!("{buchstabe}{}", a.text), 11.0, false, BREITE - 2.0 * RAND - 50.0);
        self.platz(zeilen.len() as f32 * 16.5 + 80.0 + Self::bildplatz(a));
        for (i, z) in zeilen.iter().enumerate() {
            if self.y > UNTEN - 10.0 { self.neue_seite(); }
            self.setze(RAND, 11.0, false, false, z);
            if i == 0 && mit_punkten { self.rechts(&format!("__ / {} P.", a.punkte)); }
            self.y += 16.5;
        }
        self.y += 4.0;
        if let Some(svg) = a.grafik.as_ref().and_then(|g| g.svg()) { self.abbildung(&svg); }
        match &a.form {
            Form::Frei => self.felder(kopf, karo, if karo { (a.punkte * 3 + 5).min(48) } else { (a.punkte * 2 + 1).min(24) }),
            Form::Rechnen { einheit, .. } => {
                self.felder(kopf, true, 9);
                self.y += 24.0;
                self.setze(RAND, 11.0, true, false, &format!("Ergebnis: ____________________ {einheit}"));
                self.y += 8.0;
            }
            Form::Auswahl { optionen, mehrere, .. } => {
                if *mehrere { self.absatz("Mehrere Antworten sind richtig. Falsche Kreuze ziehen Punkte ab.", 9.5, false, true); self.y += 3.0; }
                self.y += 4.0;
                for o in optionen { self.kasten_zeile(RAND + 8.0, 11.0, o); }
            }
            Form::Zuordnen { links, rechts, .. } => {
                self.absatz("Schreib den passenden Buchstaben in jedes Kästchen.", 9.5, false, true);
                self.y += 2.0;
                self.absatz_ab(RAND + 8.0, &rechts.iter().enumerate().map(|(i, r)| format!("{}: {r}", char::from(b'A' + i as u8))).collect::<Vec<_>>().join("\n"), 10.5, false, false, 1.45);
                self.y += 8.0;
                for l in links { self.kasten_zeile(RAND + 8.0, 22.0, l); }
            }
            Form::Ordnen { schritte, .. } => {
                self.absatz("Nummeriere: 1 kommt zuerst.", 9.5, false, true);
                self.y += 6.0;
                for s in schritte { self.kasten_zeile(RAND + 8.0, 22.0, s); }
            }
            Form::Luecken { text, woerter, .. } => {
                self.y += 6.0;
                self.absatz_ab(RAND, &text.replace("[[]]", "__________________"), 11.0, false, false, 2.2);
                if !woerter.is_empty() { self.absatz(&format!("Wörter zur Auswahl: {}", woerter.join(", ")), 10.0, false, true); }
            }
        }
        self.y += if a.art() == AufgabenArt::Frei { 26.0 } else { 14.0 };
    }
}

/// `karo`: kariert statt liniert, für Fächer mit Rechnungen.
pub fn probearbeit(b: &Bearbeitung, karo: bool) -> Result<Vec<u8>, String> {
    let gesicht = |d| ttf_parser::Face::parse(d, 0).map_err(|e| e.to_string());
    let mut s = Satz { seiten: vec![vec![]], y: RAND + 12.0, normal: gesicht(NORMAL)?, fett: gesicht(FETT)? };
    s.absatz(&format!("Probearbeit: {}", b.thema), 17.0, true, false);
    let punkte: u32 = b.aufgaben.iter().map(|a| a.punkte).sum();
    s.absatz(&format!("{}, Klasse {} · {} Minuten · {punkte} Punkte{}", b.fach, b.klasse, b.minuten, if b.stufe > 0 { format!(" · {}", STUFEN[usize::from(b.stufe.min(3))]) } else { String::new() }), 10.0, false, true);
    if b.themen.len() > 1 || b.themen.first().is_some_and(|t| *t != b.thema) { s.absatz(&format!("Themen: {}", b.themen.join(", ")), 10.0, false, true); }
    s.y += 12.0;
    s.setze(RAND, 11.0, false, false, "Name: __________________________      Datum: ______________");
    s.y += 24.0;
    s.setze(RAND, 11.0, false, false, &format!("Punkte: ________ von {punkte}                  Note: ______________"));
    s.y += 34.0;
    for (i, g) in gruppen(&b.aufgaben).into_iter().enumerate() { s.aufgabe(i + 1, &b.aufgaben[g], karo); }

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
        // In der Reihenfolge des Zeichnens: Kästen liegen über den Linien einer Abbildung.
        for z in zeichen { if let Zeichen::Zug { punkte, zu, fuell, rand } = z {
            let mut p = PathBuilder::new();
            for (i, (x, y)) in punkte.iter().enumerate() { if i == 0 { p.move_to(*x, *y); } else { p.line_to(*x, *y); } }
            if *zu { p.close(); }
            let Some(p) = p.finish() else { continue };
            f.set_fill(fuell.and_then(farbe));
            f.set_stroke(rand.map(|(g, breite)| Stroke { paint: rgb::Color::new(g, g, g).into(), width: breite, ..Default::default() }));
            f.draw_path(&p);
            f.set_stroke(None);
        } }
        for z in zeichen { if let Zeichen::Text { x, y, groesse, fett: dick, grau, text } = z {
            f.set_fill(farbe(if *grau { 90 } else { 20 }));
            f.draw_text(Point::from_xy(*x, *y), if *dick { fett.clone() } else { normal.clone() }, *groesse, text, false, TextDirection::LeftToRight);
        } }
        f.set_fill(farbe(95));
        f.draw_text(Point::from_xy(RAND, HOEHE - 28.0), normal.clone(), 9.0, &format!("Seite {} von {zahl} · Schreib jede Antwort unter ihre Aufgabe.", i + 1), false, TextDirection::LeftToRight);
        f.finish();
        seite.finish();
    }
    d.finish().map_err(|e| format!("{e:?}"))
}
