//! Rechentrainer: Die App setzt bei jeder Aufgabe neue Zahlen ein und rechnet selbst, ganz ohne KI. Deshalb stimmen Weg und Ergebnis immer.
//! Drei Stufen: vorgerechnet, mit Lücken im Rechenweg, allein.
use crate::aufgaben::{Wuerfel, zahl_aus};
use serde::{Deserialize, Serialize};

/// Eine Zeile im Rechenweg. `[[]]` steht für eine Zahl aus `werte`, in der zweiten Stufe trägt man sie selbst ein.
#[derive(Clone, Debug, PartialEq)]
pub struct Rechenschritt { pub was: String, pub zeile: String, pub werte: Vec<f64> }

#[derive(Clone, Debug, PartialEq)]
pub struct Rechenaufgabe {
    pub text: String,
    pub schritte: Vec<Rechenschritt>,
    pub ergebnis: f64,
    /// So steht es in der Lösung, ohne Einheit. Brüche als „5/6“.
    pub ergebnis_text: String,
    pub einheit: String,
    /// Das Ergebnis ist auf zwei Stellen gerundet.
    pub gerundet: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rechenstufe { #[default] Vormachen, Luecken, Allein }

impl Rechenstufe {
    pub const ALLE: [Self; 3] = [Self::Vormachen, Self::Luecken, Self::Allein];
    pub fn name(self) -> &'static str { match self { Self::Vormachen => "Vorgerechnet", Self::Luecken => "Mit Lücken", Self::Allein => "Allein" } }
}

/// Wie weit jemand bei einem Thema ist. `reihe`: So viele Aufgaben stimmten zuletzt hintereinander.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rechenstand { pub thema: String, pub stufe: Rechenstufe, pub reihe: u32, pub richtig: u32, pub gesamt: u32 }

/// Nach zwei richtigen mit Lücken geht es allein weiter, nach drei richtigen allein sitzt das Thema.
pub const LUECKEN_REIHE: u32 = 2;
pub const ALLEIN_REIHE: u32 = 3;

impl Rechenstand {
    /// Nach einer Aufgabe. Zwei Fehler hintereinander führen eine Stufe zurück.
    pub fn nach(mut self, stimmt: bool, fehler_davor: bool) -> Self {
        if self.stufe == Rechenstufe::Vormachen { self.stufe = Rechenstufe::Luecken; self.reihe = 0; return self; }
        self.gesamt += 1;
        if stimmt { self.richtig += 1; self.reihe += 1; } else { self.reihe = 0; }
        match self.stufe {
            Rechenstufe::Luecken if self.reihe >= LUECKEN_REIHE => { self.stufe = Rechenstufe::Allein; self.reihe = 0; }
            Rechenstufe::Luecken if !stimmt && fehler_davor => self.stufe = Rechenstufe::Vormachen,
            Rechenstufe::Allein if !stimmt && fehler_davor => self.stufe = Rechenstufe::Luecken,
            _ => (),
        }
        self
    }
    /// Auf einer selbst gewählten Stufe zählt die Reihe von vorn.
    pub fn auf(mut self, stufe: Option<Rechenstufe>) -> Self { if let Some(s) = stufe.filter(|s| *s != self.stufe) { self.stufe = s; self.reihe = 0; } self }
    pub fn sitzt(&self) -> bool { self.stufe == Rechenstufe::Allein && self.reihe >= ALLEIN_REIHE }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rechenantwort { pub thema: String, /// Auf welcher Stufe gerechnet wurde. Die Stufe darf man selbst wählen.
    #[serde(default)] pub stufe: Option<Rechenstufe>, pub stimmt: bool, #[serde(default)] pub fehler_davor: bool }

type Groesse = (&'static str, &'static str);
enum Bau {
    /// a = b · c mit Formelzeichen und Einheit. Gesucht ist jede der drei Größen, `texte` in dieser Reihenfolge.
    Produkt { g: [Groesse; 3], b: &'static [f64], c: &'static [f64], texte: [&'static str; 3] },
    Eigen(fn(&mut Wuerfel) -> Rechenaufgabe),
}
pub struct Rechenthema { pub kuerzel: &'static str, pub fach: &'static str, pub name: &'static str, pub regel: &'static str, stichworte: &'static [&'static str], bau: Bau }

impl Rechenthema {
    pub fn aufgabe(&self, start: u64) -> Rechenaufgabe {
        // Auch benachbarte Startzahlen sollen verschiedene Aufgaben geben.
        let mut w = Wuerfel(start.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut a = match &self.bau { Bau::Produkt { g, b, c, texte } => produkt(&mut w, g, b, c, texte), Bau::Eigen(f) => f(&mut w) };
        a.text = geld(&a.text);
        for s in &mut a.schritte { s.zeile = geld(&s.zeile); }
        if a.einheit == "€" { a.ergebnis_text = geld(&format!("{} €", a.ergebnis_text)).trim_end_matches(" €").into(); }
        a
    }
}

pub fn thema(kuerzel: &str) -> Option<&'static Rechenthema> { THEMEN.iter().find(|t| t.kuerzel == kuerzel) }

/// Welche Rechenthemen zu einem Lernzettel passen. `text`: seine Überschriften. NwT benutzt auch die Formeln aus der Physik.
pub fn passende(fach: &str, text: &str) -> Vec<&'static Rechenthema> {
    let klein = text.to_lowercase();
    let faecher: &[&str] = match fach { "NwT" => &["NwT", "Physik"], "Physik" => &["Physik"], "Chemie" => &["Chemie"], "Mathematik" => &["Mathematik"], _ => &[] };
    THEMEN.iter().filter(|t| faecher.contains(&t.fach) && t.stichworte.iter().any(|s| klein.contains(s))).collect()
}

/// Vergleicht eine Antwort mit dem genauen Wert. Nur Gerundetes darf ein wenig abweichen.
pub fn zahl_stimmt(antwort: &str, soll: f64, gerundet: bool) -> bool {
    let spiel = if gerundet { (soll.abs() * 0.005).max(0.011) } else { 1e-6 + soll.abs() * 1e-9 };
    // „+-“ und Leerzeichen als Tausendertrenner kommen beim Tippen vor.
    let a: String = antwort.chars().filter(|c| !c.is_whitespace()).collect();
    zahl_aus(&a).iter().any(|x| (x - soll).abs() <= spiel)
}

impl Rechenaufgabe {
    pub fn stimmt(&self, antwort: &str) -> bool {
        // Ein Bruch darf auch als gerundete Kommazahl dastehen.
        zahl_stimmt(antwort, self.ergebnis, self.gerundet || self.ergebnis_text.contains('/') && antwort.contains([',', '.']))
    }
}

// ── Zahlen und Text ───────────────────────────────────────────────────────

fn rund(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
/// „12,5“, ohne überflüssige Nullen.
pub fn zahl(x: f64) -> String {
    let t = format!("{:.4}", (x * 1e4).round() / 1e4 + 0.0);
    t.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}
/// Geld hat zwei Stellen nach dem Komma: „3,5 €“ wird „3,50 €“.
pub fn geld(t: &str) -> String {
    let mut teile: Vec<String> = t.split(" €").map(String::from).collect();
    let n = teile.len() - 1;
    for x in &mut teile[..n] { if let Some((v, r)) = x.rsplit_once(',') && r.len() == 1 && r.chars().all(|c| c.is_ascii_digit()) && v.ends_with(|c: char| c.is_ascii_digit()) { x.push('0'); } }
    teile.join(" €")
}
/// Negatives hinter einem Rechenzeichen kommt in Klammern.
fn kl(x: f64) -> String { if x < 0.0 { format!("({})", zahl(x)) } else { zahl(x) } }
fn pm(x: f64) -> String { if x < 0.0 { format!("- {}", zahl(-x)) } else { format!("+ {}", zahl(x)) } }
/// „x“, „-x“ oder „3x“.
fn mal_x(a: f64, x: &str) -> String { if a == 1.0 { x.into() } else if a == -1.0 { format!("-{x}") } else { format!("{}{x}", zahl(a)) } }
fn aus(w: &mut Wuerfel, l: &[f64]) -> f64 { l[w.bis(l.len())] }
/// Ganze Zahl von a bis b.
fn ganz(w: &mut Wuerfel, a: i64, b: i64) -> f64 { (a + w.bis((b - a + 1) as usize) as i64) as f64 }
fn nicht_null(w: &mut Wuerfel, a: i64, b: i64) -> f64 { loop { let x = ganz(w, a, b); if x != 0.0 { return x; } } }
fn ggt(a: i64, b: i64) -> i64 { if b == 0 { a.abs().max(1) } else { ggt(b, a % b) } }
fn s(was: &str, zeile: impl Into<String>, werte: &[f64]) -> Rechenschritt { Rechenschritt { was: was.into(), zeile: zeile.into(), werte: werte.to_vec() } }
fn fertig(text: String, schritte: Vec<Rechenschritt>, ergebnis: f64, einheit: &str) -> Rechenaufgabe { Rechenaufgabe { text, schritte, ergebnis, ergebnis_text: zahl(ergebnis), einheit: einheit.into(), gerundet: false } }
fn gerundet(a: Rechenaufgabe) -> Rechenaufgabe { Rechenaufgabe { text: format!("{} Runde auf zwei Stellen nach dem Komma.", a.text), gerundet: true, ..a } }

fn produkt(w: &mut Wuerfel, g: &[Groesse; 3], b: &[f64], c: &[f64], texte: &[&str; 3]) -> Rechenaufgabe {
    let (vb, vc) = (aus(w, b), aus(w, c));
    let werte = [vb * vc, vb, vc];
    let gesucht = w.bis(3);
    let mit = |i: usize| format!("{} {}", zahl(werte[i]), g[i].1).trim_end().to_string();
    let text = texte[gesucht].replace("{a}", &mit(0)).replace("{b}", &mit(1)).replace("{c}", &mit(2));
    let [a, b, c] = [g[0].0, g[1].0, g[2].0];
    let mut schritte = vec![s("Formel aufschreiben", format!("{a} = {b} · {c}"), &[])];
    let (x, l, zeichen, r) = match gesucht { 0 => (a, 1, "·", 2), 1 => (b, 0, ":", 2), _ => (c, 0, ":", 1) };
    if gesucht > 0 { schritte.push(s(&format!("Nach {x} umstellen"), format!("{x} = {a} / {}", if gesucht == 1 { c } else { b }), &[])); }
    schritte.push(s("Einsetzen", format!("{x} = [[]] {} {zeichen} [[]] {}", g[l].1, g[r].1).replace("  ", " ").trim_end().to_string(), &[werte[l], werte[r]]));
    schritte.push(s("Ausrechnen", format!("{x} = [[]] {}", g[gesucht].1).trim_end().to_string(), &[werte[gesucht]]));
    fertig(text, schritte, werte[gesucht], g[gesucht].1)
}

// ── Mathematik ────────────────────────────────────────────────────────────

fn prozent(w: &mut Wuerfel) -> Rechenaufgabe {
    let (g, p) = (aus(w, &[40.0, 60.0, 80.0, 120.0, 150.0, 200.0, 250.0, 400.0, 500.0]), aus(w, &[5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 60.0, 75.0]));
    let x = g * p / 100.0;
    match w.bis(3) {
        0 => fertig(format!("Eine Jacke kostet {} €. Im Angebot sparst du {} %. Wie viel Euro sind das?", zahl(g), zahl(p)), vec![s("Formel aufschreiben", "W = G · p / 100", &[]), s("Einsetzen", "W = [[]] · [[]] / 100", &[g, p]), s("Ausrechnen", "W = [[]] €", &[x])], x, "€"),
        1 => fertig(if x.fract() == 0.0 { format!("In einer Schule sind {} von {} Kindern im Sportverein. Wie viel Prozent sind das?", zahl(x), zahl(g)) } else { format!("In einem Test hast du {} von {} Punkten. Wie viel Prozent sind das?", zahl(x), zahl(g)) },
            vec![s("Formel aufschreiben", "p = W / G · 100", &[]), s("Einsetzen", "p = [[]] / [[]] · 100", &[x, g]), s("Ausrechnen", "p = [[]] %", &[p])], p, "%"),
        _ => fertig(format!("{} % eines Betrags sind {} €. Wie groß ist der ganze Betrag?", zahl(p), zahl(x)), vec![s("Formel aufschreiben", "G = W / p · 100", &[]), s("Einsetzen", "G = [[]] / [[]] · 100", &[x, p]), s("Ausrechnen", "G = [[]] €", &[g])], g, "€"),
    }
}
fn veraendert(w: &mut Wuerfel) -> Rechenaufgabe {
    let (g, p, hoch) = (aus(w, &[20.0, 40.0, 50.0, 80.0, 120.0, 200.0, 300.0]), aus(w, &[5.0, 10.0, 15.0, 20.0, 25.0, 30.0]), w.bis(2) == 0);
    let f = if hoch { 1.0 + p / 100.0 } else { 1.0 - p / 100.0 };
    fertig(format!("Ein Preis von {} € {} um {} %. Wie hoch ist er danach?", zahl(g), if hoch { "steigt" } else { "sinkt" }, zahl(p)),
        vec![s("Neuer Anteil in Prozent", format!("100 % {} {} % = [[]] %", if hoch { "+" } else { "-" }, zahl(p)), &[100.0 * f]), s("Als Faktor schreiben", "q = [[]]", &[f]), s("Malnehmen", format!("{} € · {} = [[]] €", zahl(g), zahl(f)), &[g * f])], g * f, "€")
}
fn zinsen(w: &mut Wuerfel) -> Rechenaufgabe {
    let (k, p, t) = (aus(w, &[600.0, 1200.0, 2400.0, 3000.0, 4800.0, 6000.0]), aus(w, &[1.0, 2.0, 3.0, 4.0, 5.0]), aus(w, &[3.0, 4.0, 6.0, 9.0]));
    let jahr = k * p / 100.0;
    fertig(format!("Du legst {} € zu {} % Zinsen im Jahr an. Wie viele Zinsen bekommst du nach {} Monaten?", zahl(k), zahl(p), zahl(t)),
        vec![s("Zinsen für ein Jahr", "Z = [[]] · [[]] / 100", &[k, p]), s("Ausrechnen", "Z = [[]] €", &[jahr]), s("Anteil für die Monate", format!("Z = {} € · [[]] / 12 = [[]] €", zahl(jahr)), &[t, jahr * t / 12.0])], jahr * t / 12.0, "€")
}
fn dreisatz(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, b) = (ganz(w, 2, 8), ganz(w, 3, 12));
    if w.bis(2) == 0 {
        let je = aus(w, &[0.5, 0.8, 1.2, 1.5, 2.0, 2.5, 3.0]);
        let b = if a == b { b + 1.0 } else { b };
        fertig(format!("{} kg Äpfel kosten {} €. Wie viel kosten {} kg?", zahl(a), zahl(a * je), zahl(b)),
            vec![s("Auf 1 kg rechnen", format!("{} € / {} = [[]] €", zahl(a * je), zahl(a)), &[je]), s("Malnehmen", format!("{} € · {} = [[]] €", zahl(je), zahl(b)), &[je * b])], je * b, "€")
    } else {
        // Je mehr, desto weniger: Die Arbeit bleibt gleich.
        let (n, zeit) = (ganz(w, 2, 6), ganz(w, 2, 6));
        let Some(m) = (0..40).map(|_| ganz(w, 2, 12)).find(|m| *m != n && *m != n * zeit && (n * zeit) % m == 0.0) else { return dreisatz(w) };
        fertig(format!("{} Personen brauchen für eine Arbeit {} Stunden. Wie lange brauchen {} Personen bei gleichem Tempo?", zahl(n), zahl(zeit), zahl(m)),
            vec![s("Eine Person allein", format!("{} · {} = [[]] Stunden", zahl(n), zahl(zeit)), &[n * zeit]), s("Aufteilen", format!("{} / [[]] = [[]] Stunden", zahl(n * zeit)), &[m, n * zeit / m])], n * zeit / m, "Stunden")
    }
}
fn bruch(text: String, mut schritte: Vec<Rechenschritt>, z: i64, n: i64) -> Rechenaufgabe {
    let t = ggt(z, n);
    let (kz, kn) = (z / t, n / t);
    if t > 1 { schritte.push(s(&format!("Mit {t} kürzen"), if kn == 1 { "= [[]]".to_string() } else { "= [[]]/[[]]".into() }, &if kn == 1 { vec![kz as f64] } else { vec![kz as f64, kn as f64] })); }
    Rechenaufgabe { text, schritte, ergebnis: z as f64 / n as f64, ergebnis_text: if kn == 1 { kz.to_string() } else { format!("{kz}/{kn}") }, einheit: String::new(), gerundet: false }
}
fn echter_bruch(w: &mut Wuerfel) -> (i64, i64) { loop { let n = ganz(w, 2, 9) as i64; let z = ganz(w, 1, n - 1) as i64; if ggt(z, n) == 1 { return (z, n); } } }
fn bruch_plus(w: &mut Wuerfel) -> Rechenaufgabe {
    let ((mut a, mut b), (mut c, mut d)) = (echter_bruch(w), loop { let x = echter_bruch(w); if x.1 != 1 { break x; } });
    let plus = w.bis(2) == 0;
    if b == d { d += 1; c = 1; }
    // Das Ergebnis bleibt positiv.
    if !plus && a * d < c * b { ((a, b), (c, d)) = ((c, d), (a, b)); }
    let haupt = b * d / ggt(b, d);
    let (x, y) = (a * haupt / b, c * haupt / d);
    let (z, r) = if plus { ("+", x + y) } else { ("-", x - y) };
    if r == 0 { return bruch_plus(w); }
    bruch(format!("Berechne {a}/{b} {z} {c}/{d}. Kürze so weit wie möglich."), vec![s("Gemeinsamer Nenner", format!("{b} und {d} passen beide in [[]]"), &[haupt as f64]), s("Erweitern", format!("= [[]]/{haupt} {z} [[]]/{haupt}"), &[x as f64, y as f64]), s("Zähler verrechnen, Nenner bleibt", format!("= [[]]/{haupt}"), &[r as f64])], r, haupt)
}
fn bruch_mal(w: &mut Wuerfel) -> Rechenaufgabe {
    let ((a, b), (c, d)) = (echter_bruch(w), echter_bruch(w));
    if w.bis(2) == 0 { bruch(format!("Berechne {a}/{b} · {c}/{d}. Kürze so weit wie möglich."), vec![s("Zähler mal Zähler, Nenner mal Nenner", format!("= ({a} · {c})/({b} · {d})"), &[]), s("Ausrechnen", "= [[]]/[[]]", &[(a * c) as f64, (b * d) as f64])], a * c, b * d) }
    else { bruch(format!("Berechne {a}/{b} : {c}/{d}. Kürze so weit wie möglich."), vec![s("Mit dem Kehrbruch malnehmen", format!("= {a}/{b} · [[]]/[[]]"), &[d as f64, c as f64]), s("Ausrechnen", "= [[]]/[[]]", &[(a * d) as f64, (b * c) as f64])], a * d, b * c) }
}
fn negativ(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, b, c) = (nicht_null(w, -12, 12), nicht_null(w, -9, -2), nicht_null(w, -9, 9));
    fertig(format!("Berechne {} - {} · {}.", zahl(a), kl(b), kl(c)), vec![s("Punkt vor Strich", format!("{} · {} = [[]]", kl(b), kl(c)), &[b * c]), s("Abziehen", format!("{} - {} = [[]]", zahl(a), kl(b * c)), &[a - b * c])], a - b * c, "")
}
fn potenzen(w: &mut Wuerfel) -> Rechenaufgabe {
    let (b, m, n) = (ganz(w, 2, 9), ganz(w, 3, 9), ganz(w, 2, 7));
    let b = zahl(b);
    match w.bis(3) {
        0 => fertig(format!("Schreibe {b}^{m} · {b}^{n} als eine Potenz. Wie heißt der neue Exponent?"), vec![s("Regel: gleiche Basis, malnehmen", "Exponenten addieren", &[]), s("Ausrechnen", format!("{m} + {n} = [[]]"), &[m + n])], m + n, ""),
        1 => fertig(format!("Schreibe {b}^{} : {b}^{n} als eine Potenz. Wie heißt der neue Exponent?", m + n), vec![s("Regel: gleiche Basis, teilen", "Exponenten subtrahieren", &[]), s("Ausrechnen", format!("{} - {n} = [[]]", m + n), &[m])], m, ""),
        _ => fertig(format!("Schreibe ({b}^{m})^{n} als eine Potenz. Wie heißt der neue Exponent?"), vec![s("Regel: Potenz einer Potenz", "Exponenten malnehmen", &[]), s("Ausrechnen", format!("{m} · {n} = [[]]"), &[m * n])], m * n, ""),
    }
}
fn gleichung(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, x, b) = (ganz(w, 2, 9), nicht_null(w, -9, 9), nicht_null(w, -12, 12));
    let r = a * x + b;
    fertig(format!("Löse die Gleichung {} {} = {}. Wie groß ist x?", mal_x(a, "x"), pm(b), zahl(r)),
        vec![s(&format!("Auf beiden Seiten {}", pm(-b)), format!("{} = [[]]", mal_x(a, "x")), &[r - b]), s(&format!("Durch {} teilen", zahl(a)), "x = [[]]", &[x])], x, "")
}
fn gleichung_beide(w: &mut Wuerfel) -> Rechenaufgabe {
    let (c, x, b) = (ganz(w, 1, 5), nicht_null(w, -7, 7), nicht_null(w, -10, 10));
    let d = ganz(w, 2, 5);
    let (a, r) = (c + d, d * x + b);
    if r == 0.0 { return gleichung_beide(w); }
    fertig(format!("Löse die Gleichung {} {} = {} {}. Wie groß ist x?", mal_x(a, "x"), pm(b), mal_x(c, "x"), pm(r)),
        vec![s(&format!("Auf beiden Seiten - {}", mal_x(c, "x")), format!("[[]]x {} = {}", pm(b), zahl(r)), &[d]), s(&format!("Auf beiden Seiten {}", pm(-b)), format!("{} = [[]]", mal_x(d, "x")), &[r - b]), s(&format!("Durch {} teilen", zahl(d)), "x = [[]]", &[x])], x, "")
}
fn lgs(w: &mut Wuerfel) -> Rechenaufgabe {
    let (x, y, a, b) = (nicht_null(w, -6, 6), nicht_null(w, -6, 6), ganz(w, 2, 5), ganz(w, 2, 5));
    // Einsetzen: y steht schon allein.
    let c = y - a * x;
    let r = b * x + y;
    if c == 0.0 { return lgs(w); }
    fertig(format!("Löse das Gleichungssystem: I: y = {} {} und II: {} + y = {}. Wie groß ist x?", mal_x(a, "x"), pm(c), mal_x(b, "x"), zahl(r)),
        vec![s("I in II einsetzen", format!("{} + {} {} = {}", mal_x(b, "x"), mal_x(a, "x"), pm(c), zahl(r)), &[]), s("Zusammenfassen", format!("[[]]x {} = {}", pm(c), zahl(r)), &[a + b]), s(&format!("Auf beiden Seiten {}", pm(-c)), format!("{} = [[]]", mal_x(a + b, "x")), &[r - c]), s(&format!("Durch {} teilen", zahl(a + b)), "x = [[]]", &[x])], x, "")
}
fn steigung(w: &mut Wuerfel) -> Rechenaufgabe {
    let (m, dx, x1, y1) = (aus(w, &[-3.0, -2.0, -1.0, -0.5, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0]), aus(w, &[2.0, 4.0, 6.0]), ganz(w, -4, 4), ganz(w, -6, 6));
    let (x2, y2) = (x1 + dx, y1 + m * dx);
    fertig(format!("Eine Gerade geht durch A({}|{}) und B({}|{}). Wie groß ist ihre Steigung m?", zahl(x1), zahl(y1), zahl(x2), zahl(y2)),
        vec![s("Formel aufschreiben", "m = (y₂ - y₁) / (x₂ - x₁)", &[]), s("Oben: Unterschied der y-Werte", format!("{} - {} = [[]]", zahl(y2), kl(y1)), &[y2 - y1]), s("Unten: Unterschied der x-Werte", format!("{} - {} = [[]]", zahl(x2), kl(x1)), &[dx]), s("Teilen", format!("m = {} / {} = [[]]", zahl(y2 - y1), zahl(dx)), &[m])], m, "")
}
fn nullstelle(w: &mut Wuerfel) -> Rechenaufgabe {
    let (m, x) = (nicht_null(w, -5, 5), nicht_null(w, -8, 8));
    let b = -m * x;
    fertig(format!("Wo schneidet die Gerade y = {} {} die x-Achse?", mal_x(m, "x"), pm(b)), vec![s("y gleich 0 setzen", format!("0 = {} {}", mal_x(m, "x"), pm(b)), &[]), s(&format!("Auf beiden Seiten {}", pm(-b)), format!("[[]] = {}", mal_x(m, "x")), &[-b]), s(&format!("Durch {} teilen", kl(m)), "x = [[]]", &[x])], x, "")
}
fn quadratisch(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, d) = (ganz(w, -5, 4), ganz(w, 1, 4) * 2.0);
    let b = a + d;
    let (p, q) = (-(a + b), a * b);
    if p == 0.0 || q == 0.0 { return quadratisch(w); }
    let (halb, wurzel) = (-p / 2.0, d / 2.0);
    fertig(format!("Löse x² {}x {} = 0 mit der p-q-Formel. Wie heißt die größere Lösung?", match pm(p).as_str() { "+ 1" => "+ ".into(), "- 1" => "- ".into(), t => t.to_string() }, pm(q)),
        vec![s("p und q ablesen", "p = [[]] und q = [[]]", &[p, q]), s("Vorderer Teil", "-p/2 = [[]]", &[halb]), s("Unter der Wurzel", format!("(p/2)² - q = {} - {} = [[]]", zahl(halb * halb), kl(q)), &[halb * halb - q]), s("Wurzel ziehen", format!("√{} = [[]]", zahl(wurzel * wurzel)), &[wurzel]), s("Kleinere Lösung", format!("x₁ = {} - {} = [[]]", zahl(halb), zahl(wurzel)), &[a]), s("Größere Lösung", format!("x₂ = {} + {} = [[]]", zahl(halb), zahl(wurzel)), &[b])], b, "")
}
fn binom(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, b, minus) = (ganz(w, 1, 5), ganz(w, 2, 9), w.bis(2) == 0);
    let m = if minus { -2.0 * a * b } else { 2.0 * a * b };
    fertig(format!("Multipliziere ({} {} {})² aus. Welche Zahl steht vor dem x?", mal_x(a, "x"), if minus { "-" } else { "+" }, zahl(b)),
        vec![s("Binomische Formel", if minus { "(a - b)² = a² - 2ab + b²" } else { "(a + b)² = a² + 2ab + b²" }, &[]), s("Erster Teil", format!("({})² = [[]]x²", mal_x(a, "x")), &[a * a]), s("Letzter Teil", format!("{}² = [[]]", zahl(b)), &[b * b]), s("Mittlerer Teil", format!("{}2 · {} · {} = [[]]x", if minus { "-" } else { "" }, mal_x(a, "x"), zahl(b)), &[m])], m, "")
}
fn pythagoras(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, b, c) = [(3.0, 4.0, 5.0), (5.0, 12.0, 13.0), (8.0, 15.0, 17.0), (7.0, 24.0, 25.0)][w.bis(4)];
    let k = aus(w, &[1.0, 2.0, 0.5, 3.0]);
    let (a, b, c) = (a * k, b * k, c * k);
    if w.bis(2) == 0 { fertig(format!("In einem rechtwinkligen Dreieck sind die Katheten {} cm und {} cm lang. Wie lang ist die Hypotenuse?", zahl(a), zahl(b)), vec![s("Formel aufschreiben", "c² = a² + b²", &[]), s("Quadrate ausrechnen", "c² = [[]] + [[]]", &[a * a, b * b]), s("Addieren", "c² = [[]]", &[c * c]), s("Wurzel ziehen", "c = [[]] cm", &[c])], c, "cm") }
    else { fertig(format!("In einem rechtwinkligen Dreieck ist die Hypotenuse {} cm lang und eine Kathete {} cm. Wie lang ist die andere Kathete?", zahl(c), zahl(a)), vec![s("Formel umstellen", "b² = c² - a²", &[]), s("Quadrate ausrechnen", "b² = [[]] - [[]]", &[c * c, a * a]), s("Abziehen", "b² = [[]]", &[b * b]), s("Wurzel ziehen", "b = [[]] cm", &[b])], b, "cm") }
}
fn kreis(w: &mut Wuerfel) -> Rechenaufgabe {
    let r = aus(w, &[2.0, 3.0, 4.0, 5.0, 6.0, 7.5, 10.0]);
    let pi = std::f64::consts::PI;
    gerundet(if w.bis(2) == 0 { let u = rund(2.0 * pi * r); fertig(format!("Ein Kreis hat den Radius {} cm. Wie groß ist sein Umfang?", zahl(r)), vec![s("Formel aufschreiben", "U = 2 · π · r", &[]), s("Einsetzen", "U = 2 · π · [[]] cm", &[r]), s("Ausrechnen", "U ≈ [[]] cm", &[u])], u, "cm") }
    else { let f = rund(pi * r * r); fertig(format!("Ein Kreis hat den Radius {} cm. Wie groß ist seine Fläche?", zahl(r)), vec![s("Formel aufschreiben", "A = π · r²", &[]), s("Quadrat ausrechnen", format!("{}² = [[]]", zahl(r)), &[r * r]), s("Ausrechnen", "A ≈ [[]] cm²", &[f])], f, "cm²") })
}
fn flaeche(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, c, h) = (ganz(w, 4, 14), ganz(w, 2, 9), ganz(w, 2, 9));
    if w.bis(2) == 0 { let x = a * h / 2.0; fertig(format!("Ein Dreieck hat die Grundseite {} cm und die Höhe {} cm. Wie groß ist die Fläche?", zahl(a), zahl(h)), vec![s("Formel aufschreiben", "A = g · h / 2", &[]), s("Einsetzen", "A = [[]] · [[]] / 2", &[a, h]), s("Ausrechnen", "A = [[]] cm²", &[x])], x, "cm²") }
    else { let x = (a + c) * h / 2.0; fertig(format!("Ein Trapez hat die parallelen Seiten {} cm und {} cm und die Höhe {} cm. Wie groß ist die Fläche?", zahl(a), zahl(c), zahl(h)), vec![s("Formel aufschreiben", "A = (a + c) / 2 · h", &[]), s("Seiten addieren und halbieren", format!("({} + {}) / 2 = [[]]", zahl(a), zahl(c)), &[(a + c) / 2.0]), s("Mal Höhe", "A = [[]] cm²", &[x])], x, "cm²") }
}
fn volumen(w: &mut Wuerfel) -> Rechenaufgabe {
    let (r, h) = (ganz(w, 2, 6), ganz(w, 4, 12));
    let (g, kegel) = (rund(std::f64::consts::PI * r * r), w.bis(2) == 0);
    let v = rund(std::f64::consts::PI * r * r * h / if kegel { 3.0 } else { 1.0 });
    gerundet(fertig(format!("Ein {} hat den Radius {} cm und die Höhe {} cm. Wie groß ist das Volumen?", if kegel { "Kegel" } else { "Zylinder" }, zahl(r), zahl(h)),
        vec![s("Formel aufschreiben", if kegel { "V = π · r² · h / 3" } else { "V = π · r² · h" }, &[]), s("Grundfläche", format!("G = π · {}² ≈ [[]] cm²", zahl(r)), &[g]), s(if kegel { "Mal Höhe, durch 3" } else { "Mal Höhe" }, "V ≈ [[]] cm³", &[v])], v, "cm³"))
}
fn sinus(w: &mut Wuerfel) -> Rechenaufgabe {
    let (c, grad) = (ganz(w, 5, 20), aus(w, &[20.0, 25.0, 35.0, 40.0, 50.0, 65.0]));
    let sin = w.bis(2) == 0;
    let f = if sin { grad.to_radians().sin() } else { grad.to_radians().cos() };
    let (name, seite, lage) = if sin { ("sin", "a", "gegenüber von α") } else { ("cos", "b", "am Winkel α an") };
    let x = rund(c * f);
    gerundet(fertig(format!("In einem rechtwinkligen Dreieck ist die Hypotenuse {} cm lang und α = {}°. Wie lang ist die Kathete, die {lage} liegt?", zahl(c), zahl(grad)).replace("die am Winkel α an liegt", "die am Winkel α anliegt"),
        vec![s("Beziehung aufschreiben", format!("{name}(α) = {seite} / c"), &[]), s("Umstellen", format!("{seite} = c · {name}(α)"), &[]), s("Einsetzen", format!("{seite} = [[]] cm · {name}([[]]°)"), &[c, grad]), s("Ausrechnen", format!("{seite} ≈ [[]] cm"), &[x])], x, "cm"))
}
fn mittelwert(w: &mut Wuerfel) -> Rechenaufgabe {
    let (n, schnitt) = (4 + w.bis(2), ganz(w, 5, 20));
    let mut l: Vec<f64> = (1..n).map(|_| schnitt + ganz(w, -4, 4)).collect();
    let rest = schnitt * n as f64 - l.iter().sum::<f64>();
    if rest < 0.0 { return mittelwert(w); }
    l.push(rest);
    let liste = l.iter().map(|x| zahl(*x)).collect::<Vec<_>>();
    fertig(format!("Berechne den Mittelwert von {}.", liste.join("; ")), vec![s("Alles addieren", format!("{} = [[]]", liste.join(" + ")), &[schnitt * n as f64]), s("Durch die Anzahl teilen", format!("{} / [[]] = [[]]", zahl(schnitt * n as f64)), &[n as f64, schnitt])], schnitt, "")
}
fn urne(w: &mut Wuerfel) -> Rechenaufgabe {
    let (r, b) = (ganz(w, 2, 6) as i64, ganz(w, 2, 6) as i64);
    let (n, mit) = (r + b, w.bis(2) == 0);
    let (r2, n2) = if mit { (r, n) } else { (r - 1, n - 1) };
    bruch(format!("In einem Beutel sind {r} rote und {b} blaue Kugeln. Du ziehst zweimal {}. Wie wahrscheinlich sind zwei rote? Schreibe einen Bruch.", if mit { "und legst die Kugel dazwischen zurück" } else { "ohne Zurücklegen" }),
        vec![s("Erste Kugel rot", format!("P₁ = [[]]/{n}"), &[r as f64]), s(if mit { "Zweite Kugel rot, wieder alle da" } else { "Zweite Kugel rot, eine rote fehlt" }, "P₂ = [[]]/[[]]", &[r2 as f64, n2 as f64]), s("Entlang des Pfads malnehmen", format!("{r}/{n} · {r2}/{n2} = [[]]/[[]]"), &[(r * r2) as f64, (n * n2) as f64])], r * r2, n * n2)
}
fn wachstum(w: &mut Wuerfel) -> Rechenaufgabe {
    let (k, p, n) = (aus(w, &[100.0, 200.0, 500.0, 1000.0, 2000.0]), aus(w, &[2.0, 3.0, 5.0, 10.0, 20.0]), ganz(w, 2, 5));
    let q = 1.0 + p / 100.0;
    let x = rund(k * q.powi(n as i32));
    gerundet(fertig(format!("Ein Guthaben von {} € wächst jedes Jahr um {} %, die Zinsen bleiben auf dem Konto. Wie hoch ist es nach {} Jahren?", zahl(k), zahl(p), zahl(n)),
        vec![s("Formel aufschreiben", "K = K₀ · qⁿ", &[]), s("Wachstumsfaktor", format!("q = 1 + {}/100 = [[]]", zahl(p)), &[q]), s("Einsetzen", format!("K = [[]] · {}^[[]]", zahl(q)), &[k, n]), s("Ausrechnen", "K ≈ [[]] €", &[x])], x, "€"))
}
fn ableitung(w: &mut Wuerfel) -> Rechenaufgabe {
    let (a, n, b, x) = (ganz(w, 2, 5), ganz(w, 2, 3), nicht_null(w, -6, 6), nicht_null(w, -3, 3));
    let hoch = if n == 2.0 { "²" } else { "³" };
    let (vorn, y) = (a * n, a * n * x.powi(n as i32 - 1) + b);
    let strich = format!("{}{}", mal_x(vorn, "x"), if n == 2.0 { "" } else { "²" });
    fertig(format!("Gegeben ist f(x) = {}{hoch} {}. Wie groß ist die Steigung an der Stelle x = {}?", mal_x(a, "x"), format!("{}x", pm(b)).replace("+ 1x", "+ x").replace("- 1x", "- x"), zahl(x)),
        vec![s("Ableiten: Exponent nach vorn, dann um 1 kleiner", format!("f'(x) = [[]]x{} {}", if n == 2.0 { "" } else { "²" }, pm(b)), &[vorn]), s("Einsetzen", format!("f'({}) = {} {}", zahl(x), strich.replace('x', &format!(" · {}", kl(x))), pm(b)), &[]), s("Ausrechnen", format!("f'({}) = [[]]", zahl(x)), &[y])], y, "")
}

// ── Naturwissenschaften ───────────────────────────────────────────────────

fn wirkungsgrad(w: &mut Wuerfel) -> Rechenaufgabe {
    let (zu, p) = (aus(w, &[200.0, 400.0, 500.0, 800.0, 1000.0, 2000.0]), aus(w, &[20.0, 25.0, 30.0, 40.0, 60.0, 75.0, 90.0]));
    let nutz = zu * p / 100.0;
    if w.bis(2) == 0 { fertig(format!("Ein Motor nimmt {} J auf und gibt {} J als Nutzenergie ab. Wie groß ist der Wirkungsgrad in Prozent?", zahl(zu), zahl(nutz)), vec![s("Formel aufschreiben", "η = E_nutz / E_zu", &[]), s("Einsetzen", "η = [[]] J / [[]] J", &[nutz, zu]), s("Ausrechnen", "η = [[]]", &[p / 100.0]), s("In Prozent", "η = [[]] %", &[p])], p, "%") }
    else { fertig(format!("Ein Gerät mit einem Wirkungsgrad von {} % nimmt {} J auf. Wie viel Nutzenergie gibt es ab?", zahl(p), zahl(zu)), vec![s("Formel umstellen", "E_nutz = η · E_zu", &[]), s("Prozent als Zahl", format!("η = {} % = [[]]", zahl(p)), &[p / 100.0]), s("Ausrechnen", format!("E_nutz = {} · {} J = [[]] J", zahl(p / 100.0), zahl(zu)), &[nutz])], nutz, "J") }
}
fn hebel(w: &mut Wuerfel) -> Rechenaufgabe {
    let (f1, l1, l2) = (aus(w, &[20.0, 30.0, 40.0, 60.0, 100.0]), aus(w, &[20.0, 40.0, 60.0]), aus(w, &[10.0, 20.0, 50.0, 80.0]));
    if l1 == l2 { return hebel(w); }
    let m = f1 * l1;
    fertig(format!("An einem Hebel zieht links die Kraft {} N im Abstand {} cm vom Drehpunkt. Welche Kraft hält rechts im Abstand {} cm das Gleichgewicht?", zahl(f1), zahl(l1), zahl(l2)),
        vec![s("Hebelgesetz", "F₁ · l₁ = F₂ · l₂", &[]), s("Linke Seite", "[[]] N · [[]] cm = [[]] N·cm", &[f1, l1, m]), s(&format!("Durch {} cm teilen", zahl(l2)), "F₂ = [[]] N", &[m / l2])], m / l2, "N")
}
fn umrechnen(w: &mut Wuerfel) -> Rechenaufgabe {
    let k = ganz(w, 1, 10) * 18.0;
    if w.bis(2) == 0 { fertig(format!("Rechne {} km/h in m/s um.", zahl(k)), vec![s("Merke", "1 m/s = 3,6 km/h", &[]), s("Durch 3,6 teilen", format!("{} / 3,6 = [[]] m/s", zahl(k)), &[k / 3.6])], (k / 3.6).round(), "m/s") }
    else { let v = (k / 3.6).round(); fertig(format!("Rechne {} m/s in km/h um.", zahl(v)), vec![s("Merke", "1 m/s = 3,6 km/h", &[]), s("Mal 3,6 nehmen", format!("{} · 3,6 = [[]] km/h", zahl(v)), &[k])], k, "km/h") }
}
fn hoehenenergie(w: &mut Wuerfel) -> Rechenaufgabe {
    let (m, h) = (aus(w, &[2.0, 5.0, 20.0, 50.0, 80.0]), aus(w, &[1.5, 2.0, 4.0, 10.0, 20.0]));
    fertig(format!("Ein Körper mit der Masse {} kg wird {} m hochgehoben (g = 10 N/kg). Wie groß ist seine Höhenenergie?", zahl(m), zahl(h)), vec![s("Formel aufschreiben", "E = m · g · h", &[]), s("Einsetzen", "E = [[]] kg · 10 N/kg · [[]] m", &[m, h]), s("Ausrechnen", "E = [[]] J", &[m * h * 10.0])], m * h * 10.0, "J")
}
fn bewegungsenergie(w: &mut Wuerfel) -> Rechenaufgabe {
    let (m, v) = (aus(w, &[2.0, 10.0, 60.0, 800.0, 1200.0]), aus(w, &[2.0, 3.0, 5.0, 10.0, 20.0]));
    let e = 0.5 * m * v * v;
    fertig(format!("Ein Körper mit der Masse {} kg bewegt sich mit {} m/s. Wie groß ist seine Bewegungsenergie?", zahl(m), zahl(v)), vec![s("Formel aufschreiben", "E = 1/2 · m · v²", &[]), s("Quadrat ausrechnen", format!("{}² = [[]]", zahl(v)), &[v * v]), s("Einsetzen", format!("E = 0,5 · [[]] · {}", zahl(v * v)), &[m]), s("Ausrechnen", "E = [[]] J", &[e])], e, "J")
}
fn massenanteil(w: &mut Wuerfel) -> Rechenaufgabe {
    let (m, p) = (aus(w, &[50.0, 200.0, 250.0, 400.0, 500.0]), aus(w, &[2.0, 4.0, 5.0, 10.0, 20.0]));
    let x = m * p / 100.0;
    if w.bis(2) == 0 { fertig(format!("In {} g Lösung sind {} g Salz. Wie groß ist der Massenanteil in Prozent?", zahl(m), zahl(x)), vec![s("Formel aufschreiben", "w = m(Stoff) / m(Lösung)", &[]), s("Einsetzen", "w = [[]] g / [[]] g", &[x, m]), s("Ausrechnen", "w = [[]]", &[p / 100.0]), s("In Prozent", "w = [[]] %", &[p])], p, "%") }
    else { fertig(format!("Du brauchst {} g einer Salzlösung mit {} % Massenanteil. Wie viel Gramm Salz gehören hinein?", zahl(m), zahl(p)), vec![s("Formel umstellen", "m(Salz) = w · m(Lösung)", &[]), s("Prozent als Zahl", format!("w = {} % = [[]]", zahl(p)), &[p / 100.0]), s("Ausrechnen", format!("m(Salz) = {} · {} g = [[]] g", zahl(p / 100.0), zahl(m)), &[x])], x, "g") }
}

macro_rules! eigen { ($k:literal, $f:literal, $n:literal, $r:literal, [$($s:literal),*], $b:ident) => { Rechenthema { kuerzel: $k, fach: $f, name: $n, regel: $r, stichworte: &[$($s),*], bau: Bau::Eigen($b) } } }
macro_rules! formel { ($k:literal, $f:literal, $n:literal, $r:literal, [$($s:literal),*], $g:expr, $b:expr, $c:expr, $t:expr) => { Rechenthema { kuerzel: $k, fach: $f, name: $n, regel: $r, stichworte: &[$($s),*], bau: Bau::Produkt { g: $g, b: &$b, c: &$c, texte: $t } } } }

pub static THEMEN: &[Rechenthema] = &[
    eigen!("negativ", "Mathematik", "Negative Zahlen", "Punkt vor Strich. Minus mal minus gibt plus.", ["negativ", "rationale zahl", "ganze zahl", "vorzeichen"], negativ),
    eigen!("bruch-plus", "Mathematik", "Brüche addieren und subtrahieren", "Erst auf denselben Nenner bringen, dann nur die Zähler verrechnen.", ["bruch", "brüche"], bruch_plus),
    eigen!("bruch-mal", "Mathematik", "Brüche multiplizieren und dividieren", "Zähler mal Zähler, Nenner mal Nenner. Geteilt wird mit dem Kehrbruch.", ["bruch", "brüche"], bruch_mal),
    eigen!("dreisatz", "Mathematik", "Dreisatz", "Erst auf eins rechnen, dann auf die gesuchte Menge.", ["dreisatz", "proportional", "zuordnung"], dreisatz),
    eigen!("prozent", "Mathematik", "Prozentrechnung", "W = G · p / 100", ["prozent"], prozent),
    eigen!("veraendert", "Mathematik", "Prozentual mehr oder weniger", "Neuer Wert = alter Wert · q, mit q = 1 ± p/100", ["prozent", "wachstumsfaktor"], veraendert),
    eigen!("zinsen", "Mathematik", "Zinsen", "Z = K · p / 100 · Monate / 12", ["zins"], zinsen),
    eigen!("mittelwert", "Mathematik", "Mittelwert", "Alles addieren und durch die Anzahl teilen.", ["mittelwert", "durchschnitt", "statisti", "daten"], mittelwert),
    eigen!("potenzen", "Mathematik", "Potenzgesetze", "Gleiche Basis: beim Malnehmen Exponenten addieren, beim Teilen subtrahieren.", ["potenz", "exponent"], potenzen),
    eigen!("gleichung", "Mathematik", "Gleichungen lösen", "Auf beiden Seiten immer dasselbe rechnen, bis x allein steht.", ["gleichung", "term"], gleichung),
    eigen!("gleichung-beide", "Mathematik", "Gleichungen mit x auf beiden Seiten", "Erst alle x auf eine Seite, dann alle Zahlen auf die andere.", ["gleichung"], gleichung_beide),
    eigen!("lgs", "Mathematik", "Lineare Gleichungssysteme", "Eine Gleichung in die andere einsetzen, dann bleibt nur eine Unbekannte.", ["gleichungssystem", "lgs"], lgs),
    eigen!("steigung", "Mathematik", "Steigung einer Geraden", "m = (y₂ - y₁) / (x₂ - x₁)", ["lineare funktion", "steigung", "gerade"], steigung),
    eigen!("nullstelle", "Mathematik", "Nullstelle einer Geraden", "Bei der Nullstelle ist y = 0.", ["lineare funktion", "nullstelle", "gerade"], nullstelle),
    eigen!("binom", "Mathematik", "Binomische Formeln", "(a ± b)² = a² ± 2ab + b²", ["binom", "ausmultiplizieren"], binom),
    eigen!("quadratisch", "Mathematik", "Quadratische Gleichungen", "x = -p/2 ± √((p/2)² - q)", ["quadratisch", "parabel", "pq-formel", "p-q-formel"], quadratisch),
    eigen!("flaeche", "Mathematik", "Fläche von Dreieck und Trapez", "Dreieck: A = g · h / 2. Trapez: A = (a + c) / 2 · h", ["dreieck", "trapez", "fläche"], flaeche),
    eigen!("pythagoras", "Mathematik", "Satz des Pythagoras", "a² + b² = c², c liegt gegenüber vom rechten Winkel.", ["pythagoras", "rechtwinklig"], pythagoras),
    eigen!("kreis", "Mathematik", "Kreis", "U = 2 · π · r und A = π · r²", ["kreis"], kreis),
    eigen!("volumen", "Mathematik", "Zylinder und Kegel", "Zylinder: V = π · r² · h. Kegel: ein Drittel davon.", ["zylinder", "kegel", "volumen", "körper"], volumen),
    eigen!("sinus", "Mathematik", "Sinus und Kosinus", "sin(α) = Gegenkathete / Hypotenuse, cos(α) = Ankathete / Hypotenuse", ["sinus", "kosinus", "cosinus", "trigonometrie"], sinus),
    eigen!("urne", "Mathematik", "Wahrscheinlichkeit in zwei Stufen", "Entlang eines Pfads im Baumdiagramm wird malgenommen.", ["wahrscheinlich", "zufall", "baumdiagramm", "stochastik"], urne),
    eigen!("wachstum", "Mathematik", "Exponentielles Wachstum", "K = K₀ · qⁿ", ["exponential", "exponentiell", "wachstum"], wachstum),
    eigen!("ableitung", "Mathematik", "Ableitung an einer Stelle", "Aus a · xⁿ wird n · a · xⁿ⁻¹.", ["ableitung", "differential", "tangente"], ableitung),
    formel!("geschwindigkeit", "Physik", "Geschwindigkeit", "s = v · t", ["geschwindigkeit", "gleichförmig", "bewegung"], [("s", "km"), ("v", "km/h"), ("t", "h")], [30.0, 40.0, 50.0, 60.0, 72.0, 80.0, 90.0, 100.0, 120.0], [0.5, 1.5, 2.0, 2.5, 3.0, 4.0],
        ["Ein Zug fährt {c} lang mit {b}. Wie weit kommt er?", "Ein Auto schafft {a} in {c}. Wie schnell fährt es im Durchschnitt?", "Wie lange braucht ein Auto für {a}, wenn es {b} fährt?"]),
    eigen!("umrechnen", "Physik", "km/h und m/s umrechnen", "1 m/s = 3,6 km/h", ["geschwindigkeit", "bewegung"], umrechnen),
    formel!("beschleunigung", "Physik", "Beschleunigung", "v = a · t, aus dem Stand", ["beschleunig"], [("v", "m/s"), ("a", "m/s²"), ("t", "s")], [1.5, 2.0, 2.5, 3.0, 4.0], [2.0, 3.0, 4.0, 5.0, 6.0, 8.0],
        ["Ein Auto beschleunigt aus dem Stand {c} lang mit {b}. Wie schnell ist es dann?", "Ein Motorrad erreicht aus dem Stand in {c} die Geschwindigkeit {a}. Wie groß ist die Beschleunigung?", "Ein Auto beschleunigt aus dem Stand mit {b}. Nach welcher Zeit fährt es {a}?"]),
    formel!("kraft", "Physik", "Kraft und Beschleunigung", "F = m · a", ["kraft", "kräfte", "newton"], [("F", "N"), ("m", "kg"), ("a", "m/s²")], [2.0, 5.0, 40.0, 60.0, 800.0, 1200.0], [0.5, 1.5, 2.0, 2.5, 3.0],
        ["Welche Kraft braucht man, um einen Körper mit der Masse {b} mit {c} zu beschleunigen?", "Die Kraft {a} beschleunigt einen Körper mit {c}. Welche Masse hat er?", "Auf einen Körper mit der Masse {b} wirkt die Kraft {a}. Wie stark wird er beschleunigt?"]),
    formel!("gewichtskraft", "Physik", "Gewichtskraft", "F = m · g", ["gewichtskraft", "ortsfaktor", "masse", "kraft"], [("F", "N"), ("m", "kg"), ("g", "N/kg")], [0.5, 2.0, 5.0, 12.0, 50.0, 70.0], [1.6, 3.7, 10.0],
        ["Ein Körper hat die Masse {b}. Wie groß ist seine Gewichtskraft an einem Ort mit dem Ortsfaktor {c}?", "An einem Ort mit dem Ortsfaktor {c} wirkt auf einen Körper die Gewichtskraft {a}. Welche Masse hat er?", "Auf einen Körper mit der Masse {b} wirkt die Gewichtskraft {a}. Wie groß ist der Ortsfaktor?"]),
    formel!("dichte", "Physik", "Dichte", "m = ρ · V", ["dichte"], [("m", "g"), ("ρ", "g/cm³"), ("V", "cm³")], [0.5, 0.9, 2.7, 7.9, 8.9], [10.0, 20.0, 50.0, 100.0, 200.0],
        ["Ein Würfel hat das Volumen {c} und die Dichte {b}. Welche Masse hat er?", "Ein Körper wiegt {a} und hat das Volumen {c}. Wie groß ist seine Dichte?", "Ein Stoff hat die Dichte {b}. Welches Volumen haben {a} davon?"]),
    formel!("druck", "Physik", "Druck", "F = p · A", ["druck"], [("F", "N"), ("p", "N/cm²"), ("A", "cm²")], [2.0, 5.0, 10.0, 20.0, 50.0], [4.0, 10.0, 20.0, 25.0, 50.0],
        ["Auf eine Fläche von {c} wirkt der Druck {b}. Wie groß ist die Kraft?", "Die Kraft {a} drückt auf eine Fläche von {c}. Wie groß ist der Druck?", "Bei welcher Fläche erzeugt die Kraft {a} den Druck {b}?"]),
    formel!("arbeit", "Physik", "Arbeit", "W = F · s", ["mechanische arbeit", "arbeit", "energie"], [("W", "J"), ("F", "N"), ("s", "m")], [20.0, 50.0, 100.0, 200.0, 500.0], [2.0, 3.0, 5.0, 10.0, 12.0],
        ["Du ziehst einen Schlitten {c} weit mit der Kraft {b}. Wie viel Arbeit verrichtest du?", "Auf einer Strecke von {c} wird die Arbeit {a} verrichtet. Wie groß war die Kraft?", "Mit der Kraft {b} wird die Arbeit {a} verrichtet. Wie lang ist der Weg?"]),
    eigen!("hebel", "Physik", "Hebelgesetz", "F₁ · l₁ = F₂ · l₂", ["hebel", "drehmoment"], hebel),
    eigen!("hoehenenergie", "Physik", "Höhenenergie", "E = m · g · h", ["höhenenergie", "lageenergie", "potentielle", "potenzielle", "energie"], hoehenenergie),
    eigen!("bewegungsenergie", "Physik", "Bewegungsenergie", "E = 1/2 · m · v²", ["bewegungsenergie", "kinetisch", "energie"], bewegungsenergie),
    formel!("ohm", "Physik", "Ohmsches Gesetz", "U = R · I", ["ohm", "widerstand", "stromkreis", "spannung", "elektri"], [("U", "V"), ("R", "Ω"), ("I", "A")], [5.0, 10.0, 20.0, 50.0, 100.0], [0.2, 0.5, 1.5, 2.0, 3.0],
        ["Durch einen Widerstand von {b} fließt ein Strom von {c}. Wie groß ist die Spannung?", "Bei einer Spannung von {a} fließt ein Strom von {c}. Wie groß ist der Widerstand?", "An einem Widerstand von {b} liegt die Spannung {a}. Wie groß ist die Stromstärke?"]),
    formel!("leistung", "Physik", "Elektrische Leistung", "P = U · I", ["leistung", "elektri", "stromkreis"], [("P", "W"), ("U", "V"), ("I", "A")], [5.0, 12.0, 24.0, 230.0], [0.5, 2.0, 3.0, 4.0, 10.0],
        ["Ein Gerät läuft mit {b}, dabei fließen {c}. Wie groß ist die Leistung?", "Ein Gerät mit der Leistung {a} zieht einen Strom von {c}. Mit welcher Spannung läuft es?", "Ein Gerät mit {a} läuft an {b}. Wie groß ist die Stromstärke?"]),
    formel!("stromkosten", "Physik", "Elektrische Energie", "E = P · t", ["kilowattstunde", "elektrische energie", "stromverbrauch", "leistung"], [("E", "kWh"), ("P", "kW"), ("t", "h")], [0.5, 1.5, 2.0, 3.0], [2.0, 3.0, 4.0, 6.0, 8.0],
        ["Ein Heizgerät mit {b} läuft {c} lang. Wie viel Energie braucht es?", "Ein Gerät braucht in {c} genau {a}. Wie groß ist seine Leistung?", "Wie lange kann ein Gerät mit {b} laufen, bis es {a} verbraucht hat?"]),
    formel!("welle", "Physik", "Wellen", "c = λ · f", ["welle", "schall", "frequenz"], [("c", "m/s"), ("λ", "m"), ("f", "Hz")], [0.5, 2.0, 4.0, 10.0], [10.0, 50.0, 85.0, 170.0],
        ["Eine Welle hat die Wellenlänge {b} und die Frequenz {c}. Wie schnell breitet sie sich aus?", "Eine Welle breitet sich mit {a} aus und hat die Frequenz {c}. Wie groß ist die Wellenlänge?", "Eine Welle breitet sich mit {a} aus, ihre Wellenlänge ist {b}. Wie groß ist die Frequenz?"]),
    formel!("stoffmenge", "Chemie", "Stoffmenge und Masse", "m = n · M", ["stoffmenge", "molare", "mol"], [("m", "g"), ("n", "mol"), ("M", "g/mol")], [0.25, 0.5, 2.0, 3.0, 4.0], [18.0, 32.0, 40.0, 44.0, 58.5],
        ["Ein Stoff hat die molare Masse {c}. Welche Masse haben {b} davon?", "Ein Stoff hat die molare Masse {c}. Welche Stoffmenge steckt in {a}?", "{b} eines Stoffs wiegen {a}. Wie groß ist die molare Masse?"]),
    formel!("konzentration", "Chemie", "Konzentration", "n = c · V", ["konzentration", "lösung", "säure", "lauge", "titration"], [("n", "mol"), ("c", "mol/l"), ("V", "l")], [0.1, 0.5, 1.0, 2.0], [0.25, 0.5, 2.0, 3.0],
        ["Eine Lösung hat die Konzentration {b}. Welche Stoffmenge steckt in {c}?", "In {c} Lösung sind {a} gelöst. Wie groß ist die Konzentration?", "Eine Lösung hat die Konzentration {b}. In welchem Volumen stecken {a}?"]),
    eigen!("massenanteil", "Chemie", "Massenanteil", "w = m(Stoff) / m(Lösung)", ["massenanteil", "lösung", "gemisch"], massenanteil),
    eigen!("wirkungsgrad", "NwT", "Wirkungsgrad", "η = E_nutz / E_zu", ["wirkungsgrad", "energie"], wirkungsgrad),
    formel!("uebersetzung", "NwT", "Übersetzung bei Zahnrädern", "z₂ = i · z₁", ["zahnrad", "zahnräder", "getriebe", "übersetzung"], [("z₂", "Zähne"), ("i", ""), ("z₁", "Zähne")], [2.0, 2.5, 3.0, 4.0], [12.0, 16.0, 20.0, 24.0],
        ["Ein Zahnrad mit {c}n treibt ein größeres an. Das Übersetzungsverhältnis ist {b}. Wie viele Zähne hat das große?", "Ein Zahnrad mit {c}n treibt eins mit {a}n an. Wie groß ist das Übersetzungsverhältnis?", "Das große Zahnrad hat {a}, das Übersetzungsverhältnis ist {b}. Wie viele Zähne hat das kleine?"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Setzt die Werte in die Lücken.
    fn voll(x: &Rechenschritt) -> String { let mut w = x.werte.iter(); x.zeile.split("[[]]").enumerate().map(|(i, t)| if i == 0 { t.to_string() } else { format!("{}{t}", zahl(*w.next().unwrap())) }).collect() }

    #[test]
    fn geld_hat_zwei_stellen() {
        for (a, b) in [("7 kg kosten 3,5 €.", "7 kg kosten 3,50 €."), ("12 €", "12 €"), ("0,25 € und 1,5 €", "0,25 € und 1,50 €"), ("1,5 kg", "1,5 kg"), ("[[]] €", "[[]] €")] { assert_eq!(geld(a), b); }
    }

    #[test]
    fn jede_aufgabe_geht_auf() {
        for t in THEMEN {
            let mut texte = std::collections::BTreeSet::new();
            for start in 0..400 {
                let a = t.aufgabe(start);
                let wo = format!("{} {start}: {a:?}", t.kuerzel);
                assert!(!a.text.contains(['{', '}', '\0']) && !a.text.contains("  ") && a.text.contains(['.', '?']), "{wo}");
                assert!(a.schritte.len() >= 2 && a.schritte.iter().any(|x| !x.werte.is_empty()), "{wo}");
                for x in &a.schritte {
                    assert_eq!(x.zeile.matches("[[]]").count(), x.werte.len(), "{wo}");
                    for w in &x.werte { assert!(w.is_finite() && zahl_stimmt(&zahl(*w), *w, false), "{} nicht genau darstellbar: {wo}", zahl(*w)); }
                    let zeile = voll(x);
                    assert!(!zeile.contains("- -") && !zeile.contains("+ -") && !zeile.contains("  ") && !zeile.contains("· -"), "{zeile} in {wo}");
                }
                assert!(a.stimmt(&a.ergebnis_text) && a.stimmt(&format!("{} {}", a.ergebnis_text, a.einheit)), "{wo}");
                assert!(!a.stimmt("") && !a.stimmt(&zahl(a.ergebnis + 1.0 + a.ergebnis.abs() * 0.1)), "{wo}");
                // Der letzte Schritt nennt genau das Ergebnis.
                let l = &a.schritte.last().unwrap().werte;
                let ende = if a.ergebnis_text.contains('/') { let n = a.schritte.last().unwrap(); if l.len() >= 2 { l[l.len() - 2] / l[l.len() - 1] } else { let nenner: f64 = n.zeile.rsplit('/').next().unwrap().parse().unwrap(); l[0] / nenner } } else { l[l.len() - 1] };
                assert!((ende - a.ergebnis).abs() < 1e-9, "{ende} in {wo}");
                texte.insert(a.text);
            }
            assert!(texte.len() >= 12, "{} hat nur {} verschiedene Aufgaben", t.kuerzel, texte.len());
        }
        let namen: std::collections::BTreeSet<_> = THEMEN.iter().map(|t| t.kuerzel).collect();
        assert_eq!(namen.len(), THEMEN.len());
    }

    /// Rechnet die Zeilen, in denen auf beiden Seiten nur Zahlen stehen, mit einem eigenen kleinen Rechner nach.
    #[test]
    fn rechenwege_stimmen() {
        fn wert(t: &str) -> Option<f64> {
            let z: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
            fn summe(z: &[char], i: &mut usize) -> Option<f64> { let mut a = mal(z, i)?; while let Some(c @ ('+' | '-')) = z.get(*i) { *i += 1; let b = mal(z, i)?; if *c == '+' { a += b } else { a -= b } } Some(a) }
            fn mal(z: &[char], i: &mut usize) -> Option<f64> { let mut a = eins(z, i)?; while let Some(c @ ('·' | '/')) = z.get(*i) { *i += 1; let b = eins(z, i)?; if *c == '·' { a *= b } else { a /= b } } Some(a) }
            fn eins(z: &[char], i: &mut usize) -> Option<f64> {
                let mut x = match z.get(*i)? { '(' => { *i += 1; let a = summe(z, i)?; if z.get(*i) != Some(&')') { return None; } *i += 1; a } '-' => { *i += 1; -eins(z, i)? } '√' => { *i += 1; eins(z, i)?.sqrt() } c if c.is_ascii_digit() => { let von = *i; while z.get(*i).is_some_and(|c| c.is_ascii_digit() || *c == ',') { *i += 1; } z[von..*i].iter().collect::<String>().replace(',', ".").parse().ok()? } _ => return None };
                if z.get(*i) == Some(&'²') { *i += 1; x *= x; }
                Some(x)
            }
            let mut i = 0;
            let r = summe(&z, &mut i)?;
            (i == z.len()).then_some(r)
        }
        assert_eq!(wert("2 + 3 · (-4)²/8"), Some(8.0));
        let mut geprueft = std::collections::BTreeSet::new();
        // „1 m/s = 3,6 km/h“ stimmt nur mit den Einheiten.
        for t in THEMEN { for start in 0..200 { for x in t.aufgabe(start).schritte.into_iter().filter(|x| x.was != "Merke") {
            let mut z = voll(&x);
            for e in [" N·cm", " cm³", " cm²", " cm", " km/h", " m/s", " Stunden", " kg", " N", " J", " g", " €"] { z = z.replace(e, ""); }
            z = z.replace(" %", "/100");
            let seiten: Vec<f64> = z.split(['=', '≈']).filter_map(wert).collect();
            if seiten.len() >= 2 && !z.contains('π') { for p in seiten.windows(2) { assert!((p[0] - p[1]).abs() < 1e-6 + p[0].abs() * 1e-9, "{}: {} ({:?})", t.kuerzel, z, seiten); } geprueft.insert(t.kuerzel); }
        } } }
        assert!(geprueft.len() >= 15, "{geprueft:?}");
    }

    /// Setzt das Ergebnis in die Aufgabe ein, wo das unabhängig vom Rechenweg geht.
    #[test]
    fn probe_durch_einsetzen() {
        let zahlen = |t: &str| regex_lite(t);
        fn regex_lite(t: &str) -> Vec<f64> { let mut aus = vec![]; let mut z = String::new(); for c in t.chars().chain([' ']) { if c.is_ascii_digit() || c == ',' && !z.is_empty() || c == '-' && z.is_empty() { z.push(c); } else { if let Ok(x) = z.trim_end_matches(',').replace(',', ".").parse::<f64>() { aus.push(x); } z.clear(); } } aus }
        for start in 0..300 {
            let a = thema("steigung").unwrap().aufgabe(start);
            let z = zahlen(&a.text);
            assert!((z[1] + a.ergebnis * (z[2] - z[0]) - z[3]).abs() < 1e-9, "{}", a.text);
            let a = thema("geschwindigkeit").unwrap().aufgabe(start);
            let z = zahlen(&a.text);
            let gut = if a.einheit == "km" { a.ergebnis == z[0] * z[1] } else { (a.ergebnis * z[1] - z[0]).abs() < 1e-9 };
            assert!(gut, "{a:?}");
            let a = thema("pythagoras").unwrap().aufgabe(start);
            let z = zahlen(&a.text);
            let gut = if a.text.contains("Katheten") { z[0].hypot(z[1]) } else { (z[0] * z[0] - z[1] * z[1]).sqrt() };
            assert!((gut - a.ergebnis).abs() < 1e-9, "{a:?}");
            let a = thema("quadratisch").unwrap().aufgabe(start);
            let (p, q) = (a.schritte[0].werte[0], a.schritte[0].werte[1]);
            assert!((a.ergebnis * a.ergebnis + p * a.ergebnis + q).abs() < 1e-9 && a.ergebnis > -p / 2.0, "{a:?}");
        }
    }

    #[test]
    fn stufen_fuehren_zum_alleine_rechnen() {
        use Rechenstufe::*;
        let s = Rechenstand::default().nach(true, false);
        assert_eq!((s.stufe, s.gesamt), (Luecken, 0));
        let s = s.nach(true, false).nach(true, false);
        assert_eq!((s.stufe, s.reihe, s.richtig), (Allein, 0, 2));
        let t = s.clone().nach(true, false).nach(true, false).nach(true, false);
        assert!(t.sitzt() && !s.sitzt());
        let z = s.nach(false, false);
        assert_eq!(z.stufe, Allein, "ein Fehler ist kein Rückschritt");
        assert_eq!(z.nach(false, true).stufe, Luecken);
    }

    #[test]
    fn themen_passen_zum_lernzettel() {
        let n = |f, t| passende(f, t).iter().map(|t| t.kuerzel).collect::<Vec<_>>();
        assert!(n("Mathematik", "Quadratische Funktionen und Parabeln").contains(&"quadratisch"));
        assert!(n("Physik", "Gleichförmige Bewegung").contains(&"geschwindigkeit"));
        assert!(n("NwT", "Energie und Wirkungsgrad").contains(&"wirkungsgrad"));
        assert!(n("Deutsch", "Kreis und Prozent").is_empty());
    }

    #[test]
    fn eingaben_werden_verstanden() {
        assert!(zahl_stimmt("1 200", 1200.0, false) && zahl_stimmt("-0,5", -0.5, false) && zahl_stimmt("= 12,50 €", 12.5, false) && !zahl_stimmt("121", 120.0, false));
        assert!(zahl_stimmt("28,3", 28.27, true) && !zahl_stimmt("29", 28.27, true));
        let b = Rechenaufgabe { text: String::new(), schritte: vec![], ergebnis: 5.0 / 6.0, ergebnis_text: "5/6".into(), einheit: String::new(), gerundet: false };
        assert!(b.stimmt("5/6") && b.stimmt("10/12") && b.stimmt("0,83") && !b.stimmt("4/6"));
    }
}
