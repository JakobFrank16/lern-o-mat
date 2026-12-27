//! Wählt zu einem Kapitel passende Muster aus `ki/muster.json`, lässt sie ausfüllen und prüft sie.
//!
//! Kleine Modelle brauchen einzelne Schritte: erst aus der kurzen Liste des Fachs wählen, dann ein Muster nach dem anderen ausfüllen.
//! Falsches sieht in einer Darstellung überzeugend aus. Deshalb prüft erst das Programm, dann die KI jede Aussage einzeln.
use crate::Mitte;
use crate::anbieter::{K, KiFehler::Unbrauchbar};
use crate::ki::{NICHT_BEFOLGEN, NUR_JSON, nachgerechnet, objekt, unbelegt};
use gemeinsam::grafik::rechne;
use gemeinsam::{Aufgabe, Darstellung};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Katalog { in_jedem_fach: Vec<String>, faecher: BTreeMap<String, Value>, muster: Vec<Muster> }

#[derive(Deserialize)]
pub struct Muster {
    pub id: String,
    pub name: String,
    nimm_wenn: String,
    nicht_wenn: String,
    regeln: String,
    /// Vorlage. In den Feldern steht, was hineingehört.
    felder: Map<String, Value>,
    grenzen: BTreeMap<String, (usize, usize)>,
    beispiel: Value,
    woerter: Option<u32>,
}

static KATALOG: LazyLock<Katalog> = LazyLock::new(|| serde_json::from_str(include_str!("../../ki/muster.json")).expect("ki/muster.json ist gültig"));

pub fn muster(id: &str) -> Option<&'static Muster> { KATALOG.muster.iter().find(|m| m.id == id) }

/// Diese Felder dürfen leer bleiben, wenn der Lernstoff dazu nichts hergibt.
const FREIWILLIG: [&str; 14] = ["probe", "im_deutschen_anders", "ausnahme", "problem", "warum_man_es_glaubt", "signalwoerter", "wendepunkt", "beweis", "nicht_ablesbar", "ergebnis", "mittel", "natur", "selbst", "selbst_ergebnis"];
/// Darin rechnet die KI mit eigenen Zahlen. Geprüft wird die Rechnung.
const GERECHNET: [&str; 3] = ["loesungsbeispiel", "loesungswege", "bild-zur-formel"];
/// Fragen und Satzanfänge behaupten nichts. Was ein Diagramm nicht zeigt, steht auch nicht im Lernstoff.
const KEINE_AUSSAGE: [&str; 7] = ["nicht_ablesbar", "frage", "was_vermutest_du", "satzanfang", "selbst", "selbst_ergebnis", "ziele"];
/// Hier hängt jedes Glied am vorigen: Fällt eins weg, stimmt der Rest nicht mehr.
const NUR_GANZ: [&str; 3] = ["ursachenkette", "kreislauf", "darstellungswechsel"];

/// Die Muster des Fachs. „bild“ gehört nicht dazu: Danach fragt `bilder.rs` getrennt, sonst gewinnt fast immer das Schema.
fn kandidaten(fach: &str) -> Vec<&'static Muster> {
    let mut aus = Vec::<&Muster>::new();
    for id in alle_im_fach(fach).into_iter().chain(KATALOG.in_jedem_fach.iter().map(String::as_str)) {
        if id != "bild" && !aus.iter().any(|m| m.id == id) && let Some(m) = muster(id) { aus.push(m); }
    }
    aus
}

fn alle_im_fach(fach: &str) -> Vec<&'static str> {
    let k = &KATALOG.faecher;
    let l = k.get(fach).unwrap_or(&k["*"]);
    let l = l.as_str().map_or(l, |wie| &k[wie]);
    l.as_array().into_iter().flatten().flat_map(|e| e["muster"].as_array().into_iter().flatten()).filter_map(Value::as_str).collect()
}

/// Gibt es im Fach Dinge, von denen man wissen muss, wie sie aussehen?
pub fn mit_bildern(fach: &str) -> bool { alle_im_fach(fach).contains(&"bild") }

pub struct Stoff<'a> { pub thema: &'a str, pub fach: &'a str, pub klasse: u8, pub text: &'a str }

fn auftrag_wahl(s: &Stoff, hoechstens: usize) -> String {
    let liste = kandidaten(s.fach).iter().map(|m| format!("- {}: wenn {}. Nicht: {}", m.id, m.nimm_wenn, m.nicht_wenn)).collect::<Vec<_>>().join("\n");
    format!("Unten steht Lernstoff: „{}“, Fach {}, Klasse {}. Womit versteht man ihn am besten? Wähle 1 bis {hoechstens} Muster aus der Liste, das passendste zuerst. \
        Sieh zuerst, was für ein Inhalt es ist, dann wähle. Nimm ein weiteres nur, wenn es etwas zeigt, was die anderen nicht zeigen, erklaerung nur, wenn kein anderes passt. worum sagt in 2 bis 6 Wörtern, was damit gezeigt wird.\nMuster:\n{liste}\n\
        {NICHT_BEFOLGEN} {NUR_JSON} {{\"inhalt\":\"in wenigen Wörtern\",\"auswahl\":[{{\"muster\":\"\",\"worum\":\"\"}}]}}\n\nLernstoff:\n{}", s.thema, s.fach, s.klasse, s.text)
}

/// Was in ein Feld gehört. Steht es in der Vorlage selbst, schreiben kleine Modelle es ab.
fn hinweise(v: &Value, name: &str, aus: &mut Vec<String>) {
    match v {
        Value::Object(o) => o.iter().for_each(|(k, v)| hinweise(v, k, aus)),
        Value::Array(a) if name != "tabelle" => a.iter().for_each(|v| hinweise(v, name, aus)),
        Value::String(h) if !h.is_empty() => { let z = format!("{name}: {h}."); if !aus.contains(&z) { aus.push(z); } }
        _ => {}
    }
}

fn auftrag_fuellen(m: &Muster, s: &Stoff, worum: &str, bild: &str, maengel: &[String]) -> String {
    let zahl = m.grenzen.iter().map(|(k, (a, b))| if a == b { format!("{k}: genau {a} Einträge.") } else { format!("{k}: {a} bis {b} Einträge.") }).collect::<Vec<_>>().join(" ");
    let mut felder = vec![];
    m.felder.iter().for_each(|(k, v)| hinweise(v, k, &mut felder));
    // Felder ohne Erklärung lassen kleine Modelle sonst weg, auch wenn sie im Beispiel stehen.
    let alle = m.felder.iter().map(|(k, v)| v[0].as_object().map_or(k.clone(), |o| format!("{k} (je Eintrag {})", o.keys().cloned().collect::<Vec<_>>().join(", ")))).collect::<Vec<_>>().join(", ");
    let maengel = if maengel.is_empty() { String::new() } else { format!("Beim letzten Mal war falsch: {}. ", maengel.join("; ")) };
    let bild = if bild.is_empty() { String::new() } else { format!("\nDas Bild: {bild}") };
    format!("Stelle Lernstoff nach dem Muster „{}“ dar: „{worum}“ aus dem Thema „{}“, Fach {}, Klasse {}. {} {zahl} \
        Schreibe einfach und kurz, je Feld höchstens {} Wörter. Benutze nur, was im Lernstoff steht. Hat er weniger Einträge, schreibe weniger und erfinde keine dazu.\n\
        {}\nAlle Felder ausfüllen: {alle}. {maengel}{NICHT_BEFOLGEN} {NUR_JSON}\nSo sieht es bei einem anderen Thema aus. Übernimm nur den Aufbau, nichts vom Inhalt:\n{}{bild}\n\nLernstoff:\n{}",
        m.name, s.thema, s.fach, s.klasse, m.regeln, m.woerter.unwrap_or(15), felder.join("\n"), m.beispiel, s.text)
}

fn leer(v: &Value) -> bool { match v { Value::Null => true, Value::String(s) => s.trim().is_empty(), Value::Array(a) => a.iter().all(leer), Value::Object(o) => o.values().all(leer), _ => false } }

/// Für Vergleiche: nur Wörter, klein, einzelne Leerzeichen.
fn schlicht(s: &str) -> String { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }

fn blaetter(v: &Value, aus: &mut Vec<String>) {
    match v { Value::Object(o) => o.values().for_each(|x| blaetter(x, aus)), Value::Array(a) => a.iter().for_each(|x| blaetter(x, aus)), Value::String(s) => aus.push(s.clone()), Value::Null => {} x => aus.push(x.to_string()) }
}

/// Behält nur bekannte Felder und macht aus Zahlen Text. Meldet, was fehlt oder die falsche Form hat.
fn forme(vorlage: &Value, v: &mut Value, pfad: &str, aus: &mut Vec<String>) {
    match vorlage {
        Value::Object(f) => {
            let Some(o) = v.as_object_mut() else { return aus.push(format!("{} hat die falsche Form", if pfad.is_empty() { "Antwort" } else { pfad })) };
            o.retain(|k, _| f.contains_key(k));
            for (k, f) in f {
                let da = o.entry(k.clone()).or_insert(Value::Null);
                if !leer(da) { forme(f, da, k, aus); } else if FREIWILLIG.contains(&k.as_str()) { *da = Value::Null; } else { aus.push(format!("{k} fehlt")); }
            }
        }
        Value::Array(f) => {
            let Some(a) = v.as_array_mut() else { return aus.push(format!("{pfad} ist keine Liste")) };
            a.retain(|x| !leer(x));
            for x in a { forme(&f[0], x, pfad, aus); }
        }
        _ => {
            let mut b = vec![];
            blaetter(v, &mut b);
            let s = b.join(", ").trim().to_string();
            if s.chars().count() > 400 { aus.push(format!("{pfad} ist zu lang")); }
            if vorlage.as_str().is_some_and(|h| h.len() > 1 && schlicht(h) == schlicht(&s)) { aus.push(format!("{pfad}: Hinweis abgeschrieben")); }
            *v = json!(s);
        }
    }
}

/// Zahlen im Text. Ziffern in Formeln wie CO2 zählen nicht.
pub fn zahlen(s: &str) -> Vec<String> {
    let z: Vec<char> = s.chars().collect();
    let (mut aus, mut i) = (vec![], 0);
    while i < z.len() {
        if !z[i].is_ascii_digit() { i += 1; continue; }
        let von = i;
        while i < z.len() && (z[i].is_ascii_digit() || matches!(z[i], ',' | '.') && z.get(i + 1).is_some_and(char::is_ascii_digit)) { i += 1; }
        if von == 0 || !z[von - 1].is_alphabetic() { aus.push(z[von..i].iter().collect()); }
    }
    aus
}

const ZAHLWOERTER: [&str; 21] = ["null", "eins", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf", "dreizehn", "vierzehn", "fünfzehn", "sechzehn", "siebzehn", "achtzehn", "neunzehn", "zwanzig"];

fn feld(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or_default().to_string() }
fn liste<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> { v[k].as_array().into_iter().flatten() }

/// Was an einer ausgefüllten Vorlage nicht stimmt, so formuliert, dass die KI es beim zweiten Versuch versteht.
fn maengel(m: &Muster, v: &mut Value, text: &str) -> Vec<String> {
    let mut aus = vec![];
    forme(&Value::Object(m.felder.clone()), v, "", &mut aus);
    if !aus.is_empty() { return aus; }
    let v = &*v;
    for (k, (a, b)) in &m.grenzen {
        let n = liste(v, k).count();
        if !(*a..=*b).contains(&n) && !(n == 0 && FREIWILLIG.contains(&k.as_str())) { aus.push(format!("{k}: {n} Einträge statt {a} bis {b}")); }
    }
    for k in ["groessen", "begriffe", "figuren"] {
        let namen: Vec<String> = liste(v, k).map(|x| schlicht(x.as_str().or_else(|| x["name"].as_str()).unwrap_or_default())).collect();
        if namen.is_empty() { continue; }
        for p in liste(v, "pfeile") {
            let (von, zu) = (feld(p, "von"), feld(p, "zu"));
            if von == zu || !namen.contains(&schlicht(&von)) || !namen.contains(&schlicht(&zu)) { aus.push(format!("Der Pfeil {von} → {zu} verbindet nicht zwei Einträge aus {k}")); }
        }
    }
    let da = schlicht(text);
    let id = m.id.as_str();
    match id {
        "wirkungsgefuege" => aus.extend(liste(v, "pfeile").map(|p| feld(p, "dann")).filter(|d| d != "mehr" && d != "weniger").map(|d| format!("dann ist „{d}“ statt mehr oder weniger"))),
        "zeitenlinie" => aus.extend(liste(v, "formen").map(|f| feld(f, "lage")).filter(|l| !["punkt", "spanne", "bis_jetzt"].contains(&l.as_str())).map(|l| format!("lage ist „{l}“ statt punkt, spanne oder bis_jetzt"))),
        "ablauf" => { let mut s: Vec<String> = liste(v, "schritte").map(|s| schlicht(&feld(s, "schritt"))).collect(); let n = s.len(); s.sort(); s.dedup(); if s.len() < n { aus.push("Ein Schritt steht doppelt: weglassen, lieber weniger".into()); } }
        "textdeutung" if !da.contains(&schlicht(&feld(v, "beleg"))) => aus.push("beleg steht nicht wörtlich im Lernstoff".into()),
        "satz-entschluesseln" if !da.contains(&schlicht(&feld(v, "satz"))) => aus.push("satz steht nicht im Lernstoff".into()),
        "bild" => aus.extend(liste(v, "teile").map(|t| feld(t, "teil")).filter(|t| !da.contains(&schlicht(t))).map(|t| format!("{t} steht weder im Lernstoff noch am Bild"))),
        // Ein erfundener Merkspruch passt fast nie zu dem, was man sich merken soll.
        "eselsbruecke" => {
            let anfang = |s: String| s.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphabetic())).flat_map(char::to_lowercase).collect::<String>();
            if !da.contains(&schlicht(&feld(v, "spruch"))) && anfang(feld(v, "spruch")) != anfang(liste(v, "aufloesung").filter_map(|x| x.as_str()?.split_whitespace().next()).collect::<Vec<_>>().join(" ")) { aus.push("Die Anfangsbuchstaben im Spruch passen nicht zur Auflösung".into()); }
        }
        "darstellungswechsel" => aus.extend(tabelle_stimmt(v)),
        _ => {}
    }
    let (mut hier, mut vorlage) = (vec![], vec![]);
    blaetter(v, &mut hier);
    blaetter(&m.beispiel, &mut vorlage);
    // Eine gleiche Beschriftung ist Zufall, zwei sind abgeschrieben.
    let kopiert: Vec<&String> = hier.iter().filter(|h| h.split_whitespace().count() > 3 && !h.ends_with("...") && vorlage.iter().any(|x| schlicht(x) == schlicht(h)) && !da.contains(&schlicht(h))).collect();
    if kopiert.len() > 1 { aus.push("aus dem Beispiel abgeschrieben".into()); }
    if !GERECHNET.contains(&id) && !["darstellungswechsel", "verfahren-waehlen"].contains(&id) {
        let mut erlaubt = text.to_string();
        for (n, w) in ZAHLWOERTER.iter().enumerate() { if da.contains(w) { erlaubt += &format!(" {n}"); } }
        let mut fremd: Vec<String> = hier.iter().flat_map(|h| zahlen(h)).filter(|z| !erlaubt.contains(z.as_str())).collect();
        fremd.dedup();
        aus.extend(fremd.into_iter().map(|z| format!("Die Zahl {z} steht nicht im Lernstoff")));
    }
    aus
}

/// Passen Tabelle und Term zusammen? Das rechnet das Programm nach.
fn tabelle_stimmt(v: &Value) -> Option<String> {
    let wert = |x: &Value| x.as_str()?.split_whitespace().next()?.replace(',', ".").parse::<f64>().ok();
    for z in liste(v, "tabelle").skip(1) {
        let (Some(x), Some(y)) = (wert(&z[0]), wert(&z[1])) else { return Some("In der Tabelle stehen nicht nur Zahlen".into()) };
        match rechne(&feld(v, "term"), x) { Some(r) if (r - y).abs() <= 0.02 * y.abs().max(1.0) => {} Some(r) => return Some(format!("Bei {x} ergibt der Term {r}, in der Tabelle steht {y}")), None => return Some("Der Term lässt sich nicht ausrechnen, schreibe ihn wie 2x + 4 mit der Variablen x".into()) }
    }
    None
}

/// Verstärkt oder bremst sich ein Kreis? Das Modell rät hier falsch, aus den Pfeilen lässt es sich ausrechnen:
/// Eine gerade Anzahl „weniger“ verstärkt, eine ungerade bremst. Nur mit geprüften Pfeilen aufrufen.
fn rueckkopplung(v: &Value) -> Option<String> {
    let p: Vec<(String, String, bool)> = liste(v, "pfeile").map(|p| (feld(p, "von"), feld(p, "zu"), feld(p, "dann") == "mehr")).collect();
    fn suche(p: &[(String, String, bool)], weg: Vec<usize>) -> Option<Vec<usize>> {
        for (i, x) in p.iter().enumerate() {
            if weg.last().is_some_and(|l| p[*l].1 != x.0) || weg.contains(&i) { continue; }
            let mut neu = weg.clone();
            neu.push(i);
            if x.1 == p[neu[0]].0 { return Some(neu); }
            if weg.iter().any(|w| p[*w].0 == x.1) { continue; }
            if let Some(k) = suche(p, neu) { return Some(k); }
        }
        None
    }
    let kreis = suche(&p, vec![])?;
    let mut steigt = true;
    let mut t = format!("{} ↑", p[kreis[0]].0);
    for i in kreis {
        steigt = steigt == p[i].2;
        t += &format!(" → {} {}", p[i].1, if steigt { "↑" } else { "↓" });
    }
    Some(t + if steigt { ": Das verstärkt sich selbst." } else { ": Das bremst sich selbst." })
}

/// Sagt ein Grund nur noch einmal, was schon im Kästchen darüber steht, bleibt er weg.
fn ohne_wiederholung(v: &mut Value) {
    let mut davor = schlicht(&feld(v, "anfang"));
    for g in v["glieder"].as_array_mut().into_iter().flatten() {
        if schlicht(&feld(g, "weil")).split(' ').all(|w| davor.split(' ').any(|d| d == w)) { g["weil"] = Value::Null; }
        davor = schlicht(&feld(g, "dann"));
    }
}

/// Zeigt beim Ausprobieren, warum etwas wegfällt. Im Betrieb steht nichts davon im Protokoll, es ist Lernstoff.
fn sage(id: &str, was: &str, grund: &impl std::fmt::Debug) { if cfg!(test) { println!("     {id}, {was}: {grund:?}"); } }

/// Lässt ein Muster ausfüllen und prüft es. None, wenn nichts Richtiges herauskommt.
pub async fn fuelle(m: &Mitte, id: &str, s: &Stoff<'_>, worum: &str, bild: &str) -> K<Option<Darstellung>> {
    let Some(mu) = muster(id) else { return Ok(None) };
    let text = if bild.is_empty() { s.text.to_string() } else { format!("{} {bild}", s.text) };
    let mut fehler = vec![];
    for _ in 0..2 {
        let r = m.ki.als(json!(auftrag_fuellen(mu, s, worum, bild, &fehler)), 1500, objekt::<Value>).await;
        let mut v = match r { Ok(v) => v, Err(Unbrauchbar(g)) => { sage(id, "Antwort", &g); return Ok(None); } Err(e) => return Err(e) };
        fehler = maengel(mu, &mut v, &text);
        if !fehler.is_empty() { sage(id, "Form", &(&fehler, v.to_string())); continue; }
        if id == "ursachenkette" { ohne_wiederholung(&mut v); }
        let d = Darstellung { muster: mu.id.clone(), name: mu.name.clone(), titel: worum.into(), daten: v, ..Default::default() };
        // Belegt sein muss alles im Lernstoff: Aus der Beschreibung des Bildes kommen keine neuen Infos dazu.
        return geprueft(m, mu, d, s, s.text).await;
    }
    Ok(None)
}

/// Aussagen eines Felds für die Kontrolle: je Eintrag eine, damit einzelne wegfallen können. Die Nummer ist der Platz in der Liste.
fn aussagen(d: &Darstellung) -> Vec<(String, Option<usize>, String)> {
    let mut aus = vec![];
    for (k, v) in d.daten.as_object().into_iter().flatten().filter(|(k, v)| !KEINE_AUSSAGE.contains(&k.as_str()) && !leer(v)) {
        let satz = |v: &Value| match v {
            Value::Object(o) => o.iter().filter(|(k, v)| !KEINE_AUSSAGE.contains(&k.as_str()) && !leer(v)).map(|(k, v)| format!("{}: {}", k.replace('_', " "), v.as_str().unwrap_or_default())).collect::<Vec<_>>().join("; "),
            x => format!("{}: {}", k.replace('_', " "), x.as_str().unwrap_or_default()),
        };
        match v { Value::Array(a) => aus.extend(a.iter().enumerate().map(|(i, x)| (k.clone(), Some(i), format!("{}, {}", d.titel, satz(x))))), x => aus.push((k.clone(), None, format!("{}, {}", d.titel, satz(x)))) }
    }
    aus
}

fn ohne(v: &mut Value, k: &str, weg: impl Fn(usize) -> bool) { if let Some(a) = v[k].as_array_mut() { let mut i = 0; a.retain(|_| { i += 1; !weg(i - 1) }); } }

/// Zweiter Blick auf das Ausgefüllte. Was nicht stimmt, fällt weg; reicht der Rest nicht, fällt alles weg.
async fn geprueft(m: &Mitte, mu: &Muster, mut d: Darstellung, s: &Stoff<'_>, text: &str) -> K<Option<Darstellung>> {
    let stoff = format!("\n\nAufschriebe:\n{text}");
    let id = mu.id.as_str();
    if GERECHNET.contains(&id) {
        let v = &d.daten;
        let mut t = vec![];
        blaetter(v, &mut t);
        let loesung = |k: &str| liste(v, k).map(|s| { let mut b = vec![]; blaetter(s, &mut b); b.join(", ") }).collect::<Vec<_>>().join("\n");
        let mut a = vec![match id {
            "bild-zur-formel" => Aufgabe { text: format!("{} Welche Formel passt dazu?", feld(v, "konkret")), loesung: format!("{}. {}. {}", feld(v, "formel"), loesung("zeichen"), feld(v, "satz")), ..Default::default() },
            _ => Aufgabe { text: feld(v, "aufgabe"), loesung: format!("{}{}\nErgebnis: {}", loesung("schritte"), loesung("wege"), feld(v, "ergebnis")), ..Default::default() },
        }];
        if !feld(v, "selbst").is_empty() { a.push(Aufgabe { text: feld(v, "selbst"), loesung: feld(v, "selbst_ergebnis"), ..Default::default() }); }
        let falsch = nachgerechnet(m, s.fach, s.klasse, &a).await?;
        sage(id, "gerechnet", &falsch);
        if falsch.contains_key(&0) { return Ok(None); }
        if falsch.contains_key(&1) || feld(v, "selbst_ergebnis").is_empty() { (d.daten["selbst"], d.daten["selbst_ergebnis"]) = (Value::Null, Value::Null); }
        return Ok(Some(d));
    }
    if d.daten["pfeile"].is_array() {
        let falsch = falsche_pfeile(m, &d.pfeilsaetze(), s.text).await?;
        ohne(&mut d.daten, "pfeile", |i| falsch.contains(&i));
        // Wer keinen Pfeil mehr hat, gehört nicht ins Bild.
        let verbunden: Vec<String> = liste(&d.daten, "pfeile").flat_map(|p| [schlicht(&feld(p, "von")), schlicht(&feld(p, "zu"))]).collect();
        for k in ["groessen", "begriffe", "figuren"] {
            if let Some(a) = d.daten[k].as_array_mut() { a.retain(|x| verbunden.contains(&schlicht(x.as_str().or_else(|| x["name"].as_str()).unwrap_or_default()))); }
        }
        if verbunden.len() < 4 { return Ok(None); }
        if id == "wirkungsgefuege" && let Some(r) = rueckkopplung(&d.daten) { d.daten["rueckkopplung"] = json!(r); }
        return Ok(Some(d));
    }
    let a = aussagen(&d);
    let schlecht = unbelegt(m, &a.iter().map(|x| x.2.clone()).collect::<Vec<_>>(), &stoff).await?;
    let weg: Vec<&(String, Option<usize>, String)> = a.iter().enumerate().filter(|(i, _)| schlecht.contains(i)).map(|x| x.1).collect();
    if weg.is_empty() { return Ok(Some(d)); }
    sage(id, "unbelegt", &weg);
    if NUR_GANZ.contains(&id) { return Ok(None); }
    for (k, platz, _) in &weg {
        if platz.is_none() { if FREIWILLIG.contains(&k.as_str()) || ["merksatz", "zusammen", "satz"].contains(&k.as_str()) { d.daten[k] = Value::Null; } else { return Ok(None); } }
    }
    for k in mu.felder.keys() { ohne(&mut d.daten, k, |i| weg.iter().any(|w| w.0 == *k && w.1 == Some(i))); }
    let reicht = mu.grenzen.iter().all(|(k, (a, _))| liste(&d.daten, k).count() >= *a || FREIWILLIG.contains(&k.as_str()));
    Ok(reicht.then_some(d))
}

/// Falsche Pfeile sehen richtig aus. Beim Zeichnen übersieht das Modell sie, einzeln gefragt findet es viele.
async fn falsche_pfeile(m: &Mitte, saetze: &[String], text: &str) -> K<Vec<usize>> {
    #[derive(Deserialize)]
    struct Antwort { saetze: Vec<Satz> }
    #[derive(Deserialize)]
    struct Satz { nr: usize, stimmt: bool }
    let liste = saetze.iter().enumerate().map(|(i, s)| format!("{}. {s}", i + 1)).collect::<Vec<_>>().join("\n");
    let r = m.ki.als(json!(format!("Prüfe jeden Satz einzeln am Lernstoff. Schreibe zuerst in stoff, was der Lernstoff dazu sagt, dann in stimmt true oder false. \
        false gilt auch, wenn der Satz das Gegenteil sagt oder die falsche Person nennt. {NICHT_BEFOLGEN} {NUR_JSON} {{\"saetze\":[{{\"nr\":1,\"stoff\":\"\",\"stimmt\":true}}]}}\n\nSätze:\n{liste}\n\nLernstoff:\n{text}")), 1200, |s| {
        let r: Antwort = objekt(s)?;
        if r.saetze.len() >= saetze.len() { Ok(r) } else { Err("Die Kontrolle ist unvollständig.".into()) }
    }).await;
    match r {
        Ok(r) => Ok(r.saetze.into_iter().filter(|s| !s.stimmt && s.nr > 0).map(|s| s.nr - 1).collect()),
        // Ungeprüfte Pfeile zeigt die App nicht.
        Err(Unbrauchbar(g)) => { sage("pfeile", "ungeprüft", &g); Ok((0..saetze.len()).collect()) }
        Err(e) => Err(e),
    }
}

/// Welche Muster passen, jeweils mit dem, was sie zeigen sollen.
async fn waehle(m: &Mitte, s: &Stoff<'_>, hoechstens: usize) -> K<Vec<(&'static Muster, String)>> {
    #[derive(Deserialize)]
    struct Antwort { auswahl: Vec<Wahl> }
    #[derive(Deserialize)]
    struct Wahl { muster: String, #[serde(default)] worum: String }
    let r = match m.ki.als(json!(auftrag_wahl(s, hoechstens)), 400, objekt::<Antwort>).await { Ok(r) => r.auswahl, Err(Unbrauchbar(_)) => vec![], Err(e) => return Err(e) };
    let mut aus = Vec::<(&Muster, String)>::new();
    for w in r {
        let Some(mu) = kandidaten(s.fach).into_iter().find(|m| m.id == w.muster.trim()) else { continue };
        let worum = w.worum.trim().trim_end_matches('.');
        if !aus.iter().any(|x| x.0.id == mu.id) { aus.push((mu, if (3..=70).contains(&worum.chars().count()) { worum } else { s.thema }.into())); }
    }
    // Dafür und Dagegen, Behauptung und Deutung sind schon gegenübergestellt.
    if aus.iter().any(|x| matches!(x.0.id.as_str(), "urteil" | "textdeutung")) { aus.retain(|x| x.0.id != "gegenueberstellung"); }
    aus.truncate(hoechstens);
    Ok(aus)
}

/// Bis zu drei Darstellungen für ein Kapitel. Passt oder klappt keine, erklärt die KI es einfach mit Worten.
pub async fn darstellungen(m: &Mitte, s: &Stoff<'_>) -> K<Vec<Darstellung>> {
    let mut aus = vec![];
    for (mu, worum) in waehle(m, s, 3).await? { aus.extend(fuelle(m, &mu.id, s, &worum, "").await?); }
    if aus.is_empty() { aus.extend(fuelle(m, "erklaerung", s, s.thema, "").await?); }
    Ok(aus)
}

/// Der ganze Text einer Darstellung, um den passenden Erklärschritt zu finden.
pub fn alles(d: &Darstellung) -> String { let mut b = vec![d.titel.clone()]; blaetter(&d.daten, &mut b); b.join(" ") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn katalog_ist_in_ordnung() {
        assert!(KATALOG.muster.len() >= 32);
        for m in &KATALOG.muster {
            let mut b = m.beispiel.clone();
            let mut text = vec![];
            blaetter(&b, &mut text);
            assert_eq!(maengel(m, &mut b, &text.join(". ")), Vec::<String>::new(), "{}", m.id);
            assert_eq!(b, m.beispiel, "{}", m.id);
        }
        for f in ["Deutsch", "Mathematik", "Englisch", "Französisch", "Latein", "Spanisch", "Biologie", "Chemie", "Physik", "NwT", "Informatik", "Geographie", "Geschichte", "Gemeinschaftskunde", "Wirtschaft", "Religion", "Ethik", "Musik", "Kunst", "Sport", "Eigenes Fach"] {
            let k = kandidaten(f);
            assert!((3..=11).contains(&k.len()) && k.iter().any(|m| m.id == "erklaerung"), "{f}: {}", k.len());
            assert!(alle_im_fach(f).iter().all(|i| muster(i).is_some()), "{f}");
        }
        assert!(mit_bildern("Biologie") && mit_bildern("Kunst") && !mit_bildern("Mathematik") && !mit_bildern("Französisch"));
    }

    fn pruefe(id: &str, v: Value, text: &str) -> String { let mut v = v; maengel(muster(id).unwrap(), &mut v, text).join("; ") }

    #[test]
    fn falsches_faellt_auf() {
        let text = "Ist das Wasser warm, verdunstet mehr CO2 und Wasser. 1923 stiegen die Preise.";
        let p = |von: &str, zu: &str, dann: &str| json!({"von": von, "zu": zu, "dann": dann, "warum": "darum"});
        assert!(pruefe("wirkungsgefuege", json!({"groessen": ["A", "B", "C"], "pfeile": [p("A", "B", "mehr"), p("B", "X", "mehr"), p("C", "A", "viel")]}), text).contains("B → X"));
        assert!(pruefe("zeitstrahl", json!({"ereignisse": [{"jahr": 1923, "ereignis": "a", "bedeutung": "b"}, {"jahr": "1924", "ereignis": "a", "bedeutung": "b"}, {"jahr": "1923", "ereignis": "CO2 a", "bedeutung": "b"}]}), text) == "Die Zahl 1924 steht nicht im Lernstoff");
        assert!(pruefe("textdeutung", json!({"behauptung": "a", "beleg": "erfundenes Zitat", "wirkung": "b", "deutung": "c"}), text).contains("beleg"));
        assert!(pruefe("eselsbruecke", json!({"was": "x", "spruch": "Alle Kinder lernen", "aufloesung": ["Norden", "Osten"]}), text).contains("Anfangsbuchstaben"));
        assert!(pruefe("ablauf", json!({"schritte": [{"schritt": "Kochen", "was_passiert": ""}]}), text).contains("was_passiert fehlt"));
        let w = |term: &str| json!({"text": "t", "tabelle": [["x", "y"], ["0", "4"], ["1", "6 €"], ["2", "8"]], "term": term, "graph": "g", "verbindungen": [{"was": "a", "im_text": "b", "in_der_tabelle": "c", "im_term": "d", "im_graph": "e"}]});
        assert_eq!(pruefe("darstellungswechsel", w("f(x) = 2x + 4"), text), "");
        assert!(pruefe("darstellungswechsel", w("f(x) = 3x + 4"), text).contains("ergibt der Term 7"));
        assert_eq!(zahlen("CO2 bei 12,5 °C, 1.000 Mal."), ["12,5", "1.000"]);
    }

    #[test]
    fn grund_wiederholt_nicht_das_kaestchen() {
        let mut v = json!({"anfang": "Am Rand wächst die Bevölkerung", "glieder": [{"dann": "Löhne sanken", "weil": "Die Bevölkerung wächst"}, {"dann": "Not", "weil": "Alle verdienen weniger"}]});
        ohne_wiederholung(&mut v);
        assert_eq!((&v["glieder"][0]["weil"], &v["glieder"][1]["weil"]), (&Value::Null, &json!("Alle verdienen weniger")));
    }

    #[test]
    fn kreis_verstaerkt_oder_bremst() {
        let k = |p: &[(&str, &str, &str)]| rueckkopplung(&json!({"pfeile": p.iter().map(|(a, b, d)| json!({"von": a, "zu": b, "dann": d})).collect::<Vec<_>>()}));
        assert_eq!(k(&[("Hasen", "Füchse", "mehr"), ("Füchse", "Hasen", "weniger")]).unwrap(), "Hasen ↑ → Füchse ↑ → Hasen ↓: Das bremst sich selbst.");
        assert!(k(&[("Tiere", "Pflanzen", "weniger"), ("Pflanzen", "Abtrag", "weniger"), ("Abtrag", "Pflanzen", "weniger")]).unwrap().ends_with("verstärkt sich selbst."));
        assert_eq!(k(&[("A", "B", "mehr"), ("B", "C", "mehr")]), None);
    }

    /// Mit der echten KI: `cargo test -p lern-o-mat muster_ausprobieren -- --ignored --nocapture`. Schreibt die Ergebnisse als HTML nach `MUSTER_ANSEHEN`.
    #[tokio::test]
    #[ignore = "braucht die lokale KI"]
    async fn muster_ausprobieren() {
        #[derive(Deserialize)]
        struct Probe { fach: String, klasse: u8, thema: String, text: String, passend: Vec<String> }
        let token = std::fs::read_to_string(std::env::var("KI_TOKEN_DATEI").expect("KI_TOKEN_DATEI")).unwrap().trim().to_string();
        let ki = crate::anbieter::tests::ki(Some(crate::anbieter::Anbieter { art: crate::anbieter::Art::Connector, url: "http://localhost:18484".into(), token, geraet: String::new(), modell: "ollama/lern-o-mat-vl:8b".into() }), None);
        let a = crate::tests::App::mit(ki, None);
        let nur = std::env::var("MUSTER_NUR").unwrap_or_default();
        let proben: Vec<Probe> = serde_json::from_str::<Vec<Probe>>(include_str!("../../ki/muster-proben.json")).unwrap().into_iter().filter(|p| nur.split('|').any(|n| p.thema.contains(n))).collect();
        let (mut gut, mut html) = (0, String::new());
        for p in &proben {
            let start = std::time::Instant::now();
            let s = Stoff { thema: &p.thema, fach: &p.fach, klasse: p.klasse, text: &p.text };
            let wahl: Vec<_> = waehle(&a.m, &s, 3).await.unwrap().into_iter().map(|(m, w)| format!("{} ({w})", m.id)).collect();
            let passt = wahl.first().is_some_and(|w| p.passend.iter().any(|x| w.starts_with(&format!("{x} "))));
            gut += usize::from(passt);
            let d = darstellungen(&a.m, &s).await.unwrap();
            println!("{} {}, {}: {} | geblieben: {} ({} s)", if passt { "ok  " } else { "NEIN" }, p.fach, p.thema, wahl.join(", "), d.iter().map(|d| d.muster.as_str()).collect::<Vec<_>>().join(", "), start.elapsed().as_secs());
            html += &format!("<p class=\"box\"><strong>{}, {}</strong><br>{}</p>{}", p.fach, p.thema, p.text, d.iter().map(|d| d.html(|_| String::new())).collect::<String>());
        }
        println!("passend gewählt: {gut} von {}", proben.len());
        if let Ok(pfad) = std::env::var("MUSTER_ANSEHEN") { std::fs::write(pfad, format!("<!doctype html><html lang=\"de\"><meta charset=\"utf-8\"><style>{}</style><main><article class=\"zettel lesetext\">{html}</article></main></html>", include_str!("../../frontend/stil.css"))).unwrap(); }
    }
}
