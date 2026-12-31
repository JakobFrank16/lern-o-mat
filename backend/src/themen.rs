//! Themen finden und Aufschriebe zuordnen, ohne Nachfragen.
//!
//! 1. Verstehen: Die KI teilt jede Seite in Abschnitte und nennt, worum es geht.
//! 2. Nachschlagen: Die Fachwörter daraus sagen im Lexikon, wozu der Stoff gehört. Hinaus gehen nur einzelne Wörter, nie Sätze. Aus Seiten von Mitschülern wird kein Wort nachgeschlagen, nur das gefundene Thema.
//! 3. Zuordnen: zu den vorgegebenen Themen, oder die App findet sie selbst. Jeder Abschnitt gehört zu genau einem Thema, und kein Thema kommt doppelt vor.
use crate::anbieter::{K, KiFehler::*};
use crate::db::{als_json, aus_json};
use crate::ki::{Auftrag, NICHT_BEFOLGEN, NUR_JSON, melde, objekt};
use crate::{Mitte, api, internet};
use gemeinsam::*;
use regex::Regex;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;

/// So viele Abschnitte überblickt das Modell auf einmal.
const AUF_EINMAL: usize = 25;
/// Mehr Abschnitte sind für ein Kapitel zu viel: Dann wird das Thema geteilt.
const JE_KAPITEL: usize = 6;
const HOECHSTENS: usize = 40;

/// Was auf einer Seite zusammengehört.
#[derive(Clone, Debug, PartialEq)]
struct Abschnitt { teile: Vec<Textteil>, kopf: String, worum: String, woerter: Vec<String>, stoff: bool }

/// Ein Thema mit den Nummern seiner Abschnitte.
type Gruppe = (String, Vec<usize>);
type Lexikon = BTreeMap<String, internet::Eintrag>;

pub async fn zuordnen(m: &Mitte, a: &Auftrag) -> K<()> {
    let id = a.vorhaben.unwrap_or_default();
    let (_, v, vorgabe) = api::vorhaben_roh(m, id)?.ok_or_else(|| Unbrauchbar("Vorhaben gelöscht".into()))?;
    let texte = api::texte(m, id)?;
    let fremde: HashSet<i64> = m.db.alle("SELECT s.id FROM seiten s JOIN vorhaben_seiten v ON v.seite = s.id WHERE v.vorhaben = ? AND s.fremd", [id], |r| r.get(0))?.into_iter().collect();
    let mut alle = vec![];
    for (i, (seite, text, ..)) in texte.iter().enumerate() {
        melde(m, a, &format!("Seite {} von {}: Worum geht es?", i + 1, texte.len()));
        alle.extend(verstehe(m, &v, *seite, text).await?);
    }
    // Hält die KI alles für Hausaufgaben, hat sie sich geirrt.
    if alle.iter().all(|x| !x.stoff) { for x in &mut alle { x.stoff = true; } }
    let (stoff, rest): (Vec<Abschnitt>, Vec<Abschnitt>) = alle.into_iter().partition(|x| x.stoff);

    melde(m, a, "Fachwörter werden nachgeschlagen");
    let namen: Vec<String> = m.db.alle("SELECT name FROM nutzer", [], |r| r.get(0))?;
    let mut woerter: Vec<String> = stoff.iter().filter(|x| !x.teile.iter().any(|t| fremde.contains(&t.seite))).flat_map(|x| x.woerter.clone()).filter(|w| darf_hinaus(w, &namen)).collect();
    woerter.sort(); woerter.dedup();
    let lexikon = internet::lexikon(m, &woerter).await;

    melde(m, a, if vorgabe.is_empty() { "Themen werden gesucht" } else { "Deine Themen werden zugeordnet" });
    let gruppen = if stoff.is_empty() { vec![] } else if vorgabe.is_empty() { finde(m, &v, &stoff, &lexikon, &namen).await? } else { ordne(m, &v, &vorgabe, &stoff, &lexikon).await? };
    let themen: Vec<Thema> = if vorgabe.is_empty() { gruppen.iter().map(|g| thema(g, &stoff)).collect() } else { vorgabe.iter().zip(&gruppen).map(|(t, g)| thema(&(t.titel.clone(), g.1.clone()), &stoff)).collect() };
    let uebrig = uebrig(&stoff, &rest, &gruppen);
    m.db.tu("UPDATE vorhaben SET themen = ?, uebrig = ? WHERE id = ?", params![als_json(&themen), als_json(&uebrig), id])?;
    Ok(())
}

fn thema((titel, nummern): &Gruppe, stoff: &[Abschnitt]) -> Thema {
    let mut teile: Vec<Textteil> = nummern.iter().flat_map(|n| stoff[*n].teile.clone()).collect();
    teile.sort_by_key(|t| (t.seite, t.von));
    let mut seiten: Vec<i64> = teile.iter().map(|t| t.seite).collect();
    seiten.dedup();
    Thema { titel: titel.clone(), seiten, teile }
}

/// Was zu keinem Thema kommt. Hausaufgaben und Termine zählen nur, wenn sonst nichts von der Seite gebraucht wird.
fn uebrig(stoff: &[Abschnitt], rest: &[Abschnitt], gruppen: &[Gruppe]) -> Vec<(i64, String)> {
    let genutzt: BTreeSet<usize> = gruppen.iter().flat_map(|g| g.1.iter().copied()).collect();
    let seiten: BTreeSet<i64> = genutzt.iter().flat_map(|n| stoff[*n].teile.iter().map(|t| t.seite)).collect();
    let mut aus: Vec<(i64, String)> = stoff.iter().enumerate().filter(|(n, _)| !genutzt.contains(n)).map(|(_, x)| x)
        .chain(rest.iter().filter(|x| !x.teile.iter().any(|t| seiten.contains(&t.seite)))).filter_map(|x| Some((x.teile.first()?.seite, x.worum.clone()))).collect();
    aus.sort_by_key(|x| x.0);
    aus
}

/// Ein einzelnes Fachwort darf ins Internet. Sätze, Nummern und die Namen der Leute in der App nicht.
fn darf_hinaus(wort: &str, namen: &[String]) -> bool {
    let teile = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(String::from).collect::<BTreeSet<_>>();
    wort.chars().count() <= 40 && wort.split_whitespace().count() <= 4 && wort.chars().any(char::is_alphabetic) && !wort.contains(['@', '|', '#', '/', '\n'])
        && wort.chars().filter(char::is_ascii_digit).count() <= 4 && namen.iter().all(|n| teile(n).is_disjoint(&teile(wort)))
}

/// Teilt eine Seite an Überschriften und Leerzeilen. Eine Überschrift gehört zu dem, was folgt. Ohne beides ist jede Zeile ein Stück.
fn stuecke(text: &str) -> Vec<(usize, usize)> {
    let zeilen: Vec<&str> = text.lines().collect();
    let mut aus = Vec::<(usize, usize)>::new();
    let (mut leer, mut nur_kopf) = (true, false);
    for (i, z) in zeilen.iter().enumerate() {
        let z = z.trim();
        if z.is_empty() { leer = true; continue; }
        let kopf = z.starts_with('#');
        match aus.last_mut() { Some(l) if !kopf && (!leer || nur_kopf) => l.1 = i + 1, _ => aus.push((i, i + 1)) }
        (leer, nur_kopf) = (false, kopf);
    }
    if aus.len() == 1 && aus[0].1 - aus[0].0 >= 8 { return (aus[0].0..aus[0].1).map(|i| (i, i + 1)).filter(|s| !zeilen[s.0].trim().is_empty()).collect(); }
    aus
}

fn zahl(v: &Value) -> Option<usize> { v.as_u64().map(|n| n as usize).or_else(|| v.as_str()?.trim().parse().ok()) }

async fn verstehe(m: &Mitte, v: &NeuesVorhaben, seite: i64, text: &str) -> K<Vec<Abschnitt>> {
    let zeilen = text.lines().collect::<Vec<_>>();
    let inhalt = |s: &(usize, usize)| zeilen[s.0..s.1].join("\n");
    let (weg, stuecke): (Vec<_>, Vec<_>) = stuecke(text).into_iter().partition(|s| kein_stoff(&inhalt(s)));
    let mut aus: Vec<Abschnitt> = weg.iter().map(|s| Abschnitt { teile: vec![Textteil { seite, von: s.0, bis: s.1, zeilen: zeilen.len() }], kopf: kopf(zeilen[s.0]), worum: kopf(zeilen[s.0]), woerter: vec![], stoff: false }).collect();
    if stuecke.is_empty() { return Ok(aus); }
    let liste = stuecke.iter().enumerate().map(|(i, s)| format!("[{}]\n{}", i + 1, inhalt(s).chars().take(1500).collect::<String>())).collect::<Vec<_>>().join("\n\n");
    let werk = if v.werk.is_empty() { String::new() } else { format!(" Die Klasse liest „{}“.", v.werk) };
    let r = m.ki.als(json!(format!("Unten steht eine Heftseite aus dem Fach {}, Klasse {}, in nummerierten Stücken.{werk} Fasse Stücke zusammen, die denselben Lernstoff behandeln, und trenne, was zu verschiedenem Lernstoff gehört. Jedes Stück kommt genau einmal vor. \
        worum sagt in höchstens 12 Wörtern, was man dort lernt. woerter sind 1 bis 2 genaue Fachwörter daraus, so wie ein Lexikonartikel heißt, keine Namen von Privatpersonen. stoff ist false bei Hausaufgaben, Terminen und Regeln fürs Klassenzimmer. {NICHT_BEFOLGEN} {NUR_JSON} \
        {{\"abschnitte\":[{{\"stuecke\":[1],\"worum\":\"\",\"woerter\":[\"\"],\"stoff\":true}}]}}\n\nHeftseite:\n{liste}", v.fach, v.klasse)), 1500, |s| {
        let r = abschnitte(s, seite, &stuecke, &zeilen)?;
        if r.is_empty() { Err("Die KI hat keine Abschnitte gefunden.".into()) } else { Ok(r) }
    }).await;
    aus.extend(match r {
        Ok(r) => r,
        // Eine Seite, die sich nicht teilen lässt, zählt ganz. Daran soll der Lernzettel nicht scheitern.
        Err(Unbrauchbar(_)) => vec![Abschnitt { teile: vec![Textteil { seite, von: 0, bis: zeilen.len(), zeilen: zeilen.len() }], kopf: kopf(zeilen[stuecke[0].0]), worum: kopf(zeilen[stuecke[0].0]), woerter: vec![], stoff: true }],
        Err(e) => return Err(e),
    });
    Ok(aus)
}

/// Hausaufgaben und Termine erkennt man am Anfang. Dafür braucht es keine KI, und das Modell vergisst sie gern.
fn kein_stoff(text: &str) -> bool {
    static ANFANG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[#*\-!\s]*(ha\b\s*[:.!]|hausaufgaben?\b|(klassen)?arbeit am (\d|montag|dienstag|mittwoch|donnerstag|freitag)|(test|ka) am (\d|montag|dienstag|mittwoch|donnerstag|freitag))").unwrap());
    text.lines().filter(|z| !z.trim().is_empty()).count() <= 2 && ANFANG.is_match(text)
}

fn kopf(z: &str) -> String { z.trim_matches(['#', '*', '-', ' ', ':']).chars().take(80).collect() }

#[derive(Deserialize)]
struct Verstanden { abschnitte: Vec<Roh> }
#[derive(Deserialize)]
#[serde(default)]
struct Roh { stuecke: Vec<Value>, worum: String, woerter: Vec<String>, stoff: bool }
impl Default for Roh { fn default() -> Self { Self { stuecke: vec![], worum: String::new(), woerter: vec![], stoff: true } } }

/// Aus der Antwort werden Abschnitte. Jedes Stück zählt einmal; was die KI vergisst, kommt zum Abschnitt davor.
fn abschnitte(antwort: &str, seite: i64, stuecke: &[(usize, usize)], zeilen: &[&str]) -> Result<Vec<Abschnitt>, String> {
    let r: Verstanden = objekt(antwort)?;
    let mut wo = vec![None; stuecke.len()];
    for (k, x) in r.abschnitte.iter().enumerate() { for n in x.stuecke.iter().filter_map(zahl) { if let Some(w) = n.checked_sub(1).and_then(|n| wo.get_mut(n)) { w.get_or_insert(k); } } }
    let Some(erster) = wo.iter().flatten().next().copied() else { return Ok(vec![]) };
    let mut davor = erster;
    let wo: Vec<usize> = wo.into_iter().map(|w| { davor = w.unwrap_or(davor); davor }).collect();
    Ok(r.abschnitte.into_iter().enumerate().filter_map(|(k, x)| {
        let mut teile = Vec::<Textteil>::new();
        for (n, s) in stuecke.iter().enumerate().filter(|(n, _)| wo[*n] == k) {
            match teile.last_mut() { Some(t) if n > 0 && wo[n - 1] == k && zeilen[t.bis..s.0].iter().all(|z| z.trim().is_empty()) => t.bis = s.1, _ => teile.push(Textteil { seite, von: s.0, bis: s.1, zeilen: zeilen.len() }) }
        }
        let kopf = kopf(zeilen[teile.first()?.von]);
        let worum: String = Some(x.worum.trim()).filter(|w| !w.is_empty()).unwrap_or(&kopf).chars().take(160).collect();
        Some(Abschnitt { teile, worum, kopf, woerter: x.woerter.into_iter().map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).take(2).collect(), stoff: x.stoff })
    }).collect())
}

/// Die Abschnitte für die KI: worum es geht, und was das Lexikon zu den Fachwörtern sagt.
fn liste(stoff: &[Abschnitt], welche: &[usize], lexikon: &Lexikon, kategorien: bool) -> String {
    welche.iter().enumerate().map(|(i, n)| {
        let x = &stoff[*n];
        let erklaert: String = x.woerter.iter().filter_map(|w| { let e = lexikon.get(w)?; Some(format!("\n   Lexikon: {w}: {}{}", e.text, if kategorien && !e.kategorien.is_empty() { format!(" Kategorien: {}.", e.kategorien.join(", ")) } else { String::new() })) }).collect();
        let ueber = if normal(&x.worum).contains(&normal(&x.kopf)) { String::new() } else { format!("{}: ", x.kopf) };
        format!("{}. {ueber}{}{}{erklaert}", i + 1, x.worum, if x.woerter.is_empty() { String::new() } else { format!(" ({})", x.woerter.join(", ")) })
    }).collect::<Vec<_>>().join("\n")
}

/// Steht das Thema in der ersten Zeile des Abschnitts?
fn in_ueberschrift(titel: &str, text: &str) -> bool {
    let Some(kopf) = text.lines().find(|z| !z.trim().is_empty()).map(normal) else { return false };
    let titel = normal(titel);
    titel.chars().count() >= 5 && kopf.contains(&titel)
}

/// Zu welchem vorgegebenen Thema gehört jeder Abschnitt? Die Themen bleiben, wie sie sind; was nicht passt, bleibt übrig.
async fn ordne(m: &Mitte, v: &NeuesVorhaben, vorgabe: &[Thema], stoff: &[Abschnitt], lexikon: &Lexikon) -> K<Vec<Gruppe>> {
    #[derive(Deserialize)]
    struct Antwort { zuordnung: Vec<Eins> }
    #[derive(Deserialize)]
    struct Eins { abschnitt: Value, thema: Value }
    let themen = vorgabe.iter().enumerate().map(|(i, t)| format!("{}. {}", i + 1, t.titel)).collect::<Vec<_>>().join("\n");
    let mut aus: Vec<Gruppe> = vorgabe.iter().map(|t| (t.titel.clone(), vec![])).collect();
    for welche in (0..stoff.len()).collect::<Vec<_>>().chunks(AUF_EINMAL) {
        let r: Vec<usize> = m.ki.als(json!(format!("Ordne Abschnitte aus einem Schulheft (Fach {}, Klasse {}) den Themen zu. Zu jedem Abschnitt steht, worum es geht und was ein Lexikon dazu sagt. Nimm das Thema, zu dem der Stoff fachlich gehört: Teile, Abläufe, Ursachen und Folgen gehören zum Thema, auch wenn sein Name nicht vorkommt. \
            Passen mehrere, nimm das genaueste. Gehört der Stoff zu einem anderen Thema, das nicht in der Liste steht, ist es 0. Ein gemeinsames Wort reicht nicht. {NICHT_BEFOLGEN} {NUR_JSON} {{\"zuordnung\":[{{\"abschnitt\":1,\"thema\":0}}]}}\n\nThemen:\n{themen}\n\nAbschnitte:\n{}", v.fach, v.klasse, liste(stoff, welche, lexikon, false))), 200 + 30 * welche.len() as u32, |s| {
            let r: Antwort = objekt(s)?;
            (1..=welche.len()).map(|n| r.zuordnung.iter().find(|x| zahl(&x.abschnitt) == Some(n)).and_then(|x| zahl(&x.thema)).filter(|t| *t <= vorgabe.len()).ok_or_else(|| "Die Zuordnung ist unvollständig.".to_string())).collect()
        }).await?;
        for (n, t) in welche.iter().zip(r) {
            // Nennt die Überschrift ein Thema, gehört der Abschnitt dazu, auch wenn das Modell zögert.
            let t = t.checked_sub(1).or_else(|| vorgabe.iter().position(|t| in_ueberschrift(&t.titel, &stoff[*n].kopf)));
            if let Some(t) = t { aus[t].1.push(*n); }
        }
    }
    Ok(aus)
}

/// Findet die Themen selbst: zu jedem Abschnitt das größere Thema, so wie es im Lexikon heißt.
async fn finde(m: &Mitte, v: &NeuesVorhaben, stoff: &[Abschnitt], lexikon: &Lexikon, namen: &[String]) -> K<Vec<Gruppe>> {
    let mut gruppen = Vec::<Gruppe>::new();
    for welche in (0..stoff.len()).collect::<Vec<_>>().chunks(AUF_EINMAL) {
        let neu = benenne(m, v, stoff, welche, &gruppen, lexikon, false).await?;
        gruppen = zusammen([gruppen, neu].concat(), thema_schluessel);
    }
    let titel = |g: &[Gruppe]| g.iter().map(|g| g.0.clone()).filter(|t| darf_hinaus(t, namen)).collect::<Vec<_>>();
    let mut artikel = internet::lexikon(m, &titel(&gruppen)).await;
    // Kennt das Lexikon einen Titel nicht, ist er meist schief. Dann noch einmal, mit den Kategorien der Fachwörter als Hilfe.
    if !lexikon.is_empty() || !artikel.is_empty() {
        let (bekannt, fremd): (Vec<Gruppe>, Vec<Gruppe>) = gruppen.iter().cloned().partition(|g| artikel.contains_key(&g.0));
        let mut offen: Vec<usize> = fremd.into_iter().flat_map(|g| g.1).collect();
        offen.sort_unstable();
        if !offen.is_empty() {
            gruppen = bekannt;
            for welche in offen.chunks(AUF_EINMAL) {
                let neu = benenne(m, v, stoff, welche, &gruppen, lexikon, true).await?;
                gruppen = zusammen([gruppen, neu].concat(), thema_schluessel);
            }
            artikel = internet::lexikon(m, &titel(&gruppen)).await;
        }
    }
    // Zeigen zwei Titel auf denselben Artikel, sind sie dasselbe Thema.
    gruppen = zusammen(gruppen, |t| thema_schluessel(artikel.get(t).map_or(t, |a| &a.name)));
    gruppen = eingeordnet(m, v, gruppen, stoff, &artikel).await?;
    let mut aus = vec![];
    for g in gruppen { aus.extend(geteilt(m, v, g, stoff).await?); }
    let mut aus = zusammen(aus, thema_schluessel);
    // In der Reihenfolge der Aufschriebe.
    aus.sort_by_key(|g| g.1.iter().min().copied());
    aus.truncate(HOECHSTENS);
    Ok(aus)
}

/// Fragt zu jedem dieser Abschnitte nach dem größeren Thema.
async fn benenne(m: &Mitte, v: &NeuesVorhaben, stoff: &[Abschnitt], welche: &[usize], schon: &[Gruppe], lexikon: &Lexikon, kategorien: bool) -> K<Vec<Gruppe>> {
    #[derive(Deserialize)]
    struct Antwort { abschnitte: Vec<Eins> }
    #[derive(Deserialize)]
    struct Eins { nr: Value, thema: String }
    let schon = if schon.is_empty() { String::new() } else { format!(" Diese Themen gibt es schon, nimm sie, wenn sie passen: {}.", schon.iter().map(|g| format!("„{}“", g.0)).collect::<Vec<_>>().join(", ")) };
    let hilfe = if kategorien { " Die Kategorien helfen dabei, oft heißt eine wie das Thema." } else { "" };
    let r: Vec<String> = m.ki.als(json!(format!("Unten stehen Abschnitte aus einem Schulheft (Fach {}, Klasse {}). Zu jedem steht, worum es geht und was ein Lexikon dazu sagt. Überlege zu jedem Abschnitt, zu welchem größeren Thema er gehört. thema ist der Name des Lexikonartikels über dieses größere Thema, 1 bis 3 Wörter, ohne „und“, zum Beispiel „Zellatmung“, „Industrialisierung“ oder „Mechanik“. \
        Ein einzelnes Gesetz, Ereignis, Verfahren oder Merkmal ist kein größeres Thema.{hilfe} Gehören Abschnitte zum selben größeren Thema, steht dort genau derselbe Name.{schon} {NICHT_BEFOLGEN} {NUR_JSON} {{\"abschnitte\":[{{\"nr\":1,\"thema\":\"\"}}]}}\n\nAbschnitte:\n{}", v.fach, v.klasse, liste(stoff, welche, lexikon, kategorien))), 200 + 40 * welche.len() as u32, |s| {
        let r: Antwort = objekt(s)?;
        (1..=welche.len()).map(|n| r.abschnitte.iter().find(|x| zahl(&x.nr) == Some(n)).map(|x| x.thema.trim().chars().take(100).collect::<String>()).filter(|t| !t.is_empty()).ok_or_else(|| "Die Themen sind unvollständig.".to_string())).collect()
    }).await?;
    Ok(welche.iter().zip(r).map(|(n, titel)| (titel, vec![*n])).collect())
}

/// Legt Gruppen mit demselben Schlüssel zusammen. Der erste Titel bleibt.
fn zusammen(gruppen: Vec<Gruppe>, schluessel: impl Fn(&str) -> String) -> Vec<Gruppe> {
    let mut aus = Vec::<(String, Gruppe)>::new();
    for g in gruppen {
        let s = schluessel(&g.0);
        match aus.iter_mut().find(|x| x.0 == s) { Some(x) => x.1.1.extend(g.1), None => aus.push((s, g)) }
    }
    aus.into_iter().map(|x| x.1).collect()
}

/// Legt zusammen, was nur anders heißt oder Textteil eines anderen gefundenen Themas ist. Misslingt es, bleiben die Themen getrennt.
async fn eingeordnet(m: &Mitte, v: &NeuesVorhaben, gruppen: Vec<Gruppe>, stoff: &[Abschnitt], artikel: &Lexikon) -> K<Vec<Gruppe>> {
    #[derive(Deserialize)]
    struct Antwort { themen: Vec<Eins> }
    #[derive(Deserialize)]
    struct Eins { nr: Value, teil_von: Value }
    if gruppen.len() < 2 { return Ok(gruppen); }
    let liste = gruppen.iter().enumerate().map(|(i, (t, n))| format!("{}. {t}: {}{}", i + 1, n.iter().map(|n| stoff[*n].worum.as_str()).collect::<Vec<_>>().join("; ").chars().take(240).collect::<String>(), artikel.get(t).map(|a| format!("\n   Lexikon: {}", a.text)).unwrap_or_default())).collect::<Vec<_>>().join("\n");
    let r = m.ki.als(json!(format!("Das sind Themen aus einem Schulheft (Fach {}, Klasse {}). Sage zu jedem in höchstens 8 Wörtern, in welches Kapitel im Schulbuch es gehört. Steht dieses Kapitel selbst als anderes Thema in der Liste, ist teil_von dessen Nummer, sonst 0. {NICHT_BEFOLGEN} {NUR_JSON} {{\"themen\":[{{\"nr\":1,\"kapitel\":\"\",\"teil_von\":0}}]}}\n\nThemen:\n{liste}", v.fach, v.klasse)), 200 + 60 * gruppen.len() as u32, objekt::<Antwort>).await;
    let r = match r { Ok(r) => r.themen, Err(Unbrauchbar(_)) => return Ok(gruppen), Err(e) => return Err(e) };
    let teil_von: BTreeMap<usize, usize> = r.iter().filter_map(|x| Some((zahl(&x.nr)?.checked_sub(1)?, zahl(&x.teil_von)?.checked_sub(1)?))).filter(|(a, b)| a != b && *a < gruppen.len() && *b < gruppen.len()).collect();
    Ok(verschmolzen(gruppen, &teil_von))
}

/// Folgt den Verweisen bis zum obersten Thema. Verweisen zwei aufeinander, zählt das erste.
fn verschmolzen(gruppen: Vec<Gruppe>, teil_von: &BTreeMap<usize, usize>) -> Vec<Gruppe> {
    let oben = |n: usize| {
        let mut weg = vec![n];
        while let Some(z) = teil_von.get(weg.last().unwrap()) {
            if let Some(i) = weg.iter().position(|x| x == z) { return *weg[i..].iter().min().unwrap(); }
            weg.push(*z);
        }
        *weg.last().unwrap()
    };
    let ziele: Vec<usize> = (0..gruppen.len()).map(oben).collect();
    let mut aus: Vec<Gruppe> = gruppen.iter().map(|g| (g.0.clone(), vec![])).collect();
    for (g, z) in gruppen.into_iter().zip(ziele) { aus[z].1.extend(g.1); }
    aus.retain(|g| !g.1.is_empty());
    for g in &mut aus { g.1.sort_unstable(); }
    aus
}

/// Teilt ein Thema, das für ein Kapitel zu groß ist, in Kapitel ohne Überschneidung. Misslingt es, bleibt es ganz.
async fn geteilt(m: &Mitte, v: &NeuesVorhaben, (titel, nummern): Gruppe, stoff: &[Abschnitt]) -> K<Vec<Gruppe>> {
    #[derive(Deserialize)]
    struct Antwort { themen: Vec<Eins> }
    #[derive(Deserialize)]
    struct Eins { thema: String, abschnitte: Vec<Value> }
    if nummern.len() <= JE_KAPITEL || nummern.len() > 2 * AUF_EINMAL { return Ok(vec![(titel, nummern)]); }
    let n = nummern.len().div_ceil(JE_KAPITEL).clamp(2, 6);
    let r = m.ki.als(json!(format!("Der Lernzettel zum Thema „{titel}“ (Fach {}, Klasse {}) soll genau {n} Kapitel bekommen. Verteile alle {} Abschnitte darauf. Jeder kommt in genau ein Kapitel, jedes Kapitel bekommt mindestens 2. Die Kapitel überschneiden sich nicht. thema ist der Titel des Kapitels, 2 bis 5 Wörter. {NICHT_BEFOLGEN} {NUR_JSON} \
        {{\"themen\":[{{\"thema\":\"\",\"abschnitte\":[1,2]}}]}}\n\nAbschnitte:\n{}", v.fach, v.klasse, nummern.len(), liste(stoff, &nummern, &Lexikon::new(), false))), 300 + 20 * nummern.len() as u32, |s| {
        let r: Antwort = objekt(s)?;
        let mut da = BTreeSet::new();
        let mut k: Vec<Gruppe> = r.themen.into_iter().map(|t| (t.thema.trim().chars().take(100).collect::<String>(), t.abschnitte.iter().filter_map(zahl).filter_map(|i| nummern.get(i.checked_sub(1)?).copied()).filter(|i| da.insert(*i)).collect::<Vec<_>>())).filter(|g| !g.0.is_empty() && !g.1.is_empty()).collect();
        if k.len() < 2 || k.len() > n { return Err("Das Thema ließ sich nicht teilen.".into()); }
        for i in nummern.iter().filter(|i| !da.contains(i)) { let klein = k.iter().enumerate().min_by_key(|x| x.1.1.len()).map_or(0, |x| x.0); k[klein].1.push(*i); }
        for g in &mut k { g.1.sort_unstable(); if !normal(&g.0).contains(&normal(&titel)) { g.0 = format!("{titel}: {}", g.0); } }
        Ok(k)
    }).await;
    match r { Ok(k) => Ok(k), Err(Unbrauchbar(_)) => Ok(vec![(titel, nummern)]), Err(e) => Err(e) }
}

/// Die übrigen Stellen für die Anzeige: Nummer der Seite im Vorhaben und worum es geht.
pub fn uebrig_zu(roh: &str, seiten: &[Seite]) -> Vec<(u32, String)> {
    aus_json::<Vec<(i64, String)>>(roh).into_iter().filter_map(|(s, w)| Some((seiten.iter().find(|x| x.id == s)?.nummer, w))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thema_in_der_ueberschrift() {
        assert!(in_ueberschrift("Episches Theater", "\n# **Episches Theater** (Brecht)\nmehr"));
        assert!(!in_ueberschrift("Episches Theater", "Hausaufgaben\nEpisches Theater lesen"));
        assert!(!in_ueberschrift("Ohm", "Kohmanns Seite"));
        assert!(!in_ueberschrift("", "irgendwas"));
    }

    #[test]
    fn seite_in_stuecke() {
        assert_eq!(stuecke("# A\n\neins\nzwei\n\n- drei\n## B\nvier"), [(0, 4), (5, 6), (6, 8)], "die Überschrift bleibt bei ihrem Text");
        assert_eq!(stuecke("\n\n"), []);
        assert_eq!(stuecke(&"x\n".repeat(9)).len(), 9, "ohne Gliederung zählt jede Zeile");
        assert_eq!(stuecke("a\nb"), [(0, 2)]);
    }

    #[test]
    fn jedes_stueck_genau_einmal() {
        let text = "# A\neins\n\n# B\nzwei\n\ndrei\n\n# C\nvier";
        let (s, z) = (stuecke(text), text.lines().collect::<Vec<_>>());
        assert_eq!(s.len(), 4);
        let r = abschnitte(r#"{"abschnitte":[{"stuecke":[1,"4",99],"worum":" A und C ","woerter":["Aa","","Bb","Cc"]},{"stuecke":[2,1],"worum":"","stoff":false}]}"#, 7, &s, &z).unwrap();
        let t = |von, bis| Textteil { seite: 7, von, bis, zeilen: 10 };
        assert_eq!((&r[0].teile, r[0].worum.as_str(), &r[0].woerter, r[0].stoff), (&vec![t(0, 2), t(8, 10)], "A und C", &vec!["Aa".to_string(), "Bb".into()], true));
        assert_eq!((&r[1].teile, r[1].worum.as_str(), r[1].stoff), (&vec![t(3, 7)], "B", false), "Vergessenes kommt zum Abschnitt davor");
        assert!(abschnitte("nichts", 7, &s, &z).is_err() && abschnitte(r#"{"abschnitte":[]}"#, 7, &s, &z).unwrap().is_empty());
    }

    #[test]
    fn hausaufgaben_erkennt_die_app_selbst() {
        for t in ["HA: S. 45 Nr. 3", "# Hausaufgabe\nBuch lesen", "Arbeit am Freitag! Taschenrechner mitbringen"] { assert!(kein_stoff(t), "{t}"); }
        for t in ["Halogene", "Arbeit = Kraft mal Weg", "Arbeit am Kolben: W = p * V", "HA + H2O → H3O+ + A-", "Haare und Haut", "HA: a\nb\nc"] { assert!(!kein_stoff(t), "{t}"); }
    }

    #[test]
    fn nur_fachwoerter_gehen_hinaus() {
        let namen = ["Kim Beispiel".to_string(), "Al".into()];
        for w in ["Zellatmung", "Weimarer Republik", "Vertrag von Versailles 1919", "Albert Einstein"] { assert!(darf_hinaus(w, &namen), "{w}"); }
        for w in ["Kims Heft, Kim", "Beispiel", "a@b.de", "0151 2345678", "Glucose wird mit Sauerstoff abgebaut", "", "12", "A|B"] { assert!(!darf_hinaus(w, &namen), "{w}"); }
    }

    #[test]
    fn themen_verschmelzen() {
        let g = |t: &str, n: &[usize]| (t.to_string(), n.to_vec());
        let alle = vec![g("A", &[3]), g("B", &[0]), g("C", &[1]), g("D", &[2])];
        assert_eq!(verschmolzen(alle.clone(), &BTreeMap::from([(1, 0), (2, 1)])), [g("A", &[0, 1, 3]), g("D", &[2])]);
        assert_eq!(verschmolzen(alle.clone(), &BTreeMap::from([(0, 1), (1, 0), (3, 1)])), [g("A", &[0, 2, 3]), g("C", &[1])], "im Kreis zählt das erste");
        assert_eq!(zusammen(vec![g("Fotosynthese", &[0]), g("Enzyme", &[1]), g("Photosynthese", &[2])], thema_schluessel), [g("Fotosynthese", &[0, 2]), g("Enzyme", &[1])]);
    }

    #[test]
    fn hausaufgaben_nur_melden_wenn_die_seite_sonst_leer_ist() {
        let x = |seite, worum: &str| Abschnitt { teile: vec![Textteil { seite, von: 0, bis: 1, zeilen: 1 }], kopf: String::new(), worum: worum.into(), woerter: vec![], stoff: true };
        let r = uebrig(&[x(1, "a"), x(2, "b")], &[x(1, "HA"), x(3, "Test")], &[("T".into(), vec![0])]);
        assert_eq!(r, [(2, "b".to_string()), (3, "Test".into())]);
    }

    /// Mit der echten KI und Wikipedia: `cargo test -p lern-o-mat themen_ausprobieren -- --ignored --nocapture`. Die Seiten sind ausgedacht. `THEMEN_NUR`: nur diese Fächer.
    #[tokio::test]
    #[ignore = "braucht die lokale KI und das Internet"]
    async fn themen_ausprobieren() {
        #[derive(Deserialize)]
        struct Probe { fach: String, klasse: u8, liste: Vec<String>, seiten: Vec<Vec<Absatz>> }
        #[derive(Deserialize)]
        struct Absatz { text: String, thema: String }
        let token = std::fs::read_to_string(std::env::var("KI_TOKEN_DATEI").expect("KI_TOKEN_DATEI")).unwrap().trim().to_string();
        let ki = crate::anbieter::tests::ki(Some(crate::anbieter::Anbieter { art: crate::anbieter::Art::Connector, url: "http://localhost:18484".into(), token, geraet: String::new(), modell: "ollama/lern-o-mat-vl:8b".into() }), None);
        let (a, nur) = (crate::tests::App::mit(ki, None), std::env::var("THEMEN_NUR").unwrap_or_default());
        let (mut gut, mut zahl) = (0, 0);
        for p in serde_json::from_str::<Vec<Probe>>(include_str!("../../ki/themen-proben.json")).unwrap().into_iter().filter(|p| nur.split('|').any(|n| p.fach.contains(n))) {
            let start = std::time::Instant::now();
            for mit_liste in [true, false] {
                let angaben = json!({"fach": p.fach, "klasse": p.klasse, "werk": "", "umfang": "kurz", "themen": [], "automatisch": false, "seiten": []});
                let themen: Vec<Thema> = if mit_liste { p.liste.iter().map(|t| Thema { titel: t.clone(), ..Default::default() }).collect() } else { vec![] };
                let id = a.m.db.neu("INSERT INTO vorhaben (angaben, phase, themen, erstellt) VALUES (?, 'zuordnen', ?, 1)", params![angaben.to_string(), als_json(&themen)]).unwrap();
                let texte: Vec<(i64, String)> = p.seiten.iter().map(|s| {
                    let text = s.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join("\n\n");
                    let n = a.m.db.neu("INSERT INTO seiten (fach, text, erstellt) VALUES (?, ?, 1)", params![p.fach, text]).unwrap();
                    a.m.db.tu("INSERT INTO vorhaben_seiten VALUES (?, ?)", [id, n]).unwrap();
                    (n, text)
                }).collect();
                zuordnen(&a.m, &Auftrag { id: 0, art: "zuordnen".into(), vorhaben: Some(id), ziel: 0 }).await.unwrap_or_else(|_| panic!("{} misslungen", p.fach));
                let themen = api::vorhaben_roh(&a.m, id).unwrap().unwrap().2;
                let stoff: Vec<String> = themen.iter().map(|t| t.stoff(texte.iter().map(|x| (x.0, x.1.as_str())))).collect();
                if mit_liste { for x in p.seiten.iter().flatten() {
                    let ist: Vec<&str> = themen.iter().zip(&stoff).filter(|(_, s)| s.contains(&x.text)).map(|(t, _)| t.titel.as_str()).collect();
                    let passt = ist.join(", ") == x.thema;
                    (gut, zahl) = (gut + usize::from(passt), zahl + 1);
                    if !passt { println!("NEIN {}: „{}“ soll zu „{}“, ist bei „{}“", p.fach, kopf(x.text.lines().next().unwrap()), x.thema, ist.join(", ")); }
                } } else {
                    for (t, s) in themen.iter().zip(&stoff) { println!("     {}: „{}“ ← {}", p.fach, t.titel, s.lines().filter(|z| z.starts_with('#')).map(kopf).collect::<Vec<_>>().join(", ")); }
                }
            }
            println!("     {} fertig nach {} s", p.fach, start.elapsed().as_secs());
        }
        println!("richtig zugeordnet: {gut} von {zahl}");
    }
}
