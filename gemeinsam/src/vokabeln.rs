//! Vokabeltrainer: Listen aus einem Text lesen, Antworten prüfen und aussuchen, was dran ist. Rechnet ohne KI.
use crate::lernpfad::Kartenstand;
use crate::zettel::normal;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub const LISTEN: i64 = 60;
pub const VOKABELN_JE_LISTE: usize = 200;
pub const VOKABEL_LAENGE: usize = 80;
pub const JE_RUNDE: usize = 20;
/// So viele neue Wörter kommen höchstens in eine Runde, sonst bleibt nichts hängen.
pub const NEUE_JE_RUNDE: usize = 8;
pub const SPRACHEN: [&str; 4] = ["Englisch", "Französisch", "Latein", "Spanisch"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vokabel { pub fremd: String, pub deutsch: String }

/// Wohin übersetzt wird. Erst erkennen, dann selbst schreiben.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Richtung { Deutsch, Fremd }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VokabelListe {
    pub id: i64,
    pub titel: String,
    pub fach: String,
    pub vokabeln: Vec<Vokabel>,
    /// Heute dran, neue eingeschlossen.
    pub faellig: u32,
    /// In beide Richtungen sicher.
    pub sitzt: u32,
}

/// Zum Anlegen und Ändern: der Text mit einer Vokabel je Zeile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VokabelText { pub titel: String, pub fach: String, pub text: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VokabelKarte { pub vokabel: Vokabel, pub richtung: Richtung, pub neu: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VokabelAntwort { pub fremd: String, pub richtung: Richtung, pub antwort: String }

/// Liest eine Vokabel je Zeile, das fremde Wort zuerst: „house = Haus“, „la maison – das Haus“ oder mit Tabulator. Liefert auch die Zeilen, die nicht passen.
pub fn lies(text: &str) -> (Vec<Vokabel>, Vec<String>) {
    let (mut aus, mut nicht) = (Vec::<Vokabel>::new(), vec![]);
    // Fettdruck aus einem Lernzettel gehört nicht zum Wort.
    let text = text.replace("**", "");
    for z in text.lines().map(str::trim).filter(|z| !z.is_empty()) {
        // Ein Bindestrich trennt nur mit Leerzeichen, sonst zerfiele „peut-être“.
        let teile = ["\t", "=", " – ", " — ", " - ", ";", ":"].iter().find_map(|t| z.split_once(t));
        let kurz = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        match teile.map(|(a, b)| (kurz(a.trim_start_matches(['•', '*'])), kurz(b))) {
            Some((a, b)) if !normal(&a).is_empty() && !normal(&b).is_empty() && a.chars().count() <= VOKABEL_LAENGE && b.chars().count() <= VOKABEL_LAENGE =>
                if !aus.iter().any(|v| schluessel(&v.fremd) == schluessel(&a)) { aus.push(Vokabel { fremd: a, deutsch: b }); },
            _ => nicht.push(z.to_string()),
        }
    }
    (aus, nicht)
}

pub fn als_text(v: &[Vokabel]) -> String { v.iter().map(|v| format!("{} = {}", v.fremd, v.deutsch)).collect::<Vec<_>>().join("\n") }

/// Unter diesem Namen merkt sich die App den Stand eines Wortes.
pub fn schluessel(fremd: &str) -> String { fremd.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase() }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Treffer { Richtig, /// Nur ein Akzent, ein Buchstabe oder der Artikel stimmt nicht.
    Fast, Falsch }

fn ohne_akzente(s: &str) -> String {
    s.chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ā' => 'a', 'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e', 'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ō' => 'o', 'ú' | 'ù' | 'û' | 'ū' => 'u', 'ç' => 'c', 'ñ' => 'n', 'ÿ' => 'y', c => c }).collect()
}

/// Alle Schreibweisen, die gelten: „Haus / Gebäude“, „(sich) freuen“ mit und ohne Klammer.
fn varianten(s: &str) -> Vec<String> {
    let mut aus = vec![];
    // Kommas in Klammern trennen nichts: „gehen (zu Fuß, langsam)“.
    let (mut teile, mut tiefe) = (vec![String::new()], 0);
    for c in s.chars() {
        match c { '(' | '[' => tiefe += 1, ')' | ']' => tiefe -= 1, _ => () }
        if tiefe == 0 && matches!(c, '/' | ',' | ';') { teile.push(String::new()); } else if let Some(t) = teile.last_mut() { t.push(c); }
    }
    for t in teile {
        let mut ohne = String::new();
        let mut tiefe = 0;
        for c in t.chars() { match c { '(' | '[' => tiefe += 1, ')' | ']' => tiefe -= 1, c if tiefe == 0 => ohne.push(c), _ => () } }
        for v in [t.replace(['(', ')', '[', ']'], ""), ohne] { let v = v.split_whitespace().collect::<Vec<_>>().join(" "); if !normal(&v).is_empty() && !aus.contains(&v) { aus.push(v); } }
    }
    // Die ganze Zeile gilt auch, wenn jemand alles hinschreibt.
    aus.push(s.to_string());
    aus
}

const ARTIKEL_DEUTSCH: [&str; 9] = ["der ", "die ", "das ", "ein ", "eine ", "einen ", "sich ", "etwas ", "jemanden "];
const ARTIKEL_FREMD: [&str; 16] = ["the ", "a ", "an ", "to ", "le ", "la ", "les ", "un ", "une ", "des ", "el ", "los ", "las ", "una ", "l'", "l’"];

/// Fremdes muss genau stimmen, im Deutschen ist ein Tippfehler in längeren Wörtern erlaubt.
pub fn pruefe(v: &Vokabel, richtung: Richtung, antwort: &str) -> Treffer {
    let (loesung, artikel): (&str, &[&str]) = match richtung { Richtung::Deutsch => (&v.deutsch, &ARTIKEL_DEUTSCH), Richtung::Fremd => (&v.fremd, &ARTIKEL_FREMD) };
    let ohne = |s: &str| { let k = s.trim().to_lowercase(); artikel.iter().find_map(|a| k.strip_prefix(a)).map(str::to_string).unwrap_or(k) };
    if normal(antwort).is_empty() { return Treffer::Falsch; }
    let (genau, kern) = (normal(antwort), normal(&ohne(antwort)));
    let mut fast = false;
    for l in varianten(loesung) {
        let (l_genau, l_kern) = (normal(&l), normal(&ohne(&l)));
        if genau == l_genau { return Treffer::Richtig; }
        // „to go“ und „go“ sind dasselbe, bei „la maison“ gehört der Artikel dazu.
        let nur_verb = l.trim().to_lowercase().starts_with("to ") || antwort.trim().to_lowercase().starts_with("to ");
        let tippfehler = kern.chars().count() >= 5 && crate::aufgaben::fast_gleich(&kern, &l_kern);
        match richtung {
            Richtung::Deutsch if kern == l_kern || tippfehler && l_kern.chars().count() >= 6 => return Treffer::Richtig,
            Richtung::Fremd if kern == l_kern && nur_verb => return Treffer::Richtig,
            _ => fast |= kern == l_kern || tippfehler || ohne_akzente(&kern) == ohne_akzente(&l_kern),
        }
    }
    if fast { Treffer::Fast } else { Treffer::Falsch }
}

/// Sucht aus, was in die nächste Runde kommt: Fälliges zuerst, dann höchstens ein paar neue.
/// Selbst schreiben kommt erst, wenn das Wort einmal erkannt wurde.
pub fn runde(l: &[Vokabel], stand: impl Fn(&str, Richtung) -> Option<Kartenstand>, heute: NaiveDate) -> Vec<VokabelKarte> {
    let (mut dran, mut neu) = (vec![], vec![]);
    for v in l {
        let k = schluessel(&v.fremd);
        let (d, f) = (stand(&k, Richtung::Deutsch), stand(&k, Richtung::Fremd));
        match d { None => neu.push(VokabelKarte { vokabel: v.clone(), richtung: Richtung::Deutsch, neu: true }), Some(d) if d.faellig(heute) => dran.push((d.fach, d.zuletzt, VokabelKarte { vokabel: v.clone(), richtung: Richtung::Deutsch, neu: false })), _ => () }
        match f {
            Some(f) if f.faellig(heute) => dran.push((f.fach, f.zuletzt, VokabelKarte { vokabel: v.clone(), richtung: Richtung::Fremd, neu: false })),
            None if d.is_some_and(|d| d.fach > 0) => dran.push((0, None, VokabelKarte { vokabel: v.clone(), richtung: Richtung::Fremd, neu: false })),
            _ => (),
        }
    }
    dran.sort_by_key(|x| (x.0, x.1));
    let mut aus: Vec<VokabelKarte> = dran.into_iter().map(|x| x.2).take(JE_RUNDE).collect();
    let platz = (JE_RUNDE - aus.len()).min(NEUE_JE_RUNDE);
    aus.extend(neu.into_iter().take(platz));
    aus
}

/// Sicher in beide Richtungen.
pub fn sitzt(d: Option<Kartenstand>, f: Option<Kartenstand>) -> bool { d.is_some_and(|k| k.fach >= 3) && f.is_some_and(|k| k.fach >= 3) }

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn v(fremd: &str, deutsch: &str) -> Vokabel { Vokabel { fremd: fremd.into(), deutsch: deutsch.into() } }

    #[test]
    fn listen_lesen() {
        let (l, nicht) = lies("house = Haus\n\n  la  maison – das Haus\npeut-être - vielleicht\nto run\trennen\nHouse = Gebäude\nnur ein Wort\n= leer\nêtre: sein");
        assert_eq!(l, [v("house", "Haus"), v("la maison", "das Haus"), v("peut-être", "vielleicht"), v("to run", "rennen"), v("être", "sein")]);
        assert_eq!(nicht, ["nur ein Wort", "= leer"]);
        assert_eq!(lies(&als_text(&l)).0, l);
    }

    #[test]
    fn antworten_pruefen() {
        use {Richtung::*, Treffer::*};
        for (w, r, a, soll) in [
            (v("house", "das Haus / Gebäude"), Deutsch, "haus", Richtig), (v("house", "das Haus / Gebäude"), Deutsch, "Gebäude", Richtig), (v("house", "das Haus / Gebäude"), Deutsch, "Gebaude", Richtig), (v("house", "Haus"), Deutsch, "Maus", Falsch),
            (v("house", "Haus"), Fremd, "house", Richtig), (v("house", "Haus"), Fremd, "hause", Fast), (v("house", "Haus"), Fremd, "horse!", Fast), (v("house", "Haus"), Fremd, "", Falsch),
            (v("to go", "gehen"), Fremd, "go", Richtig), (v("la maison", "das Haus"), Fremd, "maison", Fast), (v("la maison", "das Haus"), Fremd, "le maison", Fast), (v("la maison", "das Haus"), Fremd, "La Maison", Richtig),
            (v("l'élève", "der Schüler"), Fremd, "l'eleve", Fast), (v("l'élève", "der Schüler"), Fremd, "l’élève", Richtig), (v("dog", "Hund"), Fremd, "dig", Falsch),
            (v("se réjouir", "(sich) freuen"), Deutsch, "freuen", Richtig), (v("se réjouir", "(sich) freuen"), Deutsch, "sich freuen", Richtig),
            (v("walk", "gehen (zu Fuß, langsam)"), Deutsch, "gehen", Richtig), (v("walk", "gehen (zu Fuß, langsam)"), Deutsch, "langsam", Falsch),
        ] { assert_eq!(pruefe(&w, r, a), soll, "{w:?} {a}"); }
    }

    #[test]
    fn erst_erkennen_dann_schreiben() {
        let tag = |t| NaiveDate::from_ymd_opt(2027, 1, t).unwrap();
        let l: Vec<Vokabel> = (0..30).map(|i| v(&format!("w{i}"), "x")).collect();
        let mut s = HashMap::<(String, Richtung), Kartenstand>::new();
        let hole = |s: &HashMap<(String, Richtung), Kartenstand>, t| runde(&l, |k, r| s.get(&(k.into(), r)).copied(), tag(t));
        let r = hole(&s, 1);
        assert_eq!((r.len(), r.iter().all(|k| k.neu && k.richtung == Richtung::Deutsch)), (NEUE_JE_RUNDE, true));
        for k in &r { s.insert((k.vokabel.fremd.clone(), k.richtung), Kartenstand::default().nach_antwort(k.vokabel.fremd != "w0", tag(1))); }
        let r = hole(&s, 1);
        assert_eq!(r.iter().filter(|k| k.richtung == Richtung::Fremd).count(), NEUE_JE_RUNDE - 1, "was noch nicht erkannt ist, muss man noch nicht schreiben");
        assert_eq!(r.len(), 15);
        let r = hole(&s, 2);
        assert_eq!(r.len(), JE_RUNDE);
        assert!(r.iter().filter(|k| k.neu).count() <= NEUE_JE_RUNDE);
    }
}
