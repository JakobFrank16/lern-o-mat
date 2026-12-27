//! „Das Wichtigste“ im Aufbau eines handgeschriebenen Lernzettels: Abschnitte mit Textmarker, kurze Stichpunkte, Formeln in Rot, „Merke“ und „Achtung“.
//!
//! Gespeichert ist es zeilenweise, damit der Admin es als einfachen Text bearbeiten kann:
//! `# Überschrift`, `Stichwort: Aussage`, `- Unterpunkt`, `**wichtig**`, `Formel: v = s / t`, `Merke: …`, `Achtung: …`, `| Zelle | Zelle |` (erste Zeile ist der Kopf).
//! Zeilen ohne solche Zeichen, also alle älteren Lernzettel, bleiben eine schlichte Liste.
use crate::{grafik::maskiere, zettel::stichwort};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art { Titel, Punkt, Unterpunkt, Formel, Merke, Achtung, Tabelle }

const FORMELN: [&str; 6] = ["formel", "formeln", "formelzeichen", "einheit", "einheiten", "umrechnung"];

/// Art einer Zeile und ihr Text ohne das Zeichen davor.
pub fn art(zeile: &str) -> (Art, &str) {
    let z = zeile.trim();
    if z.starts_with('#') { return (Art::Titel, z.trim_start_matches('#').trim()); }
    if z.starts_with('|') { return (Art::Tabelle, z); }
    let unter = ["- ", "– ", "• ", "* "].iter().find_map(|x| z.strip_prefix(x)).map(str::trim);
    let t = unter.unwrap_or(z);
    if let Some(r) = t.strip_prefix('!') { return (Art::Achtung, r.trim()); }
    if let (Some(w), r) = stichwort(t) {
        let w = w.trim_matches('*').to_lowercase();
        let r = r.trim_start_matches("** ");
        if FORMELN.contains(&w.as_str()) { return (Art::Formel, t); }
        if matches!(w.as_str(), "merke" | "merksatz") { return (Art::Merke, r); }
        if w == "achtung" { return (Art::Achtung, r); }
        if matches!(w.as_str(), "ausnahme" | "ausnahmen") { return (Art::Achtung, t); }
    }
    (if unter.is_some() { Art::Unterpunkt } else { Art::Punkt }, t)
}

/// Zellen einer Tabellenzeile. None bei der Trennzeile `|---|---|`.
fn zellen(z: &str) -> Option<Vec<String>> {
    let z = z.trim();
    let z = z.strip_prefix('|').unwrap_or(z);
    let l: Vec<String> = z.strip_suffix('|').unwrap_or(z).split('|').map(|c| c.trim().to_string()).collect();
    (!l.iter().all(|c| !c.is_empty() && c.chars().all(|x| matches!(x, '-' | ':')))).then_some(l)
}

/// Ohne Zeichen, zum Vorlegen an die KI und zum Suchen.
pub fn klartext(zeilen: &[String]) -> Vec<String> {
    zeilen.iter().filter_map(|z| {
        let (a, t) = art(z);
        let t = t.replace("**", "");
        Some(match a { Art::Titel => format!("{t}:"), Art::Merke => format!("Merke: {t}"), Art::Achtung => format!("Achtung: {t}"), Art::Tabelle => zellen(&t)?.into_iter().filter(|c| !c.is_empty()).collect::<Vec<_>>().join(" | "), _ => t })
    }).collect()
}

/// Was sich einzeln prüfen lässt: Nummer der Zeile und Aussage. Überschriften und Tabellenköpfe sagen allein nichts aus.
pub fn aussagen(zeilen: &[String]) -> Vec<(usize, String)> {
    let mut kopf: Option<Vec<String>> = None;
    zeilen.iter().enumerate().filter_map(|(n, z)| {
        let (a, t) = art(z);
        if a != Art::Tabelle { kopf = None; return (a != Art::Titel).then(|| (n, t.replace("**", ""))); }
        let c = zellen(t)?;
        let Some(k) = &kopf else { kopf = Some(c); return None };
        let vorn = c.first().cloned().unwrap_or_default();
        Some((n, c.iter().enumerate().skip(1).map(|(i, x)| format!("{}, {vorn}: {x}", k.get(i).map_or("", String::as_str))).collect::<Vec<_>>().join("; ")))
    }).collect()
}

/// Nur das, was am letzten Abend zählt: Formeln, Merksätze und Warnungen, und wo die fehlen, der erste Punkt jedes Abschnitts. Die Reihenfolge bleibt.
pub fn kurz(zeilen: &[String], hoechstens: usize) -> Vec<String> {
    let arten: Vec<Art> = zeilen.iter().map(|z| art(z).0).collect();
    let mut da: Vec<bool> = arten.iter().map(|a| matches!(a, Art::Formel | Art::Merke | Art::Achtung)).collect();
    let zahl = |da: &[bool]| da.iter().filter(|d| **d).count();
    // Reihum: erst der erste Punkt jedes Abschnitts, dann der zweite.
    for n in 0..3 {
        let (mut punkte, mut fertig) = (0, vec![]);
        for (i, a) in arten.iter().enumerate() { match a { Art::Titel => punkte = 0, Art::Punkt => { if punkte == n { fertig.push(i); } punkte += 1; } _ => {} } }
        for i in fertig { if zahl(&da) < hoechstens.min(6) { da[i] = true; } }
    }
    zeilen.iter().zip(da).filter(|x| x.1).map(|x| x.0.clone()).take(hoechstens).collect()
}

/// Streicht Zeilen samt dem, was ohne sie in der Luft hinge: Unterpunkte, leere Abschnitte, Tabellen ohne Inhalt.
pub fn ohne(zeilen: &[String], weg: &std::collections::HashSet<usize>) -> Vec<String> {
    let arten: Vec<Art> = zeilen.iter().map(|z| art(z).0).collect();
    let mut da: Vec<bool> = (0..zeilen.len()).map(|n| !weg.contains(&n) && (arten[n] != Art::Tabelle || zellen(&zeilen[n]).is_some())).collect();
    for n in 0..zeilen.len() { if arten[n] == Art::Unterpunkt && !elter_da(&arten, &da, n) { da[n] = false; } }
    for n in 0..zeilen.len() {
        let kopf = arten[n] == Art::Tabelle && (n == 0 || arten[n - 1] != Art::Tabelle);
        if kopf && !(n + 1..zeilen.len()).take_while(|i| arten[*i] == Art::Tabelle).any(|i| da[i]) { da[n] = false; }
    }
    for n in 0..zeilen.len() { if arten[n] == Art::Titel && !(n + 1..zeilen.len()).take_while(|i| arten[*i] != Art::Titel).any(|i| da[i]) { da[n] = false; } }
    zeilen.iter().zip(da).filter(|(_, d)| *d).map(|(z, _)| z.clone()).collect()
}

/// Folgt der Unterpunkt, vielleicht nach weiteren, auf eine Formel?
fn nach_formel(zeilen: &[String], n: usize) -> bool { zeilen[..n].iter().rev().map(|z| art(z).0).find(|a| *a != Art::Unterpunkt) == Some(Art::Formel) }

fn elter_da(arten: &[Art], da: &[bool], n: usize) -> bool { (0..n).rev().find(|i| arten[*i] != Art::Unterpunkt).is_none_or(|i| da[i]) }

/// Hat der Text eigene Überschriften? Dann braucht er darüber keine mehr.
pub fn gegliedert(zeilen: &[String]) -> bool { zeilen.iter().any(|z| art(z).0 == Art::Titel) }

/// Farbe des Textmarkers je Fach, als Klasse im Stylesheet.
pub fn farbe(fach: &str) -> &'static str {
    match fach {
        "Physik" | "NwT" => "fach-tuerkis",
        "Geschichte" | "Latein" => "fach-orange",
        "Französisch" | "Religion" | "Ethik" => "fach-violett",
        "Biologie" | "Geographie" | "Sport" => "fach-gruen",
        "Deutsch" | "Spanisch" | "Kunst" => "fach-gelb",
        "Englisch" | "Gemeinschaftskunde" | "Musik" => "fach-rosa",
        _ => "fach-blau",
    }
}

// ── Anzeige ───────────────────────────────────────────────────────────────

/// Fett zwischen Sternchen. Fehlt das schließende Paar, bleibt alles normal.
fn fett(s: &str) -> String {
    let teile: Vec<&str> = s.split("**").collect();
    if teile.len().is_multiple_of(2) { return hoch(&s.replace("**", "")); }
    teile.iter().enumerate().map(|(i, t)| if i % 2 == 1 { format!("<strong>{}</strong>", hoch(t)) } else { hoch(t) }).collect()
}

/// Das Stichwort vorn immer fett, auch wenn die Sternchen dafür fehlen.
fn punkt(s: &str) -> String { match stichwort(s) { (Some(w), t) => format!("<strong>{}:</strong> {}", maskiere(&w.replace("**", "")), fett(t.strip_prefix("** ").unwrap_or(t))), _ => fett(s) } }

fn trennt(c: char) -> bool { c.is_whitespace() || "·*×+−-=~≈<>≤≥;:()[]→⇒".contains(c) }

/// Eine Seite des Bruchstrichs: ein Ausdruck ohne Rechenzeichen oder eine ganze Klammer. Liefert, wie weit sie reicht.
fn seite(z: &[char], vor: bool) -> usize {
    let n = z.len();
    let hol = |i: usize| if vor { z[i] } else { z[n - 1 - i] };
    let mut i = 0;
    while i < n && hol(i) == ' ' { i += 1; }
    let start = i;
    let (auf, zu) = if vor { ("([", ")]") } else { (")]", "([") };
    let mut tiefe = 0;
    while i < n {
        let c = hol(i);
        if auf.contains(c) { if vor && tiefe == 0 && i > start && !z[start..i].iter().all(|c| c.is_alphabetic()) { break; } tiefe += 1; }
        else if zu.contains(c) { if tiefe == 0 { break; } tiefe -= 1; if tiefe == 0 && vor { i += 1; break; } }
        else if tiefe == 0 && (trennt(c) || c == '/') { break; }
        i += 1;
    }
    if tiefe > 0 || i == start { 0 } else { i }
}

/// Im Fließtext nur Hochzahlen: Ein Unterstrich kann dort alles Mögliche sein.
fn hoch(s: &str) -> String { if s.contains('^') { gestellt_mit(&s.chars().collect::<Vec<_>>(), false) } else { maskiere(s) } }

/// Hoch- und Tiefstellen: `t^2`, `v_0`, `x^{10}`.
fn gestellt(z: &[char]) -> String { gestellt_mit(z, true) }

fn gestellt_mit(z: &[char], tief: bool) -> String {
    let (mut aus, mut i) = (String::new(), 0);
    while i < z.len() {
        let marke = match z[i] { '^' => "sup", '_' if tief => "sub", c => { aus += &maskiere(&c.to_string()); i += 1; continue } };
        let rest = &z[i + 1..];
        let (von, laenge, weiter) = match rest.first() {
            Some('{' | '(') => match rest.iter().position(|c| matches!(c, '}' | ')')) { Some(e) => (1, e - 1, e + 1), None => (0, 0, 0) },
            _ => { let n = rest.iter().enumerate().take_while(|(n, c)| c.is_alphanumeric() || *n == 0 && matches!(c, '-' | '−')).count(); (0, n, n) }
        };
        if laenge == 0 { aus += &maskiere(&z[i].to_string()); i += 1; continue; }
        aus += &format!("<{marke}>{}</{marke}>", maskiere(&rest[von..von + laenge].iter().collect::<String>()));
        i += 1 + weiter;
    }
    aus
}

/// Formel mit echten Bruchstrichen. Wörter wie „und/oder“ bleiben, wie sie sind.
fn formel(s: &str) -> String {
    let z: Vec<char> = s.replace("**", "").chars().collect();
    let wort = |t: &[char]| { let mut n = 0; t.iter().any(|c| { n = if c.is_lowercase() { n + 1 } else { 0 }; n > 4 }) };
    let klammer_weg = |t: &[char]| -> Vec<char> { let t: Vec<char> = t.iter().collect::<String>().trim().chars().collect(); if t.len() > 2 && t[0] == '(' && t[t.len() - 1] == ')' { t[1..t.len() - 1].to_vec() } else { t } };
    let (mut aus, mut ab, mut i) = (String::new(), 0, 0);
    while i < z.len() {
        if z[i] == '/' {
            let (mut l, mut r) = (seite(&z[ab..i], false), seite(&z[i + 1..], true));
            // „0,8 m / 2 s“: Mit Leerzeichen um den Strich gehört die Zahl zur Einheit, bei „3 m/s“ nicht.
            if l > 0 && r > 0 && z[i - 1] == ' ' && z.get(i + 1) == Some(&' ') {
                let zahl = |t: &[char]| t.iter().any(char::is_ascii_digit) && t.iter().all(|c| c.is_ascii_digit() || matches!(c, ' ' | ','));
                let davor = &z[ab..i - l];
                if davor.last() == Some(&' ') && z[i - l].is_alphabetic() { let n = davor.iter().rev().skip(1).take_while(|c| c.is_ascii_digit() || **c == ',').count(); if n > 0 { l += n + 1; } }
                let danach = &z[i + 1 + r..];
                if zahl(&z[i + 1..i + 1 + r]) && danach.first() == Some(&' ') { let n = danach[1..].iter().take_while(|c| c.is_alphabetic()).count(); if (1..4).contains(&n) { r += n + 1; } }
            }
            if l > 0 && r > 0 && !wort(&z[i - l..i]) && !wort(&z[i + 1..i + 1 + r]) {
                aus += &gestellt(&z[ab..i - l]);
                aus += &format!("<span class=\"bruch\"><span>{}</span><i>/</i><span>{}</span></span>", gestellt(&klammer_weg(&z[i - l..i])), gestellt(&klammer_weg(&z[i + 1..i + 1 + r])));
                ab = i + 1 + r;
                i = ab;
                continue;
            }
        }
        i += 1;
    }
    aus + &gestellt(&z[ab..])
}

/// Fertiges HTML für die App und die HTML-Datei. Aller Text darin ist maskiert.
pub fn html(zeilen: &[String]) -> String {
    let (mut aus, mut liste, mut unter, mut nr) = (String::new(), false, false, 0);
    let mut i = 0;
    while i < zeilen.len() {
        let (a, t) = art(&zeilen[i]);
        let als_unterpunkt = a == Art::Unterpunkt && liste;
        // Unter einer Formel stehen Umrechnungen und eingesetzte Werte.
        if a == Art::Unterpunkt && !liste && i > 0 && nach_formel(zeilen, i) { aus += &format!("<p class=\"formel\">{}</p>", formel(t)); i += 1; continue; }
        if unter && !als_unterpunkt { aus += "</ul>"; unter = false; }
        if liste && !als_unterpunkt { aus += "</li>"; if !matches!(a, Art::Punkt | Art::Unterpunkt) { aus += "</ul>"; liste = false; } }
        match a {
            Art::Titel => { nr += 1; aus += &format!("<h3 class=\"marker\"><span>{nr}. {}</span></h3>", fett(t.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')' | ' ')))); }
            Art::Punkt | Art::Unterpunkt => {
                if als_unterpunkt { if !unter { aus += "<ul>"; unter = true; } aus += &format!("<li>{}</li>", punkt(t)); }
                else { if !liste { aus += "<ul class=\"punkte\">"; liste = true; } 
                    // Ohne Stichwort, aber mit Unterpunkten: Dann ist der kurze Punkt selbst das Stichwort.
                    let kopf = stichwort(t).0.is_none() && t.chars().count() <= 50 && zeilen.get(i + 1).is_some_and(|n| art(n).0 == Art::Unterpunkt);
                    aus += &if kopf { format!("<li><strong>{}</strong>", hoch(&t.replace("**", ""))) } else { format!("<li>{}", punkt(t)) }; }
            }
            Art::Formel => { let (w, f) = stichwort(t); aus += &format!("<p class=\"formel\"><strong>{}:</strong> {}</p>", maskiere(&w.unwrap_or("Formel").replace("**", "")), formel(f.trim_start_matches("** "))); }
            Art::Merke => aus += &format!("<p class=\"merke\"><strong>Merke:</strong> {}</p>", fett(t)),
            Art::Achtung => aus += &format!("<p class=\"achtung\"><strong role=\"img\" aria-label=\"Achtung\">!</strong><span>{}</span></p>", fett(t)),
            Art::Tabelle => {
                let bis = (i..zeilen.len()).take_while(|n| art(&zeilen[*n]).0 == Art::Tabelle).last().unwrap_or(i);
                let mut r = zeilen[i..=bis].iter().filter_map(|z| zellen(z));
                if let Some(k) = r.next() {
                    let spalten = k.len();
                    aus += &format!("<div class=\"scroll\"><table class=\"formen\"><thead><tr>{}</tr></thead><tbody>", k.iter().map(|c| format!("<th>{}</th>", if c.is_empty() { String::new() } else { format!("<span>{}</span>", fett(c)) })).collect::<String>());
                    for mut z in r { z.resize(spalten, String::new()); aus += &format!("<tr>{}</tr>", z.iter().enumerate().map(|(n, c)| if n == 0 { format!("<th scope=\"row\">{}</th>", fett(c)) } else { format!("<td>{}</td>", fett(c)) }).collect::<String>()); }
                    aus += "</tbody></table></div>";
                }
                i = bis;
            }
        }
        i += 1;
    }
    if unter { aus += "</ul>"; }
    if liste { aus += "</li></ul>"; }
    aus
}

// ── Von der KI ────────────────────────────────────────────────────────────

/// Macht aus den Abschnitten der KI die gespeicherten Zeilen. Verzeiht fehlende Felder und Texte statt Listen.
pub fn aus_abschnitten(v: &serde_json::Value) -> Vec<String> {
    use serde_json::Value;
    let eine = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let blank = |s: &str| eine(s).trim_start_matches(['-', '–', '•', '#', '|']).trim().to_string();
    let texte = |v: &Value| -> Vec<Value> { match v { Value::Array(a) => a.clone(), Value::Null => vec![], x => vec![x.clone()] } };
    let feld = |o: &serde_json::Map<String, Value>, namen: &[&str]| namen.iter().find_map(|n| o.get(*n).cloned());
    let mut aus = vec![];
    for a in texte(v) {
        let Value::Object(o) = &a else { continue };
        let ab = aus.len();
        for p in feld(o, &["punkte", "stichpunkte"]).map(|p| texte(&p)).unwrap_or_default() {
            let (text, unter) = match &p {
                Value::String(s) => (s.clone(), vec![]),
                Value::Object(p) => (feld(p, &["punkt", "text"]).and_then(|t| t.as_str().map(String::from)).unwrap_or_default(), feld(p, &["unter", "unterpunkte"]).map(|u| texte(&u)).unwrap_or_default()),
                _ => continue,
            };
            // Eine Liste mit Zeilenumbrüchen statt Unterpunkten.
            let mut zeilen = text.lines().map(blank).filter(|z| !z.is_empty());
            let Some(erste) = zeilen.next() else { continue };
            let mut weitere: Vec<String> = zeilen.chain(unter.iter().filter_map(|u| u.as_str().or_else(|| u.get("punkt").or_else(|| u.get("text"))?.as_str())).map(blank)).filter(|z| !z.is_empty()).collect();
            // „Formel“ allein, darunter die Formel: gehört in eine Zeile.
            let wort = erste.trim_end_matches(':').to_lowercase();
            let erste = if !weitere.is_empty() && (FORMELN.contains(&wort.as_str()) || matches!(wort.as_str(), "merke" | "achtung")) { format!("{}: {}", erste.trim_end_matches(':'), weitere.remove(0)) } else { erste };
            // Merksätze stehen in einem Stück.
            if matches!(art(&erste).0, Art::Merke | Art::Achtung) && !weitere.is_empty() { aus.push(format!("{}. {}", erste.trim_end_matches(['.', ':']), weitere.join(". "))); continue; }
            aus.push(erste);
            aus.extend(weitere.into_iter().map(|z| if matches!(art(&z).0, Art::Punkt) { format!("- {z}") } else { z }));
        }
        let tabelle: Vec<Vec<String>> = feld(o, &["tabelle"]).map(|t| texte(&t)).unwrap_or_default().iter().filter_map(|z| z.as_array()).map(|z| z.iter().map(|c| eine(&c.as_str().map_or_else(|| if c.is_null() { String::new() } else { c.to_string() }, String::from)).replace('|', "/")).collect()).collect();
        if tabelle.len() > 1 && tabelle[0].len() > 1 { aus.extend(tabelle.into_iter().filter(|z| z.iter().any(|c| !c.is_empty())).map(|z| format!("| {} |", z.join(" | ")))); }
        if aus.len() > ab && let Some(t) = feld(o, &["titel", "überschrift", "ueberschrift"]).and_then(|t| t.as_str().map(blank)).filter(|t| !t.is_empty()) { aus.insert(ab, format!("# {}", t.replace("**", ""))); }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    fn z(l: &[&str]) -> Vec<String> { l.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn letzter_abend_zeigt_das_wichtigste() {
        let z: Vec<String> = ["# Herz", "Vorhof: nimmt Blut auf", "- mit Klappe", "Kammer: pumpt", "Merke: links ist links", "# Takt", "Puls: 70 Schläge", "Formel: v = s / t", "| a | b |", "Ton: laut", "Druck: hoch"].map(String::from).to_vec();
        assert_eq!(kurz(&z, 10), ["Vorhof: nimmt Blut auf", "Kammer: pumpt", "Merke: links ist links", "Puls: 70 Schläge", "Formel: v = s / t", "Ton: laut"]);
        assert_eq!(kurz(&z, 2).len(), 2);
        assert!(kurz(&[], 5).is_empty());
    }

    #[test]
    fn aeltere_zettel_bleiben_eine_liste() {
        assert_eq!(html(&z(&["Tempo: Weg je Zeit", "Nur ein Satz"])), "<ul class=\"punkte\"><li><strong>Tempo:</strong> Weg je Zeit</li><li>Nur ein Satz</li></ul>");
        assert!(!gegliedert(&z(&["Tempo: Weg je Zeit"])) && html(&[]).is_empty());
    }

    #[test]
    fn aufbau_wie_von_hand() {
        let h = html(&z(&["# 3. Trägheit", "Definition: Ohne **Kraft** bleibt alles gleich", "- Ruhe bleibt Ruhe", "- Beispiel: Kugel", "Folge: x", "Formel: v = Δs / Δt", "Merke: Kraft ändert", "Achtung: v < 0", "# Zwei", "Punkt"]));
        assert_eq!(h, "<h3 class=\"marker\"><span>1. Trägheit</span></h3><ul class=\"punkte\"><li><strong>Definition:</strong> Ohne <strong>Kraft</strong> bleibt alles gleich<ul><li>Ruhe bleibt Ruhe</li><li><strong>Beispiel:</strong> Kugel</li></ul></li><li><strong>Folge:</strong> x</li></ul>\
            <p class=\"formel\"><strong>Formel:</strong> v = <span class=\"bruch\"><span>Δs</span><i>/</i><span>Δt</span></span></p><p class=\"merke\"><strong>Merke:</strong> Kraft ändert</p><p class=\"achtung\"><strong role=\"img\" aria-label=\"Achtung\">!</strong><span>v &lt; 0</span></p>\
            <h3 class=\"marker\"><span>2. Zwei</span></h3><ul class=\"punkte\"><li>Punkt</li></ul>");
    }

    #[test]
    fn unter_einer_formel_geht_es_rot_weiter() {
        assert_eq!(html(&z(&["Einheit: m", "- 1 m = 100 cm", "Punkt", "- a"])), "<p class=\"formel\"><strong>Einheit:</strong> m</p><p class=\"formel\">1 m = 100 cm</p><ul class=\"punkte\"><li><strong>Punkt</strong><ul><li>a</li></ul></li></ul>");
    }

    #[test]
    fn fremder_text_wird_nie_zu_html() {
        let h = html(&z(&["# <b>", "<i>: <u>", "- <s>", "Formel: <a> / <c>^<d>", "Merke: <e>", "! <f>", "| <g> | <h> |", "| <j> | <k> |", "**<m>**"]));
        for t in ["<b>", "<u>", "<s>", "<a>", "<c>", "<d>", "<e>", "<f>", "<g>", "<h>", "<j>", "<k>", "<m>"] { assert!(!h.contains(t), "{t} in {h}"); }
    }

    #[test]
    fn brueche_und_hochzahlen() {
        let b = |a: &str, c: &str| format!("<span class=\"bruch\"><span>{a}</span><i>/</i><span>{c}</span></span>");
        for (von, zu) in [
            ("F = m · Δv / Δt", format!("F = m · {}", b("Δv", "Δt"))),
            ("s = 1/2·a·t^2", format!("s = {}·a·t<sup>2</sup>", b("1", "2"))),
            ("a = (v_2 - v_1) / (t_2 - t_1)", format!("a = {}", b("v<sub>2</sub> - v<sub>1</sub>", "t<sub>2</sub> - t<sub>1</sub>"))),
            ("[v] = 1 m/s = 3,6 km/h", format!("[v] = 1 {} = 3,6 {}", b("m", "s"), b("km", "h"))),
            ("v = 0,8 m / 2 s = 0,4 m/s", format!("v = {} = 0,4 {}", b("0,8 m", "2 s"), b("m", "s"))), ("a = Δv / 5 s", format!("a = {}", b("Δv", "5 s"))),
            ("v in Meter/Sekunde", "v in Meter/Sekunde".into()),
            ("x / ", "x / ".into()), ("/", "/".into()), ("10^{-3}", "10<sup>-3</sup>".into()), ("a^", "a^".into()), ("((a / b", format!("(({}", b("a", "b"))),
        ] { assert_eq!(formel(von), zu, "{von}"); }
        assert_eq!(fett("**g** = 9,81 m/s^2, a_b < c"), "<strong>g</strong> = 9,81 m/s<sup>2</sup>, a_b &lt; c");
    }

    #[test]
    fn tabellen_und_aussagen() {
        let t = z(&["# Verben", "| | partir (weggehen) | servir |", "|---|---|---|", "| je | pars | sers |", "| tu | pars |"]);
        let h = html(&t);
        assert!(h.contains("<th></th><th><span>partir (weggehen)</span></th>") && h.contains("<th scope=\"row\">je</th><td>pars</td><td>sers</td>") && h.contains("<td>pars</td><td></td>") && !h.contains("---"), "{h}");
        assert_eq!(aussagen(&t), [(3, "partir (weggehen), je: pars; servir, je: sers".into()), (4, "partir (weggehen), tu: pars".into())]);
        assert_eq!(klartext(&t), ["Verben:", "partir (weggehen) | servir", "je | pars | sers", "tu | pars"]);
        assert!(ohne(&t, &[3, 4].into()).is_empty());
        assert_eq!(ohne(&t, &[3].into()).len(), 3);
    }

    #[test]
    fn gestrichenes_laesst_nichts_haengen() {
        let l = z(&["# A", "Eins: x", "- a", "- b", "# B", "Zwei: y", "- c", "- d"]);
        assert_eq!(ohne(&l, &[1].into()), z(&["# B", "Zwei: y", "- c", "- d"]));
        assert_eq!(ohne(&l, &[6].into()), z(&["# A", "Eins: x", "- a", "- b", "# B", "Zwei: y", "- d"]));
        let l = z(&["Eins: x", "Formel: a", "- b", "Zwei"]);
        assert_eq!(ohne(&l, &[1].into()), z(&["Eins: x", "Zwei"]));
    }

    #[test]
    fn abschnitte_der_ki() {
        let v = serde_json::json!([{"titel": "1. Trägheit", "punkte": [{"punkt": "- Definition: x", "unter": ["- y", "Formel: a = b"]}, "Merke: z", {"punkt": "Merke: Tempo", "unter": ["a", {"punkt": "b", "unter": []}]}, {"text": "Zeile\n- eins", "unter": null}, 5]},
            {"titel": "Leer", "punkte": []}, {"titel": "Wort", "punkte": [{"punkt": "Formel", "unter": ["v = s / t", "v in m/s"]}, {"punkt": "Merke:", "unter": ["x", "y"]}]}, {"titel": "Verben", "punkte": "Nur Text", "tabelle": [["", "partir"], ["je", "pars"], [null, ""]]}, "kaputt"]);
        assert_eq!(aus_abschnitten(&v), ["# 1. Trägheit", "Definition: x", "- y", "Formel: a = b", "Merke: z", "Merke: Tempo. a. b", "Zeile", "- eins", "# Wort", "Formel: v = s / t", "- v in m/s", "Merke: x. y", "# Verben", "Nur Text", "|  | partir |", "| je | pars |"]);
        assert!(aus_abschnitten(&serde_json::json!(null)).is_empty());
    }
}
