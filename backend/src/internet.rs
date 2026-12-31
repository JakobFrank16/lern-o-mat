//! Wikipedia: Namen zu einer Lektüre und Notbehelf, wenn es keine geprüfte Fachquelle gibt (siehe `quellen.rs`). Ins Internet gehen nur Suchbegriffe zum Thema und einzelne Fachwörter, nie Aufschriebe.
use crate::Mitte;
use crate::anbieter::KiFehler::{self, *};
use crate::db::{als_json, aus_json};
use crate::quellen::{merke, puffer};
use gemeinsam::Quelle;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

const WIKI: &str = "https://de.wikipedia.org/w/api.php";
/// So viel Text je Thema: Es bleibt Platz für Aufschriebe, Auftrag und Antwort.
pub const HOECHSTENS: usize = 14_000;

/// Fragt Wikipedia, mit Pausen, wenn es zu viel wird.
pub async fn wiki(m: &Mitte, was: &[(&str, &str)]) -> Result<Value, KiFehler> { frage(m, was, &[2, 8, 20, 0]).await }

async fn frage(m: &Mitte, was: &[(&str, &str)], pausen: &[u64]) -> Result<Value, KiFehler> {
    let adresse = m.netz.ziel(&reqwest::Url::parse(WIKI).expect("feste Adresse"));
    for &pause in pausen {
        let r = m.ki.client.get(&adresse).header("User-Agent", "wiki-abfrage/1.0").timeout(Duration::from_secs(15))
            .query(&[("action", "query"), ("format", "json"), ("formatversion", "2")]).query(was).send().await;
        if let Ok(r) = r && r.status().is_success() && let Ok(v) = r.json::<Value>().await && v["error"].is_null() { return Ok(v); }
        if pause > 0 { tokio::time::sleep(Duration::from_secs(pause)).await; }
    }
    Err(Unbrauchbar("Wikipedia ist gerade nicht erreichbar. Versuche es später noch einmal.".into()))
}

/// Titel und Anfang der besten Treffer.
pub async fn suche(m: &Mitte, begriff: &str) -> Result<Vec<(String, String)>, KiFehler> {
    let v = wiki(m, &[("list", "search"), ("srlimit", "4"), ("srsearch", begriff)]).await?;
    Ok(v["query"]["search"].as_array().into_iter().flatten().filter_map(|t| Some((t["title"].as_str()?.to_string(), ohne_tags(t["snippet"].as_str()?)))).collect())
}

pub async fn artikel(m: &Mitte, titel: &str) -> Result<Vec<Abschnitt>, KiFehler> {
    let v = wiki(m, &[("prop", "extracts"), ("explaintext", "1"), ("redirects", "1"), ("titles", titel)]).await?;
    Ok(abschnitte(v["query"]["pages"][0]["extract"].as_str().unwrap_or_default()))
}

/// So viele Begriffe nimmt Wikipedia mit Text in einer Anfrage.
const JE_ANFRAGE: usize = 20;

/// Was das Lexikon zu einem Begriff weiß: Name des Artikels, seine ersten Sätze und die Kategorien, in denen er steht.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Eintrag { pub name: String, pub text: String, pub kategorien: Vec<String> }

/// Schlägt Begriffe auf einmal nach. Was es nicht gibt, fehlt.
/// Nur eine Hilfe: Ist Wikipedia nicht erreichbar, geht es ohne weiter.
pub async fn lexikon(m: &Mitte, begriffe: &[String]) -> BTreeMap<String, Eintrag> {
    let mut aus = BTreeMap::new();
    let mut offen = Vec::<&str>::new();
    for b in begriffe.iter().map(|b| b.trim()).filter(|b| !b.is_empty() && !b.contains('|')) {
        match puffer(&m.db, &format!("lexikon:{b}")) {
            Some(s) => if let Some(t) = aus_json::<Option<Eintrag>>(&s) { aus.insert(b.to_string(), t); },
            None => if !offen.contains(&b) { offen.push(b); },
        }
    }
    for teil in offen.chunks(JE_ANFRAGE) {
        let Ok(v) = frage(m, &[("prop", "extracts|pageprops|categories"), ("ppprop", "disambiguation"), ("clshow", "!hidden"), ("cllimit", "500"), ("exintro", "1"), ("explaintext", "1"), ("exsentences", "2"), ("exlimit", "20"), ("redirects", "1"), ("titles", &teil.join("|"))], &[2, 0]).await else { break };
        for (b, t) in teil.iter().zip(artikel_zu(&v, teil)) {
            merke(&m.db, &format!("lexikon:{b}"), &als_json(&t));
            if let Some(t) = t { aus.insert(b.to_string(), t); }
        }
    }
    aus
}

/// Der Artikel zu jedem Begriff, auch über Weiterleitungen. Führt eine nur zu einem Abschnitt, meint der Begriff etwas Kleineres: Dann behält er seinen eigenen Namen.
fn artikel_zu(v: &Value, begriffe: &[&str]) -> Vec<Option<Eintrag>> {
    let q = &v["query"];
    let schritt = |art: &str, von: &str| q[art].as_array().into_iter().flatten().find(|x| x["from"] == von).map(|x| (x["to"].as_str().unwrap_or_default().to_string(), !x["tofragment"].is_null()));
    begriffe.iter().map(|b| {
        let (mut ziel, mut abschnitt) = (b.to_string(), false);
        for art in ["normalized", "redirects", "redirects"] { if let Some((z, a)) = schritt(art, &ziel) { ziel = z; abschnitt |= a; } }
        let seite = q["pages"].as_array()?.iter().find(|p| p["title"] == ziel.as_str() && p["pageprops"].is_null())?;
        let text: String = seite["extract"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(220).collect();
        let kategorien = seite["categories"].as_array().into_iter().flatten().filter_map(|k| Some(k["title"].as_str()?.split_once(':')?.1.to_string())).take(5).collect();
        (!text.is_empty()).then(|| Eintrag { name: if abschnitt { b.to_string() } else { ziel }, text, kategorien })
    }).collect()
}

pub fn quelle(titel: &str) -> Quelle {
    let mut u = reqwest::Url::parse("https://de.wikipedia.org/wiki/").expect("feste Adresse");
    u.path_segments_mut().expect("feste Adresse").pop_if_empty().push(&titel.replace(' ', "_"));
    Quelle { titel: titel.into(), url: u.into(), abgerufen: crate::db::heute().format("%d.%m.%Y").to_string(), ..Default::default() }
}

pub fn ohne_tags(s: &str) -> String {
    let mut drin = false;
    s.chars().filter(|c| { match c { '<' => drin = true, '>' if drin => { drin = false; return false; } _ => {} } !drin }).collect::<String>().replace("&quot;", "\"").replace("&amp;", "&")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Abschnitt { pub titel: String, pub text: String }

/// Teilt an den Überschriften; die Einleitung hat keinen Titel. Verzeichnisse fallen weg.
fn abschnitte(text: &str) -> Vec<Abschnitt> {
    let mut aus = vec![Abschnitt { titel: String::new(), text: String::new() }];
    let mut haupt = String::new();
    for z in text.lines() {
        if let Some(t) = z.strip_prefix("==").and_then(|z| z.strip_suffix("==")) {
            let name = t.trim_matches(['=', ' ']).to_string();
            let titel = if t.starts_with('=') { format!("{haupt}: {name}") } else { haupt = name.clone(); name };
            aus.push(Abschnitt { titel, text: String::new() });
        } else if !z.trim().is_empty() {
            let a = aus.last_mut().expect("nie leer");
            a.text.push_str(z.trim());
            a.text.push('\n');
        }
    }
    aus.retain(|a| a.text.len() > 40 && !["Literatur", "Weblinks", "Einzelnachweise", "Siehe auch", "Anmerkungen", "Belege", "Quellen"].iter().any(|w| a.titel == *w || a.titel.starts_with(&format!("{w}:"))));
    aus
}

/// Kürzt am Zeilenende, damit kein halber Satz stehen bleibt.
pub fn kuerze(s: &str, hoechstens: usize) -> String {
    let mut aus = String::new();
    for z in s.split_inclusive('\n') {
        if aus.len() + z.len() > hoechstens { break; }
        aus.push_str(z);
    }
    if aus.is_empty() { s.chars().take(hoechstens).collect() } else { aus }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begriffe_finden_ihren_artikel() {
        let v = serde_json::json!({"query": {"normalized": [{"from": "photosynthese", "to": "Photosynthese"}],
            "redirects": [{"from": "Fotosynthese", "to": "Photosynthese"}, {"from": "Lichtreaktion", "to": "Photosynthese", "tofragment": "Lichtreaktion"}],
            "pages": [{"title": "Photosynthese", "extract": "Ein  Vorgang\nin Pflanzen.", "categories": [{"title": "Kategorie:Stoffwechsel"}]}, {"title": "Hemmung", "extract": "Hemmung steht für:", "pageprops": {"disambiguation": ""}}, {"title": "Gibt es nicht", "missing": true}]}});
        let da = |n: &str| Some(Eintrag { name: n.into(), text: "Ein Vorgang in Pflanzen.".into(), kategorien: vec!["Stoffwechsel".into()] });
        assert_eq!(artikel_zu(&v, &["photosynthese", "Fotosynthese", "Lichtreaktion", "Hemmung", "Gibt es nicht"]), [da("Photosynthese"), da("Photosynthese"), da("Lichtreaktion"), None, None]);
    }

    #[test]
    fn artikel_wird_geteilt() {
        let lang = "Ein Satz, der lang genug ist, damit er zählt.";
        let a = abschnitte(&format!("{lang}\n\n== Merkmale ==\n{lang}\n\n=== Sprache ===\n{lang}\n== Leer ==\n== Literatur ==\n{lang}\n=== Mehr ===\n{lang}"));
        assert_eq!(a.iter().map(|a| a.titel.as_str()).collect::<Vec<_>>(), ["", "Merkmale", "Merkmale: Sprache"]);
        assert_eq!(kuerze("eins\nzwei\ndrei", 10), "eins\nzwei\n");
        assert_eq!(kuerze("überlang", 3), "übe");
        assert_eq!(ohne_tags("a <span class=\"x\">b</span> 3 &amp; c"), "a b 3 & c");
        assert_eq!(quelle("Goethe/Faust? I").url, "https://de.wikipedia.org/wiki/Goethe%2FFaust%3F_I");
    }
}
