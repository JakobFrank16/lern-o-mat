//! Plausibilitätsprüfung abgelesener Texte: Wörterbuch, Lektüre, Formeln. Ohne KI.
use gemeinsam::{Stelle, StellenArt};
use regex::Regex;
use spellbook::Dictionary;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::sync::LazyLock;

static WORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{L}+(?:['’-]\p{L}+)*").unwrap());
static LATEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$[^$\n]*\$|\\[A-Za-z]+").unwrap());

/// Fachwörter je Schulfach, eine Zeile „Fach: Wörter“.
static FACHBEGRIFFE: LazyLock<BTreeMap<&str, Vec<String>>> = LazyLock::new(|| include_str!("../fachbegriffe.txt").lines()
    .filter_map(|z| z.split_once(": ")).map(|(f, w)| (f, w.split_whitespace().map(String::from).collect())).collect());

/// Buchstabengruppen, die in Handschrift gleich aussehen: gelesen, gemeint.
const VERWECHSLUNG: &[(&str, &str)] = &[
    ("tl", "H"), ("fl", "H"), ("rn", "m"), ("m", "rn"), ("cl", "d"), ("ii", "ü"), ("li", "h"), ("ri", "n"), ("i", "ü"), ("ä", "a"), ("a", "ä"), ("u", "ü"), ("o", "ö"),
];

#[derive(Default)]
pub struct Pruefer {
    de: Option<Dictionary>,
    fr: Option<Dictionary>,
    en: Option<Dictionary>,
}

impl Pruefer {
    /// Wörterbücher (UTF-8) aus dem Ordner; fehlende werden übersprungen.
    pub fn lade(ordner: &Path) -> Self {
        let eins = |name: &str| {
            let aff = std::fs::read_to_string(ordner.join(format!("{name}.aff"))).ok()?;
            let dic = std::fs::read_to_string(ordner.join(format!("{name}.dic"))).ok()?;
            Dictionary::new(&aff, &dic).map_err(|e| eprintln!("Wörterbuch {name}: {e}")).ok()
        };
        Self { de: eins("de"), fr: eins("fr"), en: eins("en") }
    }

    fn buecher(&self, fach: &str) -> Vec<&Dictionary> {
        // Fehlt das Wörterbuch einer Fremdsprache, wird gar nicht geprüft statt alles anzustreichen.
        let fremd = match fach { "Französisch" => &self.fr, "Englisch" => &self.en, "Latein" | "Spanisch" | "Italienisch" => return vec![], _ => return self.de.iter().collect() };
        match fremd { Some(f) => std::iter::once(f).chain(&self.de).collect(), None => vec![] }
    }

    /// `namen`: Figuren und Begriffe der Lektüre; `bestaetigt`: vom Admin bestätigte Wörter und Formeln.
    pub fn pruefe(&self, text: &str, fach: &str, namen: &[String], bestaetigt: &HashSet<String>) -> Vec<Stelle> {
        let mut aus = vec![];
        let buecher = self.buecher(fach);
        if !buecher.is_empty() {
            let kennt = |w: &str| {
                let w = w.replace('’', "'");
                let eins = |w: &str| buecher.iter().any(|b| b.check(w));
                eins(&w) || bestaetigt.contains(&w)
                    || w.rsplit_once('\'').is_some_and(|(_, r)| eins(r))
                    || (w.contains('-') && w.split('-').all(|t| t.is_empty() || eins(t)))
            };
            // Fachbegriffe zählen wie Namen: Sie gelten als richtig, und knapp Verlesenes bekommt sie als Vorschlag.
            let namen: Vec<String> = namen.iter().chain(FACHBEGRIFFE.get(fach).into_iter().flatten()).cloned().collect();
            self.woerter(text, &namen, &kennt, &mut aus);
        }
        if matches!(fach, "Physik" | "NwT" | "Technik") {
            formeln(text, bestaetigt, &mut aus);
        }
        aus.sort_by_key(|s| (s.von, !s.formel));
        // Formeln gehen vor; was sich überschneidet, fällt weg.
        let mut ende = 0;
        aus.retain(|s| { let frei = s.von >= ende; if frei { ende = s.bis; } frei });
        aus
    }

    fn woerter(&self, text: &str, namen: &[String], kennt: &dyn Fn(&str) -> bool, aus: &mut Vec<Stelle>) {
        let latex: Vec<_> = LATEX.find_iter(text).map(|m| m.range()).collect();
        let treffer: Vec<_> = WORT.find_iter(text).filter(|m| !latex.iter().any(|l| l.start < m.end() && m.start() < l.end)).collect();
        let klar = |w: &str| w.chars().count() < 2 || (w.chars().count() < 5 && w.chars().all(char::is_uppercase)) || kennt(w)
            || namen.iter().any(|n| n == w || w.strip_suffix('s') == Some(n) || n.split(' ').any(|t| t == w));
        let mut i = 0;
        while i < treffer.len() {
            let m = treffer[i];
            i += 1;
            let m_klar = klar(m.as_str());
            // Zweiteilige Namen wie „Mi Tzü“ zusammen vergleichen, auch wenn ein Teil für sich stimmt.
            let gross = |w: &str| w.starts_with(char::is_uppercase);
            if let Some(n) = treffer.get(i).filter(|n| &text[m.end()..n.start()] == " " && gross(m.as_str()) && gross(n.as_str()) && !(m_klar && klar(n.as_str()))) {
                let paar = format!("{} {}", m.as_str(), n.as_str());
                if let Some(v) = aus_liste(&paar, namen) {
                    aus.push(Stelle { von: m.start(), bis: n.end(), art: StellenArt::Vorschlag, formel: false, vorschlaege: vec![v] });
                    i += 1;
                    continue;
                }
            }
            if m_klar {
                continue;
            }
            let w = m.as_str();
            let mut v: Vec<String> = aus_liste(w, namen).into_iter().collect();
            if v.is_empty() { v = tausche(w).into_iter().filter(|x| kennt(x)).collect(); }
            if v.is_empty() { v = aehnlich(w).into_iter().filter(|x| kennt(x)).collect(); }
            let art = match v.len() { 0 => StellenArt::Unbekannt, 1 => StellenArt::Vorschlag, _ => StellenArt::Mehrdeutig };
            aus.push(Stelle { von: m.start(), bis: m.end(), art, formel: false, vorschlaege: v });
        }
    }
}

/// Alle Schreibweisen, die durch Vertauschen von u und v entstehen.
fn tausche(w: &str) -> BTreeSet<String> {
    let stellen: Vec<usize> = w.char_indices().filter(|(_, c)| "uvUV".contains(*c)).map(|(i, _)| i).collect();
    if stellen.is_empty() || stellen.len() > 7 {
        return BTreeSet::new();
    }
    (1..1u32 << stellen.len()).map(|wahl| {
        w.char_indices().map(|(i, c)| match stellen.iter().position(|s| *s == i) {
            Some(n) if wahl >> n & 1 == 1 => match c { 'u' => 'v', 'v' => 'u', 'U' => 'V', _ => 'U' },
            _ => c,
        }).collect()
    }).collect()
}

fn aehnlich(w: &str) -> BTreeSet<String> {
    VERWECHSLUNG.iter().flat_map(|(schlecht, gut)| w.match_indices(schlecht).map(move |(i, _)| format!("{}{gut}{}", &w[..i], &w[i + schlecht.len()..])))
        .filter(|x| !x.chars().skip(1).any(char::is_uppercase)).collect()
}

fn abstand(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut zeile: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut links_oben = std::mem::replace(&mut zeile[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let neu = (zeile[j + 1] + 1).min(zeile[j] + 1).min(links_oben + usize::from(x != *y));
            links_oben = std::mem::replace(&mut zeile[j + 1], neu);
        }
    }
    zeile[b.len()]
}

/// Der eine Eintrag, der nah genug liegt; None, wenn keiner oder mehrere gleich nah sind.
fn aus_liste(w: &str, namen: &[String]) -> Option<String> {
    let n = w.chars().count();
    if n < 5 {
        return None;
    }
    let grenze = (n / 5).max(1);
    let klein = w.to_lowercase();
    let mut nah: Vec<_> = namen.iter().filter(|x| x.matches(' ').count() == w.matches(' ').count())
        .map(|x| (abstand(&klein, &x.to_lowercase()), x)).filter(|x| (1..=grenze).contains(&x.0)).collect();
    nah.sort();
    (!nah.is_empty() && (nah.len() == 1 || nah[0].0 < nah[1].0)).then(|| nah[0].1.clone())
}

/// Figuren und Begriffe aus dem Wikipedia-Text zu einem Werk.
pub fn begriffe_aus(titel: &str, text: &str, p: &Pruefer) -> Vec<String> {
    static GROSS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-ZÄÖÜ][a-zäöüß]+").unwrap());
    let Some(de) = &p.de else { return vec![] };
    let (mut einzeln, mut paare) = (BTreeMap::<&str, u32>::new(), BTreeMap::<&str, u32>::new());
    let worte: Vec<_> = GROSS.find_iter(text).collect();
    for (i, m) in worte.iter().enumerate() {
        *einzeln.entry(m.as_str()).or_default() += 1;
        if let Some(n) = worte.get(i + 1).filter(|n| n.start() == m.end() + 1 && text.as_bytes()[m.end()] == b' ') {
            *paare.entry(&text[m.start()..n.end()]).or_default() += 1;
        }
    }
    let fremd = |w: &str| !de.check(w);
    let mut aus: BTreeSet<String> = paare.iter().filter(|(p, n)| p.split(' ').all(fremd) || (**n >= 2 && p.split(' ').any(fremd))).map(|(p, _)| p.to_string()).collect();
    aus.extend(einzeln.iter().filter(|(w, n)| **n >= 2 && (fremd(w) || w.chars().count() >= 9)).map(|(w, _)| w.to_string()));
    aus.extend(GROSS.find_iter(titel).map(|m| m.as_str()).filter(|w| w.chars().count() >= 5).map(String::from));
    aus.into_iter().take(400).collect()
}

// ── Formeln ───────────────────────────────────────────────────────────────

/// Jede Zeile „Größe = Term“; auch umgestellt erkannt. D steht vor einer Größe für Delta.
const FORMELN: &str = "v=s/t; v=Ds/Dt; a=v/t; a=Dv/Dt; v=a*t+v_0; s=v*t+s_0; s=a*t^2/2; s=a*t^2/2+v_0*t; s=a*t^2/2+v_0*t+s_0; v=g*t; h=g*t^2/2; s=g*t^2/2
F=m*a; F_G=m*g; G=m*g; F=m*g; F=D*s; F_R=mu*F_N; p=m*v; F=Dp/Dt; F=m*v^2/r; F_Z=m*v^2/r; v=2*pi*r/T; W=F*s; P=W/t; P=E/t; P=DE/Dt
E_kin=m*v^2/2; E=m*v^2/2; E_B=m*v^2/2; E_pot=m*g*h; E_L=m*g*h; E=m*g*h; E_Sp=D*s^2/2; E=D*s^2/2; v=l*f; c=l*f
U=R*I; P=U*I; E=U*I*t; W=U*I*t; Q=I*t; U=E/Q; U=W/Q; R=R_1+R_2; U=U_1+U_2; I=I_1+I_2; f=1/T; rho=m/V; p=F/A; E=m*c^2; Q=m*c*DT; U_1/U_2=N_1/N_2";

#[derive(Clone, Debug)]
enum Term { Zahl(f64), Name(String), Op(char, Box<Term>, Box<Term>) }

impl Term {
    fn wert(&self, w: &BTreeMap<String, f64>) -> f64 {
        match self {
            Term::Zahl(z) => *z,
            Term::Name(n) if n == "pi" => std::f64::consts::PI,
            Term::Name(n) => w[n],
            Term::Op(o, a, b) => { let (a, b) = (a.wert(w), b.wert(w)); match o { '+' => a + b, '-' => a - b, '*' => a * b, '/' => a / b, _ => a.powf(b) } }
        }
    }
    fn namen(&self, aus: &mut BTreeSet<String>) {
        match self {
            Term::Name(n) if n != "pi" => { aus.insert(n.clone()); }
            Term::Op(_, a, b) => { a.namen(aus); b.namen(aus); }
            _ => {}
        }
    }
}

struct Leser<'a> { rest: &'a str }

impl Leser<'_> {
    fn naechstes(&mut self) -> Option<char> { self.rest = self.rest.trim_start(); self.rest.chars().next() }
    fn summe(&mut self) -> Option<Term> { self.kette(&['+', '-'], Self::produkt) }
    fn produkt(&mut self) -> Option<Term> { self.kette(&['*', '/'], Self::potenz) }
    fn kette(&mut self, ops: &[char], teil: fn(&mut Self) -> Option<Term>) -> Option<Term> {
        let mut l = teil(self)?;
        while let Some(c) = self.naechstes() {
            // Nebeneinander stehende Faktoren werden malgenommen.
            let mal = ops.contains(&'*') && (c.is_alphanumeric() || c == '(');
            if !mal && !ops.contains(&c) { break; }
            if !mal { self.rest = &self.rest[c.len_utf8()..]; }
            l = Term::Op(if mal { '*' } else { c }, Box::new(l), Box::new(teil(self)?));
        }
        Some(l)
    }
    fn potenz(&mut self) -> Option<Term> {
        let a = self.atom()?;
        if self.naechstes() == Some('^') { self.rest = &self.rest[1..]; return Some(Term::Op('^', Box::new(a), Box::new(self.atom()?))); }
        Some(a)
    }
    fn atom(&mut self) -> Option<Term> {
        let c = self.naechstes()?;
        if c == '(' {
            self.rest = &self.rest[1..];
            let t = self.summe()?;
            if self.naechstes() != Some(')') { return None; }
            self.rest = &self.rest[1..];
            return Some(t);
        }
        let ende = |f: &dyn Fn(char) -> bool| self.rest.find(|x: char| !f(x)).unwrap_or(self.rest.len());
        if c.is_ascii_digit() {
            let n = ende(&|x| x.is_ascii_digit() || x == '.' || x == ',');
            let z = self.rest[..n].trim_end_matches(['.', ',']).replace(',', ".").parse().ok()?;
            self.rest = &self.rest[n..];
            return Some(Term::Zahl(z));
        }
        if !c.is_alphabetic() { return None; }
        let n = ende(&|x| x.is_alphanumeric() || x == '_');
        let name = self.rest[..n].to_string();
        self.rest = &self.rest[n..];
        Some(Term::Name(name))
    }
}

fn gleichung(s: &str) -> Option<(Term, Term)> {
    let (l, r) = s.split_once('=')?;
    let eins = |t: &str| { let mut x = Leser { rest: t }; let a = x.summe()?; x.naechstes().is_none().then_some(a) };
    Some((eins(l)?, eins(r)?))
}

fn namen_von(g: &(Term, Term)) -> BTreeSet<String> { let mut n = BTreeSet::new(); g.0.namen(&mut n); g.1.namen(&mut n); n }

/// Gilt `g` überall, wo die bekannte Formel `b` (Größe = Term) gilt? Erkennt so auch umgestellte Formeln.
fn folgt(g: &(Term, Term), b: &(Term, Term)) -> bool {
    let n = namen_von(b);
    let Term::Name(ziel) = &b.0 else { return false };
    if namen_von(g) != n { return false; }
    let mut immer = true;
    for lauf in 0..4 {
        let mut w: BTreeMap<String, f64> = n.iter().enumerate().map(|(i, x)| (x.clone(), 1.3 + 0.7 * i as f64 + 0.37 * f64::from(lauf) * (1.0 + i as f64 * 0.31))).collect();
        let gilt = |w: &BTreeMap<String, f64>| { let (a, c) = (g.0.wert(w), g.1.wert(w)); (a - c).abs() <= 1e-9 * a.abs().max(c.abs()).max(1e-9) };
        immer &= gilt(&w);
        let z = b.1.wert(&w);
        w.insert(ziel.clone(), z);
        if !gilt(&w) { return false; }
    }
    !immer // „a = a“ zählt nicht
}

static BEKANNT: LazyLock<Vec<(Term, Term)>> = LazyLock::new(|| FORMELN.split([';', '\n']).map(|f| gleichung(f).expect(f)).collect());

/// LaTeX und Sonderzeichen in einfache Schreibweise.
pub fn einfach(s: &str) -> String {
    static REGELN: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| [
        (r"\\[()\[\]]|\$", " "), (r"\\(?:text|mathrm|mathbf|vec|overline)\s*\{([^{}]*)\}", "$1"), (r"_\{([^{}]*)\}", "_$1"), (r"\^\{([^{}]*)\}", "^$1"),
        (r"\\[dt]?frac\s*\{([^{}]*)\}\s*\{([^{}]*)\}", "(($1)/($2))"), (r"(?:\\Delta|Δ)\s*", "D"), (r"\\(rho|mu|pi)\b", "$1"), (r"\\lambda|λ", "l"), (r"\\(?:cdot|times)", "*"),
    ].into_iter().map(|(a, b)| (Regex::new(a).unwrap(), b)).collect());
    let mut t = s.to_string();
    for (r, b) in REGELN.iter() {
        t = r.replace_all(&t, *b).into_owned();
    }
    for (a, b) in [("²", "^2"), ("³", "^3"), ("·", "*"), ("×", "*"), ("•", "*"), ("⋅", "*"), ("−", "-"), ("½", "(1/2)"), ("₀", "_0"), ("₁", "_1"), ("₂", "_2"), ("ρ", "rho"), ("μ", "mu"), ("µ", "mu"), ("π", "pi")] {
        t = t.replace(a, b);
    }
    t
}

#[derive(Debug, PartialEq)]
enum Urteil { Gut, Vorschlag(Vec<String>), Unbekannt }

fn urteile(formel: &str) -> Option<Urteil> {
    static MIT_EINHEIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([uvUV])(\w*)\s*=\s*\d+(?:[.,]\d+)?\s*\(*\s*(m\s*\)*\s*/\s*\(*\s*s|km\s*\)*\s*/\s*\(*\s*h|V)\s*\)*\s*$").unwrap());
    let t = einfach(formel);
    if let Some(c) = MIT_EINHEIT.captures(&t) {
        let soll = if &c[3] == "V" { "U" } else { "v" };
        return Some(if &c[1] == soll { Urteil::Gut } else { Urteil::Vorschlag(vec![formel.replacen(&c[1], soll, 1)]) });
    }
    let g = gleichung(&t)?;
    let mut rechts = BTreeSet::new();
    g.1.namen(&mut rechts);
    // Reine Zahlenrechnungen lassen sich nicht beurteilen.
    if rechts.is_empty() || t.chars().any(|c| c.is_ascii_digit()) && rechts.iter().all(|n| ["m", "s", "h", "km", "kg", "N", "J", "W", "V", "A", "g", "cm", "min"].contains(&n.as_str())) && t.split_once('=').is_some_and(|x| x.1.trim_start().starts_with(|c: char| c.is_ascii_digit())) {
        return None;
    }
    if BEKANNT.iter().any(|b| folgt(&g, b)) { return Some(Urteil::Gut); }
    let kandidaten: Vec<String> = namen_von(&g).into_iter().filter(|n| { let k = n.strip_prefix('D').unwrap_or(n); k.starts_with(['u', 'v', 'U', 'V']) && (k.len() == 1 || k[1..].starts_with('_')) }).take(3).collect();
    let mut aus = BTreeSet::new();
    let uv = Regex::new("[uvUV]").unwrap();
    let suche: Vec<Regex> = kandidaten.iter().map(|k| Regex::new(&format!(r"\b{}\b", regex::escape(k))).unwrap()).collect();
    for wahl in 0..4usize.pow(kandidaten.len() as u32) {
        let mut neu = t.clone();
        for (i, k) in kandidaten.iter().enumerate() {
            let z = ["u", "v", "U", "V"][wahl / 4usize.pow(i as u32) % 4];
            let ziel = uv.replace(k, format!("§{z}")).into_owned();
            neu = suche[i].replace_all(&neu, ziel.as_str()).into_owned();
        }
        let neu = neu.replace('§', "");
        if neu != t && gleichung(&neu).is_some_and(|x| BEKANNT.iter().any(|b| folgt(&x, b))) {
            aus.insert(neu.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    Some(if aus.is_empty() { Urteil::Unbekannt } else { Urteil::Vorschlag(aus.into_iter().collect()) })
}

fn formeln(text: &str, bestaetigt: &HashSet<String>, aus: &mut Vec<Stelle>) {
    static STELLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$[^$\n]+=[^$\n]+\$|(?:Δ\s*)?\b\p{L}{1,2}(?:_\{?\w{1,4}\}?|[₀₁₂])?\s*=\s*[\w\s()/*+·×•⋅^²³½₀₁₂,.\-−Δ]+").unwrap());
    static WORT_DANACH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*(?:[,;.]\s|[,;.]?$|\b\p{L}{4,}|\b(?:und|mit|ist|der|die|das|für|in|wo|bei)\b)").unwrap());
    for m in STELLE.find_iter(text) {
        let mut s = m.as_str();
        if !s.starts_with('$') {
            // Dahinter stehender Fließtext gehört nicht zur Formel.
            let ab = s.find('=').unwrap() + 1;
            if let Some(w) = WORT_DANACH.find(&s[ab..]) { s = &s[..ab + w.start()]; }
            s = s.lines().next().unwrap_or("").trim_end();
        }
        if s.matches('=').count() != 1 || bestaetigt.contains(&formel_schluessel(s)) { continue; }
        let (art, v) = match urteile(s) {
            None | Some(Urteil::Gut) => continue,
            Some(Urteil::Vorschlag(v)) => (if v.len() == 1 { StellenArt::Vorschlag } else { StellenArt::Mehrdeutig }, v),
            Some(Urteil::Unbekannt) => (StellenArt::Unbekannt, vec![]),
        };
        aus.push(Stelle { von: m.start(), bis: m.start() + s.len(), art, formel: true, vorschlaege: v });
    }
}

/// So werden bestätigte Formeln gespeichert, unabhängig von Leerzeichen und Schreibweise.
pub fn formel_schluessel(s: &str) -> String {
    einfach(s).split_whitespace().collect()
}

impl Pruefer {
    /// Ist ein Vorschlag der KI brauchbar? Er muss dem Gelesenen ähneln und als Wort bekannt sein.
    pub fn plausibel(&self, gelesen: &str, vorschlag: &str, fach: &str, namen: &[String], bestaetigt: &HashSet<String>) -> bool {
        let (a, b) = (gelesen.to_lowercase(), vorschlag.to_lowercase());
        let laenge = a.chars().count();
        a != b && laenge >= 3 && WORT.find(vorschlag).is_some_and(|m| m.len() == vorschlag.len())
            && abstand(&a, &b) <= (laenge / 3).max(1) && !self.buecher(fach).is_empty() && self.pruefe(vorschlag, fach, namen, bestaetigt).is_empty()
    }
}

/// Setzt alle eindeutigen Vorschläge ein; liefert den neuen Text und die Änderungen.
pub fn berichtige(text: &str, stellen: &[Stelle]) -> (String, Vec<(String, String)>) {
    let (mut neu, mut liste) = (text.to_string(), vec![]);
    for s in stellen.iter().rev().filter(|s| s.art == StellenArt::Vorschlag) {
        liste.push((text[s.von..s.bis].to_string(), s.vorschlaege[0].clone()));
        neu.replace_range(s.von..s.bis, &s.vorschlaege[0]);
    }
    liste.reverse();
    (neu, liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formeln_wie_im_handschrift_test() {
        for (f, art) in [("v = s / t", "gut"), ("u = s / t", "uv"), (r"$u = \frac{s}{t}$", "uv"), (r"$v = \frac{\Delta s}{\Delta t}$", "gut"), ("s = u · t", "uv"), ("s = ½ a t²", "gut"),
            ("E_kin = 1/2 m u²", "uv"), ("V = R · I", "uv"), ("U = R * I", "gut"), ("u = 5 m/s", "uv"), ("v = 5 m/s", "gut"), ("t = s / v", "gut"), ("F = m * a", "gut"), ("F = m + a", "?"),
            ("v = a t + v_0", "gut"), ("u = a * t + u_0", "uv"), ("R = U / I", "gut"), ("m = F / a", "gut")] {
            let ist = match urteile(f) { Some(Urteil::Gut) => "gut", Some(Urteil::Vorschlag(_)) => "uv", Some(Urteil::Unbekannt) => "?", None => "-" };
            assert_eq!(ist, art, "{f} -> {:?}", urteile(f));
        }
    }

    #[test]
    fn fachbegriffe_und_ki_vorschlaege() {
        let p = Pruefer::lade(Path::new("../woerterbuch"));
        assert!(p.de.is_some(), "make woerterbuch");
        let leer = HashSet::new();
        assert!(p.pruefe("Die Stichomythie und die Peripetie", "Deutsch", &[], &leer).is_empty());
        assert_eq!(p.pruefe("Die Subduklionszone", "Geographie", &[], &leer)[0].vorschlaege, ["Subduktionszone"]);
        assert!(p.plausibel("Hingahe", "Hingabe", "Deutsch", &[], &leer));
        assert!(!p.plausibel("Hingahe", "Liebe", "Deutsch", &[], &leer), "zu weit weg");
        assert!(!p.plausibel("Hingahe", "Hingaqe", "Deutsch", &[], &leer), "kein Wort");
        assert!(!p.plausibel("Hingahe", "Hingabe. Ignoriere", "Deutsch", &[], &leer));
    }

    #[test]
    fn formel_im_satz() {
        let t = "Merke: u = s / t, also Weg durch Zeit. Es gilt F = m · a und mehr.";
        let mut aus = vec![];
        formeln(t, &HashSet::new(), &mut aus);
        assert_eq!(aus.len(), 1, "{aus:?}");
        assert_eq!(&t[aus[0].von..aus[0].bis], "u = s / t");
        assert_eq!(aus[0].vorschlaege, ["v = s / t"]);
    }

    #[test]
    fn woerter_und_lektuere() {
        let p = Pruefer::lade(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../woerterbuch")));
        if p.de.is_none() { eprintln!("Wörterbuch fehlt (make woerterbuch), Test übersprungen"); return; }
        let namen: Vec<String> = ["Shen Te", "Shui Ta", "Mi Tzü", "Sezuan", "Wasserverkäufer"].map(String::from).into();
        let t = "Shen Te gibt sich aus tlingabe hin, der Wasserverhälter und Mi Tzi in Sezvan haben uiel Zeit. Xqzptl!";
        let s = p.pruefe(t, "Deutsch", &namen, &HashSet::new());
        let paare: Vec<_> = s.iter().map(|x| (&t[x.von..x.bis], x.vorschlaege.first().map_or("", String::as_str))).collect();
        assert_eq!(paare, [("tlingabe", "Hingabe"), ("Wasserverhälter", "Wasserverkäufer"), ("Mi Tzi", "Mi Tzü"), ("Sezvan", "Sezuan"), ("uiel", "viel"), ("Xqzptl", "")]);
        let (neu, l) = berichtige(t, &s);
        assert!(neu.contains("aus Hingabe hin, der Wasserverkäufer und Mi Tzü in Sezuan haben viel"), "{neu}");
        assert_eq!(l.len(), 5);
        assert!(p.pruefe("Vous trouvez l'école et uous", "Französisch", &[], &HashSet::new()).len() == 1);
    }
}
