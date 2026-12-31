//! Zeichnet Grafiken als SVG. Für die App und die HTML-Datei gleich; aller Text wird maskiert.
use crate::zettel::{Grafik, GrafikTyp, Wert, normal};
use std::fmt::Write;

const B: f64 = 360.0;

pub fn maskiere(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Bricht nach etwa `breite` Pixeln um; überlange Wörter werden getrennt.
fn zeilen(s: &str, breite: f64, schrift: f64) -> Vec<String> {
    let je = ((breite / (schrift * 0.56)) as usize).max(4);
    let mut aus = vec![String::new()];
    for w in s.split_whitespace() {
        let mut w: Vec<char> = w.chars().collect();
        while !w.is_empty() {
            let da = aus.last().unwrap().chars().count();
            let platz = if da == 0 { je } else { je.saturating_sub(da + 1) };
            if w.len() <= platz {
                let z = aus.last_mut().unwrap();
                if da > 0 { z.push(' '); }
                z.extend(w.drain(..));
            } else if da > 0 {
                aus.push(String::new());
            } else {
                aus.last_mut().unwrap().extend(w.drain(..(je - 1).min(w.len() - 3)));
                aus.last_mut().unwrap().push('-');
                aus.push(String::new());
            }
        }
    }
    aus
}

struct Bild { s: String, hoehe: f64 }

impl Bild {
    fn neu() -> Self { Self { s: String::new(), hoehe: 0.0 } }
    fn text(&mut self, x: f64, y: f64, zeilen: &[String], schrift: f64, klasse: &str, anker: &str) {
        for (i, z) in zeilen.iter().enumerate() {
            let _ = write!(self.s, "<text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"{schrift}\" text-anchor=\"{anker}\" class=\"{klasse}\">{}</text>", y + i as f64 * schrift * 1.25, maskiere(z));
        }
    }
    fn kasten_hoehe(text: &str, b: f64) -> f64 { zeilen(text, b - 8.0, 13.0).len() as f64 * 16.25 + 14.0 }
    /// Kasten mit mittigem Text um den Mittelpunkt; liefert die Höhe.
    fn kasten(&mut self, x: f64, y: f64, b: f64, text: &str, klasse: &str) -> f64 {
        let z = zeilen(text, b - 8.0, 13.0);
        let h = Self::kasten_hoehe(text, b);
        let _ = write!(self.s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{b:.1}\" height=\"{h:.1}\" rx=\"12\" class=\"{klasse}\"/>", x - b / 2.0, y - h / 2.0);
        self.text(x, y - h / 2.0 + 19.0, &z, 13.0, "g-text", "middle");
        self.hoehe = self.hoehe.max(y + h / 2.0);
        h
    }
    fn schild(&mut self, x: f64, y: f64, t: &[String], lang: f64, hoehe: f64) {
        let _ = write!(self.s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{lang:.1}\" height=\"{hoehe:.1}\" rx=\"6\" class=\"g-schild\"/>", x - lang / 2.0, y - hoehe / 2.0);
        self.text(x, y - hoehe / 2.0 + 12.0, t, 11.0, "g-leise", "middle");
    }
    fn linie(&mut self, a: (f64, f64), b: (f64, f64), klasse: &str) {
        let _ = write!(self.s, "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" class=\"{klasse}\"/>", a.0, a.1, b.0, b.1);
    }
    fn pfeil(&mut self, a: (f64, f64), b: (f64, f64)) {
        self.linie(a, b, "g-pfeil");
        let w = (b.1 - a.1).atan2(b.0 - a.0);
        let p = |d: f64| (b.0 - 9.0 * (w + d).cos(), b.1 - 9.0 * (w + d).sin());
        let (l, r) = (p(0.45), p(-0.45));
        let _ = write!(self.s, "<polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" class=\"g-spitze\"/>", b.0, b.1, l.0, l.1, r.0, r.1);
    }
    fn fertig(self, titel: &str) -> String {
        format!("<svg viewBox=\"0 0 {B} {:.0}\" class=\"grafik\" role=\"img\" aria-label=\"{}\">{}</svg>", self.hoehe + 8.0, maskiere(titel), self.s)
    }
}

/// Wo die Strecke von der Mitte des Kastens zu `ziel` den Rand schneidet.
fn rand(m: (f64, f64), b: f64, h: f64, ziel: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (ziel.0 - m.0, ziel.1 - m.1);
    let t = ((b / 2.0 + 3.0) / dx.abs().max(0.01)).min((h / 2.0 + 3.0) / dy.abs().max(0.01)).min(1.0);
    (m.0 + dx * t, m.1 + dy * t)
}

fn ablauf(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let mut y = 4.0;
    for (i, p) in g.punkte.iter().enumerate() {
        if i > 0 { b.pfeil((B / 2.0, y), (B / 2.0, y + 22.0)); y += 25.0; }
        let h = Bild::kasten_hoehe(p, 300.0);
        b.kasten(B / 2.0, y + h / 2.0, 300.0, p, "g-kasten");
        y += h + 3.0;
    }
    b
}

fn zeitstrahl(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let mut y = 18.0;
    let mut teile = Bild::neu();
    for p in &g.punkte {
        let (wann, was) = p.split_once(':').filter(|(w, _)| w.chars().count() < 28).unwrap_or(("", p));
        let _ = write!(teile.s, "<circle cx=\"18\" cy=\"{:.1}\" r=\"6\" class=\"g-spitze\"/>", y - 4.0);
        if !wann.is_empty() { teile.text(36.0, y, &[wann.trim().into()], 13.0, "g-fett", "start"); y += 17.0; }
        let z = zeilen(was, 312.0, 13.0);
        teile.text(36.0, y, &z, 13.0, "g-text", "start");
        y += z.len() as f64 * 16.25 + 14.0;
    }
    b.linie((18.0, 10.0), (18.0, y - 22.0), "g-pfeil");
    b.s += &teile.s;
    b.hoehe = y - 14.0;
    b
}

fn mindmap(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let h = Bild::kasten_hoehe(&g.mitte, 220.0);
    let mut kaesten = Bild::neu();
    kaesten.kasten(B / 2.0, 4.0 + h / 2.0, 220.0, &g.mitte, "g-mitte");
    // Zwei Spalten, verbunden mit einem Stamm in der Mitte.
    let mut y = h + 20.0;
    let mut stamm = y;
    for paar in g.punkte.chunks(2) {
        let hoch = paar.iter().map(|p| Bild::kasten_hoehe(p, 156.0)).fold(0.0, f64::max);
        stamm = y + hoch / 2.0;
        for (i, p) in paar.iter().enumerate() {
            let x = if i == 0 { 82.0 } else { B - 82.0 };
            b.linie((B / 2.0, stamm), (x, stamm), "g-linie");
            kaesten.kasten(x, stamm, 156.0, p, "g-kasten");
        }
        y += hoch + 12.0;
    }
    b.linie((B / 2.0, h), (B / 2.0, stamm), "g-linie");
    b.s += &kaesten.s;
    b.hoehe = kaesten.hoehe;
    b
}

/// Punkte auf einer Ellipse, oben beginnend im Uhrzeigersinn.
fn ringsum(n: usize, mitte: (f64, f64), rx: f64, ry: f64) -> Vec<(f64, f64)> {
    (0..n).map(|i| { let w = std::f64::consts::TAU * i as f64 / n as f64 - std::f64::consts::FRAC_PI_2; (mitte.0 + rx * w.cos(), mitte.1 + ry * w.sin()) }).collect()
}

fn kreislauf(g: &Grafik) -> Bild {
    let n = g.punkte.len();
    let ry = 60.0 + 28.0 * n as f64;
    let orte = ringsum(n, (B / 2.0, ry + 45.0), 118.0, ry);
    let mut b = Bild::neu();
    let h: Vec<f64> = g.punkte.iter().map(|p| Bild::kasten_hoehe(p, 118.0)).collect();
    for i in 0..n {
        let j = (i + 1) % n;
        b.pfeil(rand(orte[i], 118.0, h[i], orte[j]), rand(orte[j], 118.0, h[j], orte[i]));
    }
    for (o, p) in orte.iter().zip(&g.punkte) { b.kasten(o.0, o.1, 118.0, p, "g-kasten"); }
    if !g.mitte.is_empty() { b.text(B / 2.0, ry + 45.0, &zeilen(&g.mitte, 94.0, 13.0), 13.0, "g-fett", "middle"); }
    b
}

fn beziehungen(g: &Grafik) -> Bild {
    // Wer die meisten Verbindungen hat, steht in der Mitte.
    let zahl = |p: &str| g.kanten.iter().filter(|k| k.von == p || k.zu == p).count();
    let mut namen: Vec<&str> = g.punkte.iter().map(String::as_str).collect();
    namen.sort_by_key(|p| std::cmp::Reverse(zahl(p)));
    let (mitte, aussen) = (namen[0], &namen[1..]);
    // Der Stern bleibt nur lesbar, wenn alles mit der Mitte zu tun hat; sonst eine Zeile je Verbindung.
    if zahl(mitte) < g.kanten.len() || aussen.len() > 6 { return beziehungen_zeilen(g); }

    const BREITE: f64 = 112.0;
    let schilder: Vec<Vec<String>> = aussen.iter().enumerate().map(|(i, a)| {
        let oben = i < aussen.len().div_ceil(2);
        let k: Vec<_> = g.kanten.iter().filter(|k| k.von == **a || k.zu == **a).collect();
        let beide = k.iter().any(|x| x.von == **a) && k.iter().any(|x| x.zu == **a);
        k.iter().flat_map(|k| {
            let pfeil = if !beide { "" } else if (k.von == **a) == oben { "↓ " } else { "↑ " };
            zeilen(&format!("{pfeil}{}", k.text), 104.0, 11.0)
        }).collect()
    }).collect();
    let teil = aussen.len().div_ceil(2);
    let hoch = |v: std::ops::Range<usize>| (v.clone().map(|i| Bild::kasten_hoehe(aussen[i], BREITE)).fold(0.0, f64::max), v.map(|i| schilder[i].len() as f64 * 13.75 + 5.0).fold(0.0, f64::max));
    let (oben, unten) = (hoch(0..teil), hoch(teil..aussen.len()));
    let hm = Bild::kasten_hoehe(mitte, 130.0);
    let ym = 4.0 + oben.0 + 14.0 + oben.1 + 44.0 + hm / 2.0;
    let mut b = Bild::neu();
    let mut texte = Bild::neu();
    for (i, a) in aussen.iter().enumerate() {
        let ist_oben = i < teil;
        let (n, stelle) = if ist_oben { (teil, i) } else { (aussen.len() - teil, i - teil) };
        let x = match n { 1 => B / 2.0, 2 => [90.0, B - 90.0][stelle], _ => [58.0, B / 2.0, B - 58.0][stelle] };
        let h = Bild::kasten_hoehe(a, BREITE);
        let y = if ist_oben { 4.0 + oben.0 - h / 2.0 } else { ym + hm / 2.0 + 44.0 + unten.1 + 14.0 + h / 2.0 };
        let (innen, rand_aussen) = if ist_oben { ((B / 2.0 + (x - B / 2.0) * 0.35, ym - hm / 2.0 - 3.0), (x, y + h / 2.0 + 3.0)) } else { ((B / 2.0 + (x - B / 2.0) * 0.35, ym + hm / 2.0 + 3.0), (x, y - h / 2.0 - 3.0)) };
        if g.kanten.iter().any(|k| k.von == **a) { b.pfeil(rand_aussen, innen); }
        if g.kanten.iter().any(|k| k.zu == **a) { b.pfeil(innen, rand_aussen); }
        // Beschriftung dicht am äußeren Kasten, dort liegen die Linien auseinander.
        let t = &schilder[i];
        let hoehe = t.len() as f64 * 13.75 + 5.0;
        let yt = if ist_oben { rand_aussen.1 + 11.0 + hoehe / 2.0 } else { rand_aussen.1 - 11.0 - hoehe / 2.0 };
        let lang = t.iter().map(|z| z.chars().count()).max().unwrap_or(0) as f64 * 6.0 + 8.0;
        let xt = x + (innen.0 - x) * ((yt - rand_aussen.1) / (innen.1 - rand_aussen.1));
        // Nebeneinander stehende Schilder dürfen sich nicht berühren.
        let xt = if n > 2 { x + (xt - x) * 0.4 } else { xt }.clamp(lang / 2.0 + 1.0, B - lang / 2.0 - 1.0);
        texte.schild(xt, yt, t, lang, hoehe);
        texte.kasten(x, y, BREITE, a, "g-kasten");
    }
    texte.kasten(B / 2.0, ym, 130.0, mitte, "g-mitte");
    b.s += &texte.s;
    b.hoehe = texte.hoehe;
    b
}

fn beziehungen_zeilen(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let mut y = 4.0;
    for k in &g.kanten {
        let t = zeilen(&k.text, 104.0, 11.0);
        let text = t.len() as f64 * 13.75;
        let h = Bild::kasten_hoehe(&k.von, 112.0).max(Bild::kasten_hoehe(&k.zu, 112.0)).max(text * 2.0 + 8.0);
        let m = y + h / 2.0;
        b.kasten(58.0, m, 112.0, &k.von, "g-kasten");
        b.kasten(B - 58.0, m, 112.0, &k.zu, "g-kasten");
        b.pfeil((117.0, m), (B - 117.0, m));
        b.text(B / 2.0, m - text + 5.0, &t, 11.0, "g-leise", "middle");
        y += h + 14.0;
    }
    b.hoehe = y - 14.0;
    b
}

pub fn zahl_text(z: f64) -> String {
    let s = format!("{:.2}", z);
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// Glatte Schrittweite für etwa fünf Teilstriche.
fn teilung(spanne: f64) -> f64 {
    let roh = spanne.max(1e-9) / 5.0;
    let zehner = 10f64.powf(roh.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|f| f * zehner).find(|f| *f >= roh * 0.999).unwrap_or(zehner * 10.0)
}

struct Achsen { x: (f64, f64), y: (f64, f64) }
impl Achsen {
    fn px(&self, x: f64) -> f64 { 46.0 + (x - self.x.0) / (self.x.1 - self.x.0) * 296.0 }
    fn py(&self, y: f64) -> f64 { 216.0 - (y - self.y.0) / (self.y.1 - self.y.0) * 190.0 }
    fn um(x: (f64, f64), mut y: (f64, f64)) -> Self {
        if y.1 - y.0 < 1e-9 { y = (y.0 - 1.0, y.1 + 1.0); }
        let t = teilung(y.1 - y.0);
        Self { x, y: ((y.0 / t).floor() * t, (y.1 / t).ceil() * t) }
    }
    fn zeichne(&self, b: &mut Bild, g: &Grafik, x_striche: bool) {
        let t = teilung(self.y.1 - self.y.0);
        let mut y = self.y.0;
        while y <= self.y.1 + t * 0.01 {
            b.linie((46.0, self.py(y)), (342.0, self.py(y)), "g-gitter");
            b.text(41.0, self.py(y) + 4.0, &[zahl_text(y)], 11.0, "g-leise", "end");
            y += t;
        }
        if x_striche {
            let t = teilung(self.x.1 - self.x.0);
            let mut x = (self.x.0 / t).ceil() * t;
            while x <= self.x.1 + t * 0.01 {
                b.linie((self.px(x), 26.0), (self.px(x), 216.0), "g-gitter");
                b.text(self.px(x), 230.0, &[zahl_text(x)], 11.0, "g-leise", "middle");
                x += t;
            }
        }
        let null_y = self.py(0f64.clamp(self.y.0, self.y.1));
        let null_x = if x_striche { self.px(0f64.clamp(self.x.0, self.x.1)) } else { 46.0 };
        b.linie((46.0, null_y), (346.0, null_y), "g-achse");
        b.linie((null_x, 216.0), (null_x, 22.0), "g-achse");
        b.text(4.0, 14.0, &[g.y_achse.chars().take(50).collect()], 12.0, "g-fett", "start");
        b.hoehe = 234.0;
    }
}

fn saeulen(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let w: Vec<&Wert> = g.werte.iter().collect();
    let a = Achsen::um((0.0, w.len() as f64), (w.iter().map(|w| w.wert).fold(0.0, f64::min), w.iter().map(|w| w.wert).fold(0.0, f64::max)));
    a.zeichne(&mut b, g, false);
    let platz = 296.0 / w.len() as f64;
    let mut tief: f64 = 0.0;
    for (i, w) in w.iter().enumerate() {
        let (x, oben, unten) = (46.0 + platz * (i as f64 + 0.5), a.py(w.wert.max(0.0)), a.py(w.wert.min(0.0)));
        let _ = write!(b.s, "<rect x=\"{:.1}\" y=\"{oben:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"4\" class=\"g-saeule\"/>", x - platz * 0.32, platz * 0.64, (unten - oben).max(1.0));
        b.text(x, oben - 5.0, &[zahl_text(w.wert)], 11.0, "g-fett", "middle");
        let z = zeilen(&w.name, platz - 2.0, 11.0);
        tief = tief.max(z.len() as f64);
        b.text(x, 231.0, &z, 11.0, "g-leise", "middle");
    }
    b.hoehe = 220.0 + tief * 14.0;
    unter_achse(&mut b, g);
    b
}

fn unter_achse(b: &mut Bild, g: &Grafik) {
    if !g.x_achse.is_empty() { b.hoehe += 14.0; let y = b.hoehe; b.text(342.0, y, &[g.x_achse.chars().take(50).collect()], 12.0, "g-fett", "end"); }
}

fn kurve(b: &mut Bild, punkte: &[(f64, f64)], farbe: usize) {
    if punkte.len() < 2 { return; }
    let p = punkte.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
    let _ = write!(b.s, "<polyline points=\"{p}\" class=\"g-kurve g-kurve{farbe}\"/>");
}

fn linien(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let zahlen: Option<Vec<f64>> = g.werte.iter().map(|w| w.name.trim().replace(',', ".").parse().ok()).collect();
    let zahlen = zahlen.filter(|z| z.windows(2).all(|p| p[0] < p[1]));
    let x: Vec<f64> = zahlen.clone().unwrap_or_else(|| (0..g.werte.len()).map(|i| i as f64).collect());
    let y = g.werte.iter().map(|w| w.wert);
    let a = Achsen::um((x[0], x[x.len() - 1]), (y.clone().fold(0.0, f64::min), y.fold(0.0, f64::max)));
    a.zeichne(&mut b, g, zahlen.is_some());
    let punkte: Vec<_> = x.iter().zip(&g.werte).map(|(x, w)| (a.px(*x), a.py(w.wert))).collect();
    kurve(&mut b, &punkte, 0);
    for (i, p) in punkte.iter().enumerate() {
        let _ = write!(b.s, "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" class=\"g-spitze\"/>", p.0, p.1);
        if zahlen.is_none() {
            let z = zeilen(&g.werte[i].name, 296.0 / (g.werte.len() - 1).max(1) as f64 - 4.0, 11.0);
            b.text(p.0, 231.0, &z, 11.0, "g-leise", "middle");
            b.hoehe = b.hoehe.max(220.0 + z.len() as f64 * 14.0);
        }
    }
    unter_achse(&mut b, g);
    b
}

fn funktion(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let (von, bis) = (g.x_von, g.x_bis);
    let kurven: Vec<Vec<(f64, f64)>> = g.terme.iter().map(|t| (0..=120).map(|i| { let x = von + (bis - von) * f64::from(i) / 120.0; (x, rechne(t, x).unwrap_or(f64::NAN)) }).collect()).collect();
    let mut alle: Vec<f64> = kurven.iter().flatten().map(|p| p.1).filter(|y| y.is_finite()).collect();
    alle.sort_by(f64::total_cmp);
    // Polstellen würden alles andere flach drücken: die äußersten Werte zählen nicht mit.
    let (n, rand) = (alle.len(), alle.len() / 40);
    let grenze = |i: usize| alle.get(i).copied().unwrap_or(0.0);
    let a = Achsen::um((von, bis), (grenze(rand).min(0.0), grenze(n.saturating_sub(1 + rand)).max(0.0)));
    a.zeichne(&mut b, g, true);
    for (i, k) in kurven.iter().enumerate() {
        let mut teil = vec![];
        for (x, y) in k {
            if y.is_finite() && (a.y.0..=a.y.1).contains(y) { teil.push((a.px(*x), a.py(*y))); } else { kurve(&mut b, &teil, i); teil.clear(); }
        }
        kurve(&mut b, &teil, i);
    }
    unter_achse(&mut b, g);
    for (i, t) in g.terme.iter().enumerate() {
        b.hoehe += 18.0;
        let y = b.hoehe;
        let _ = write!(b.s, "<line x1=\"46\" y1=\"{0:.1}\" x2=\"66\" y2=\"{0:.1}\" class=\"g-kurve g-kurve{i}\"/>", y - 4.0);
        b.text(72.0, y, &[format!("y = {t}")], 12.0, "g-text", "start");
    }
    b
}

fn richtung(s: &str) -> Option<(f64, f64)> {
    let s = s.to_lowercase();
    let x = f64::from(s.contains("rechts")) - f64::from(s.contains("links"));
    let y = f64::from(s.contains("unten")) - f64::from(s.contains("oben"));
    let l = f64::hypot(x, y);
    (l > 0.0).then_some((x / l, y / l))
}

fn kraefte(g: &Grafik) -> Bild {
    let mut b = Bild::neu();
    let m = (B / 2.0, 150.0);
    let (breit, hoch) = (96.0, Bild::kasten_hoehe(&g.mitte, 96.0));
    let groesste = g.werte.iter().map(|w| w.wert.abs()).fold(1e-9, f64::max);
    for w in &g.werte {
        let Some(r) = richtung(&w.richtung) else { continue };
        let a = rand(m, breit, hoch, (m.0 + r.0 * 300.0, m.1 + r.1 * 300.0));
        let l = 34.0 + 46.0 * (w.wert.abs() / groesste);
        let z = (a.0 + r.0 * l, a.1 + r.1 * l);
        b.pfeil(a, z);
        let t = zeilen(&w.name, if r.0 == 0.0 { 150.0 } else { 104.0 }, 12.0);
        let (x, y, anker) = if r.0 == 0.0 { (z.0 + 10.0, z.1 - r.1 * 4.0, "start") } else { (z.0.clamp(53.0, B - 53.0), z.1 + if r.1 > 0.0 { 16.0 } else { -12.0 - (t.len() - 1) as f64 * 15.0 }, "middle") };
        b.text(x, y, &t, 12.0, "g-fett", anker);
        b.hoehe = b.hoehe.max(y + t.len() as f64 * 15.0);
    }
    b.kasten(m.0, m.1, breit, &g.mitte, "g-mitte");
    b
}

/// Was an einem Pfeil im Netz steht.
#[derive(Clone, Copy)]
pub enum Marke<'a> { Plus, Minus, Text(&'a str) }

/// Begriffe im Kreis mit gebogenen Pfeilen dazwischen. None, wenn sich Beschriftungen in die Quere kämen.
pub fn netz(namen: &[String], pfeile: &[(&str, &str, Marke)]) -> Option<String> {
    const BREITE: f64 = 112.0;
    if !(3..=8).contains(&namen.len()) { return None; }
    let ry = 50.0 + 24.0 * namen.len() as f64;
    let orte = ringsum(namen.len(), (B / 2.0, ry + 45.0), 118.0, ry);
    let hoch: Vec<f64> = namen.iter().map(|n| Bild::kasten_hoehe(n, BREITE)).collect();
    let wo = |n: &str| namen.iter().position(|x| normal(x) == normal(n));
    // Mittelpunkt, halbe Breite und Höhe von allem, was frei bleiben muss.
    let mut belegt: Vec<[f64; 4]> = orte.iter().zip(&hoch).map(|(o, h)| [o.0, o.1, BREITE / 2.0, h / 2.0]).collect();
    let (mut b, mut oben) = (Bild::neu(), Bild::neu());
    for (von, zu, marke) in pfeile {
        let (i, j) = (wo(von)?, wo(zu)?);
        let (p, q) = (orte[i], orte[j]);
        // Gebogen, damit Hin- und Rückweg nicht aufeinanderliegen.
        let c = ((p.0 + q.0) / 2.0 - (q.1 - p.1) * 0.16, (p.1 + q.1) / 2.0 + (q.0 - p.0) * 0.16);
        let (p, q) = (rand(p, BREITE, hoch[i], c), rand(q, BREITE, hoch[j], c));
        let w = (q.1 - c.1).atan2(q.0 - c.0);
        let e = |d: f64| (q.0 - 9.0 * (w + d).cos(), q.1 - 9.0 * (w + d).sin());
        let (l, r) = (e(0.45), e(-0.45));
        let _ = write!(b.s, "<path d=\"M{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}\" class=\"g-pfeil\"/><polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" class=\"g-spitze\"/>", p.0, p.1, c.0, c.1, q.0, q.1, q.0, q.1, l.0, l.1, r.0, r.1);
        // Etwas näher an der Spitze: In der Mitte lägen die Zeichen zweier gekreuzter Pfeile übereinander.
        let auf = |a: f64, c: f64, z: f64| 0.16 * a + 0.48 * c + 0.36 * z;
        let (x, y) = (auf(p.0, c.0, q.0), auf(p.1, c.1, q.1));
        let platz = match marke {
            Marke::Text(t) => {
                let z = zeilen(t, 84.0, 11.0);
                let (lang, h) = (z.iter().map(|z| z.chars().count()).max().unwrap_or(0) as f64 * 6.0 + 8.0, z.len() as f64 * 13.75 + 5.0);
                let x = x.clamp(lang / 2.0 + 1.0, B - lang / 2.0 - 1.0);
                oben.schild(x, y, &z, lang, h);
                [x, y, lang / 2.0, h / 2.0]
            }
            m => {
                let plus = matches!(m, Marke::Plus);
                let _ = write!(oben.s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"9\" class=\"{}\"/><path d=\"M{:.1} {y:.1}h9{}\" class=\"g-zeichen\"/>", if plus { "g-plus" } else { "g-minus" }, x - 4.5, if plus { "m-4.5 -4.5v9" } else { "" });
                [x, y, 9.0, 9.0]
            }
        };
        if matches!(marke, Marke::Text(_)) && belegt.iter().any(|b| (b[0] - platz[0]).abs() < b[2] + platz[2] + 1.0 && (b[1] - platz[1]).abs() < b[3] + platz[3] + 1.0) { return None; }
        belegt.push(platz);
        b.hoehe = b.hoehe.max(platz[1] + platz[3]);
    }
    for (o, n) in orte.iter().zip(namen) { b.kasten(o.0, o.1, BREITE, n, "g-kasten"); }
    b.s += &oben.s;
    Some(b.fertig("Netz"))
}

/// Zeitformen auf einer Zeitlinie, je Form eine Zeile: Name, Zeit und Lage (punkt, spanne, bis_jetzt).
pub fn zeitenlinie(formen: &[[String; 3]]) -> String {
    let mut b = Bild::neu();
    let unten = 30.0 + 44.0 * formen.len() as f64;
    b.linie((190.0, 22.0), (190.0, unten), "g-achse");
    for (x, t) in [(70.0, "früher"), (190.0, "jetzt"), (310.0, "später")] { b.text(x, 14.0, &[t.into()], 12.0, "g-leise", "middle"); }
    for (i, [name, zeit, lage]) in formen.iter().enumerate() {
        let y = 62.0 + 44.0 * i as f64;
        b.text(8.0, y - 14.0, &[name.chars().take(40).collect()], 13.0, "g-fett", "start");
        b.linie((8.0, y), (352.0, y), "g-gitter");
        let zeit = zeit.to_lowercase();
        let x = if zeit.contains("zukunft") { 290.0 } else if zeit.contains("gegenwart") { 190.0 } else { 90.0 };
        match lage.as_str() {
            "punkt" => { let _ = write!(b.s, "<circle cx=\"{x}\" cy=\"{y:.1}\" r=\"6\" class=\"g-spitze\"/>"); }
            "bis_jetzt" => b.pfeil((70.0, y), (188.0, y)),
            _ => { let _ = write!(b.s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"90\" height=\"8\" rx=\"4\" class=\"g-spitze\"/>", x - 45.0, y - 4.0); }
        }
    }
    b.hoehe = unten;
    b.fertig("Zeitformen auf der Zeitlinie")
}

impl Grafik {
    /// Fertiges SVG; None beim Vergleich, der eine Tabelle ist.
    pub fn svg(&self) -> Option<String> {
        if !self.brauchbar() { return None; }
        let b = match self.typ {
            GrafikTyp::Vergleich => return None,
            GrafikTyp::Ablauf => ablauf(self),
            GrafikTyp::Zeitstrahl => zeitstrahl(self),
            GrafikTyp::Mindmap => mindmap(self),
            GrafikTyp::Kreislauf => kreislauf(self),
            GrafikTyp::Beziehungen => beziehungen(self),
            GrafikTyp::Saeulen => saeulen(self),
            GrafikTyp::Linien => linien(self),
            GrafikTyp::Funktion => funktion(self),
            GrafikTyp::Kraefte => kraefte(self),
        };
        Some(b.fertig(if self.titel.is_empty() { "Grafik" } else { &self.titel }))
    }

    /// Spaltenüberschriften der Vergleichstabelle, passend zur Breite der Zeilen.
    pub fn kopf(&self) -> Vec<String> {
        let mut k = self.spalten.clone();
        if self.zeilen.first().is_some_and(|z| z.len() == k.len() + 1) { k.insert(0, String::new()); }
        k
    }

    /// Lässt sich daraus etwas Sinnvolles zeichnen?
    pub fn brauchbar(&self) -> bool {
        let kurz = |v: &[String], von: usize, bis: usize, laenge: usize| (von..=bis).contains(&v.len()) && v.iter().all(|p| !p.is_empty() && p.chars().count() <= laenge);
        let werte = |von: usize| (von..=12).contains(&self.werte.len()) && self.werte.iter().all(|w| w.wert.is_finite() && !w.name.is_empty() && w.name.chars().count() <= 40);
        match self.typ {
            GrafikTyp::Ablauf => kurz(&self.punkte, 2, 9, 160),
            GrafikTyp::Zeitstrahl => kurz(&self.punkte, 2, 12, 200),
            GrafikTyp::Mindmap => kurz(&self.punkte, 2, 10, 120) && !self.mitte.is_empty(),
            GrafikTyp::Kreislauf => kurz(&self.punkte, 3, 6, 70),
            GrafikTyp::Beziehungen => {
                let mut namen = self.punkte.clone();
                namen.sort();
                namen.dedup();
                kurz(&self.punkte, 2, 8, 40) && namen.len() == self.punkte.len() && (1..=9).contains(&self.kanten.len())
                    && self.kanten.iter().all(|k| k.von != k.zu && self.punkte.contains(&k.von) && self.punkte.contains(&k.zu) && k.text.chars().count() <= 45)
            }
            GrafikTyp::Vergleich => (2..=5).contains(&self.kopf().len()) && self.zeilen.len() >= 2 && self.zeilen.iter().all(|z| z.len() == self.kopf().len()),
            GrafikTyp::Saeulen => werte(2) && self.werte.len() <= 8,
            GrafikTyp::Linien => werte(3),
            GrafikTyp::Funktion => (1..=3).contains(&self.terme.len()) && self.x_bis - self.x_von > 0.0 && self.x_bis - self.x_von < 1e4
                && self.terme.iter().all(|t| (0..=20).filter(|i| rechne(t, self.x_von + (self.x_bis - self.x_von) * f64::from(*i) / 20.0).is_some_and(f64::is_finite)).count() > 10),
            GrafikTyp::Kraefte => (1..=5).contains(&self.werte.len()) && !self.mitte.is_empty() && self.werte.iter().all(|w| !w.name.is_empty() && w.wert.is_finite() && richtung(&w.richtung).is_some()),
        }
    }
}

/// Rechnet einen Term in x aus, etwa „2x^2 - 3“ oder „sin(x)/2“.
pub fn rechne(term: &str, x: f64) -> Option<f64> {
    let t = term.replace('²', "^2").replace('³', "^3").replace(['·', '×'], "*").replace(['−', '–'], "-").replace(',', ".");
    let t = t.split_once('=').map_or(t.as_str(), |p| p.1);
    let z: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
    if z.len() > 100 { return None; }
    let mut r = Rechner { z: &z, i: 0, x, tiefe: 0 };
    let w = r.summe()?;
    (r.i == z.len()).then_some(w)
}

struct Rechner<'a> { z: &'a [char], i: usize, x: f64, tiefe: u32 }

impl Rechner<'_> {
    fn da(&self) -> Option<char> { self.z.get(self.i).copied() }
    fn nimm(&mut self, c: char) -> bool { let ja = self.da() == Some(c); if ja { self.i += 1; } ja }
    fn summe(&mut self) -> Option<f64> {
        let mut w = self.produkt()?;
        loop {
            if self.nimm('+') { w += self.produkt()?; } else if self.nimm('-') { w -= self.produkt()?; } else { return Some(w); }
        }
    }
    fn produkt(&mut self) -> Option<f64> {
        let mut w = self.vorzeichen()?;
        loop {
            if self.nimm('*') { w *= self.vorzeichen()?; } else if self.nimm('/') { w /= self.vorzeichen()?; }
            // „2x“ und „3(x+1)“: Malpunkt darf fehlen.
            else if self.da().is_some_and(|c| c.is_alphabetic() || c == '(') { w *= self.potenz()?; } else { return Some(w); }
        }
    }
    fn vorzeichen(&mut self) -> Option<f64> { if self.nimm('-') { Some(-self.vorzeichen()?) } else { self.potenz() } }
    fn potenz(&mut self) -> Option<f64> {
        let w = self.atom()?;
        if self.nimm('^') { Some(w.powf(self.vorzeichen()?)) } else { Some(w) }
    }
    fn klammer(&mut self) -> Option<f64> {
        self.tiefe += 1;
        if self.tiefe > 20 || !self.nimm('(') { return None; }
        let w = self.summe()?;
        self.tiefe -= 1;
        self.nimm(')').then_some(w)
    }
    fn atom(&mut self) -> Option<f64> {
        let c = self.da()?;
        if c == '(' { return self.klammer(); }
        let ab = self.i;
        while self.da().is_some_and(|d| if c.is_ascii_digit() { d.is_ascii_digit() || d == '.' } else { d.is_alphabetic() }) { self.i += 1; }
        let s: String = self.z[ab..self.i].iter().collect();
        match s.as_str() {
            "x" | "t" => Some(self.x),
            "e" => Some(std::f64::consts::E),
            "pi" | "π" => Some(std::f64::consts::PI),
            "sin" => Some(self.klammer()?.sin()), "cos" => Some(self.klammer()?.cos()), "tan" => Some(self.klammer()?.tan()),
            "sqrt" => Some(self.klammer()?.sqrt()), "ln" => Some(self.klammer()?.ln()), "log" => Some(self.klammer()?.log10()),
            _ => s.parse().ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zettel::Kante;

    #[test]
    fn terme() {
        let f = |t, x| rechne(t, x).map(|w| (w * 1000.0).round() / 1000.0);
        assert_eq!(f("2x^2 - 3", 2.0), Some(5.0));
        assert_eq!(f("f(x) = -x² + 4", 1.0), Some(3.0));
        assert_eq!(f("3(x+1)/2", 1.0), Some(3.0));
        assert_eq!(f("sin(pi*x)", 0.5), Some(1.0));
        assert_eq!(f("0,5·x", 4.0), Some(2.0));
        for schlecht in ["", "x+", "foo(x)", "2x)", "((((((((((((((((((((((x"] { assert_eq!(f(schlecht, 1.0), None, "{schlecht}"); }
    }

    #[test]
    fn zeichnet_und_maskiert() {
        let p = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let g = Grafik { typ: GrafikTyp::Beziehungen, titel: "\"><script>".into(), punkte: p(&["A<b>", "B"]), kanten: vec![Kante { von: "A<b>".into(), zu: "B".into(), text: "<i>".into() }], ..Default::default() };
        let s = g.svg().unwrap();
        assert!(!s.contains("<script") && !s.contains("<b>") && !s.contains("<i>") && !s.contains("NaN"));
        // Nicht alles hängt an einer Figur: eine Zeile je Verbindung.
        let kette = Grafik { punkte: p(&["A", "B", "C", "D"]), kanten: [("A", "B"), ("B", "C"), ("C", "D")].map(|(a, b)| Kante { von: a.into(), zu: b.into(), text: "x".into() }).into(), ..g.clone() };
        assert_eq!(kette.svg().unwrap().matches("<rect").count(), 6);
        let tabelle = Grafik { typ: GrafikTyp::Vergleich, spalten: p(&["A", "B"]), zeilen: vec![p(&["Ziel", "a", "b"]), p(&["Art", "c", "d"])], ..Default::default() };
        assert!(tabelle.brauchbar() && tabelle.kopf() == ["", "A", "B"]);
        // Verbindung zu einem Namen, den es nicht gibt.
        assert!(Grafik { punkte: p(&["A", "B"]), ..g }.svg().is_none());
        let w = |n: &str, w| Wert { name: n.into(), wert: w, richtung: "oben".into() };
        for (typ, werte) in [(GrafikTyp::Saeulen, vec![w("a", 0.0), w("b", 0.0)]), (GrafikTyp::Linien, vec![w("1", 1.0), w("2", 1.0), w("3", 1.0)]), (GrafikTyp::Kraefte, vec![w("F", 0.0)])] {
            let s = Grafik { typ, werte, mitte: "Klotz".into(), ..Default::default() }.svg().unwrap();
            assert!(!s.contains("NaN") && !s.contains("inf"), "{s}");
        }
        let f = Grafik { typ: GrafikTyp::Funktion, terme: p(&["1/x"]), x_von: -4.0, x_bis: 4.0, ..Default::default() }.svg().unwrap();
        assert!(!f.contains("NaN") && f.matches("<polyline").count() == 2, "Polstelle trennt die Kurve");
    }
}
