//! Aufgaben aus den Mustern und Bildern eines Lernzettels, ganz ohne KI: Die Daten sind schon geprüft, hier werden sie nur zur Frage gedreht.
//! Dieselbe Darstellung ergibt immer dieselben Aufgaben mit denselben Namen. So findet das Fehlerheft sie wieder.
use crate::aufgaben::{Form, Wuerfel, beschriften, zahl_aus, zuordnung};
use crate::zettel::{Aufgabe, Bildpunkt, Darstellung, GrafikTyp, Inhalt, als_text, normal};
use serde_json::Value;
use std::collections::BTreeSet;

/// Länger wird es auf einer Karte zu eng.
const KARTE: usize = 90;
/// So viele Paare fragt eine Aufgabe höchstens ab.
const PAARE: usize = 5;

fn klar(v: &Value) -> String { als_text(v).replace("**", "").trim().to_string() }
fn feld(v: &Value, f: &str) -> String { klar(&v[f]) }
fn liste<'a>(v: &'a Value, f: &str) -> &'a [Value] { v[f].as_array().map_or(&[], Vec::as_slice) }
fn passt(s: &str) -> bool { !normal(s).is_empty() && s.chars().count() <= KARTE }
fn verschieden(l: &[String]) -> bool { l.iter().map(|x| normal(x)).collect::<BTreeSet<_>>().len() == l.len() }

/// FNV-1a: Anders als der Hash der Standardbibliothek bleibt er über alle Fassungen gleich.
fn fingerabdruck(s: &str) -> u64 { s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)) }

fn fertig(text: &str, stufe: u8, form: Form, loesung: String) -> Option<Aufgabe> {
    let mut a = Aufgabe { text: text.into(), stufe, form, loesung, ..Default::default() };
    a.punkte = a.uebliche_punkte();
    a.brauchbar().then_some(a)
}

/// Zu jedem links genau eines rechts. Verrät eine Seite die andere, fällt das Paar weg.
fn paare(text: &str, stufe: u8, alle: impl IntoIterator<Item = (String, String)>, w: &mut Wuerfel) -> Option<Aufgabe> {
    let mut da = Vec::<(String, String)>::new();
    for (l, r) in alle {
        let (a, b) = (normal(&l), normal(&r));
        if passt(&l) && passt(&r) && !a.contains(&b) && !b.contains(&a) && !da.iter().any(|(x, y)| normal(x) == a || normal(y) == b) { da.push((l, r)); }
    }
    if da.len() < 3 { return None; }
    w.mische(&mut da);
    da.truncate(PAARE);
    let (links, rechts, richtig) = zuordnung(&da, &[]);
    fertig(text, stufe, Form::Zuordnen { links, rechts, richtig }, String::new())
}

/// Jeder Eintrag gehört auf eine der Seiten, zum Beispiel „Mitose“ oder „Meiose“. Jede Seite kommt vor.
fn seiten(text: &str, stufe: u8, alle: Vec<(String, String)>, namen: &[String], w: &mut Wuerfel) -> Option<Aufgabe> {
    let mut da: Vec<(String, String)> = alle.into_iter().filter(|(l, r)| passt(l) && !normal(r).is_empty() && !namen.iter().any(|n| normal(l).contains(&normal(n)))).collect();
    w.mische(&mut da);
    // Reihum, damit nicht alles auf derselben Seite liegt.
    let mut gewaehlt = vec![];
    while gewaehlt.len() < 6 && !da.is_empty() { for n in namen { if let Some(i) = da.iter().position(|x| x.1 == *n) { gewaehlt.push(da.remove(i)); } } if !da.iter().any(|x| namen.contains(&x.1)) { break; } }
    gewaehlt.truncate(6);
    if gewaehlt.len() < 3 || !verschieden(&gewaehlt.iter().map(|x| x.0.clone()).collect::<Vec<_>>()) || !namen.iter().all(|n| gewaehlt.iter().any(|x| x.1 == *n)) { return None; }
    let (links, rechts, richtig) = zuordnung(&gewaehlt, &[]);
    fertig(text, stufe, Form::Zuordnen { links, rechts, richtig }, String::new())
}

fn ordne(text: &str, stufe: u8, schritte: Vec<String>, loesung: String) -> Option<Aufgabe> {
    if !(3..=8).contains(&schritte.len()) || !schritte.iter().all(|s| passt(s)) || !verschieden(&schritte) { return None; }
    fertig(text, stufe, Form::Ordnen { richtig: (0..schritte.len()).collect(), schritte }, loesung)
}

/// Eine richtige Antwort und bis zu drei falsche aus demselben Muster.
fn wahl(text: String, stufe: u8, richtig: &str, falsch: Vec<String>, loesung: String, w: &mut Wuerfel) -> Option<Aufgabe> {
    let mut f = Vec::<String>::new();
    for x in falsch { if passt(&x) && normal(&x) != normal(richtig) && !f.iter().any(|y| normal(y) == normal(&x)) { f.push(x); } }
    if f.len() < 2 || !passt(richtig) { return None; }
    w.mische(&mut f);
    f.truncate(3);
    fertig(&text, stufe, Form::Auswahl { optionen: std::iter::once(richtig.to_string()).chain(f).collect(), richtig: vec![0], mehrere: false }, loesung)
}

fn liste_paare(v: &Value, l: &str, a: &str, b: &str) -> Vec<(String, String)> { liste(v, l).iter().map(|x| (feld(x, a), feld(x, b))).collect() }

/// Was bei einem Pfeil steht: Zu zwei Begriffen ist die passende Verbindung zu wählen.
fn pfeile(v: &Value, w: &mut Wuerfel) -> Vec<Option<Aufgabe>> {
    let alle: Vec<(String, String, String)> = liste(v, "pfeile").iter().map(|p| (feld(p, "von"), feld(p, "zu"), feld(p, "text"))).collect();
    let mut nr: Vec<usize> = (0..alle.len()).collect();
    w.mische(&mut nr);
    nr.into_iter().take(2).map(|i| {
        let (von, zu, text) = &alle[i];
        // Zwischen denselben beiden kann auch ein anderer Pfeil stimmen.
        let andere = alle.iter().filter(|p| (&p.0, &p.1) != (von, zu) && (&p.0, &p.1) != (zu, von)).map(|p| p.2.clone()).collect();
        wahl(format!("Welcher Pfeil passt?\n{von} → … → {zu}"), 2, text, andere, format!("{von} {text} {zu}."), w)
    }).collect()
}

/// Alle Aufgaben zu einer Darstellung. Die Stelle in der Liste gehört zum Namen, deshalb steht für „geht hier nicht“ `None`.
fn alle(d: &Darstellung, w: &mut Wuerfel) -> Vec<Option<Aufgabe>> {
    let v = &d.daten;
    let namen = |l: &str, f: &str| liste(v, l).iter().map(|x| feld(x, f)).collect::<Vec<_>>();
    let art = d.muster.as_str();
    let mut aus = match art {
        "ablauf" => vec![
            ordne("Bringe die Schritte in die richtige Reihenfolge.", 2, namen("schritte", "schritt"), feld(v, "ergebnis")),
            paare("Was passiert bei welchem Schritt?", 2, liste_paare(v, "schritte", "schritt", "was_passiert"), w),
        ],
        "kreislauf" => {
            let s = namen("stationen", "station");
            let i = w.bis(s.len());
            let danach = s.get((i + 1) % s.len().max(1)).cloned().unwrap_or_default();
            vec![
                paare("Was passiert an welcher Station?", 2, liste_paare(v, "stationen", "station", "was_passiert"), w),
                s.get(i).and_then(|hier| wahl(format!("Was kommt im Kreislauf direkt nach „{hier}“?"), 1, &danach, s.iter().filter(|x| *x != hier).cloned().collect(), String::new(), w)),
            ]
        }
        "ursachenkette" => {
            let kette: Vec<String> = std::iter::once(feld(v, "anfang")).chain(namen("glieder", "dann")).collect();
            let i = w.bis(kette.len().saturating_sub(1));
            let weil = liste(v, "glieder").get(i).map(|g| feld(g, "weil")).unwrap_or_default();
            vec![
                ordne("Baue die Kette auf: Was führt wozu?", 2, kette.clone(), feld(v, "satz")),
                kette.get(i + 1).and_then(|dann| wahl(format!("Ergänze die Kette. Was passiert als Nächstes?\n{} → …", kette[i]), 2, dann, kette.iter().enumerate().filter(|(n, _)| *n != i && *n != i + 1).map(|x| x.1.clone()).collect(), weil.clone(), w)),
                paare("Warum passiert das? Ordne den Grund zu.", 3, liste_paare(v, "glieder", "dann", "weil"), w),
            ]
        }
        "wirkungsgefuege" => {
            let mut p: Vec<(String, String)> = liste(v, "pfeile").iter().map(|p| (format!("Je mehr {}, desto … {}", feld(p, "von"), feld(p, "zu")), feld(p, "dann"))).filter(|p| passt(&p.0) && matches!(p.1.as_str(), "mehr" | "weniger")).collect();
            p.dedup_by(|a, b| a.0 == b.0);
            w.mische(&mut p);
            p.truncate(PAARE);
            let beide = ["mehr".to_string(), "weniger".to_string()];
            let (links, richtig): (Vec<_>, Vec<_>) = p.into_iter().map(|(l, r)| (l, usize::from(r == "weniger"))).unzip();
            vec![(links.len() >= 2).then(|| fertig("Mehr oder weniger? Wähle zu jedem Pfeil, was passt.", 2, Form::Zuordnen { links, rechts: beide.to_vec(), richtig }, feld(v, "rueckkopplung"))).flatten()]
        }
        "begriffsnetz" => pfeile(v, w),
        "figurennetz" => { let mut p = pfeile(v, w); p.resize(2, None); p.push(paare("Wer ist das?", 1, liste_paare(v, "figuren", "name", "kurz"), w)); p }
        "zeitstrahl" => vec![
            ordne("Was war zuerst? Ordne die Ereignisse.", 2, namen("ereignisse", "ereignis"), String::new()),
            paare("Wann war das?", 1, liste_paare(v, "ereignisse", "jahr", "ereignis"), w),
            paare("Warum war das wichtig?", 3, liste_paare(v, "ereignisse", "ereignis", "bedeutung"), w),
        ],
        "gegenueberstellung" => {
            let (a, b) = (feld(v, "a"), feld(v, "b"));
            let l = liste(v, "zeilen").iter().filter(|z| normal(&feld(z, "a")) != normal(&feld(z, "b"))).flat_map(|z| [("a", &a), ("b", &b)].map(|(f, n)| (format!("{}: {}", feld(z, "merkmal"), feld(z, f)), n.clone()))).collect();
            vec![seiten(&format!("Wozu gehört es: {a} oder {b}?"), 2, l, &[a.clone(), b.clone()], w)]
        }
        "bau-und-funktion" => vec![
            paare("Wofür ist welcher Teil gut?", 2, liste_paare(v, "teile", "teil", "gut_fuer"), w),
            paare("Welcher Teil ist so gebaut?", 2, liste_paare(v, "teile", "bau", "teil"), w),
        ],
        "bild" => vec![paare("Welche Aufgabe hat welcher Teil?", 2, liste_paare(v, "teile", "teil", "aufgabe"), w)],
        "irrtum" => {
            let (i, r) = (feld(v, "irrtum"), feld(v, "richtig"));
            vec![(!i.is_empty() && !r.is_empty()).then(|| fertig(&format!("Stimmt das?\n{i}"), 2, Form::Auswahl { optionen: vec!["Richtig".into(), "Falsch".into()], richtig: vec![1], mehrere: false }, r)).flatten()]
        }
        "loesungsbeispiel" => {
            let (selbst, ergebnis) = (feld(v, "selbst"), feld(v, "selbst_ergebnis"));
            let rechnen = !selbst.is_empty() && !zahl_aus(&ergebnis).is_empty() && ergebnis.split_whitespace().count() <= 3 && !ergebnis.contains(" und ") && !ergebnis.contains(" oder ");
            vec![
                ordne("In welcher Reihenfolge rechnet man?", 1, namen("schritte", "tun"), String::new()),
                rechnen.then(|| fertig(&selbst, 2, Form::Rechnen { ergebnis, einheit: String::new() }, String::new())).flatten(),
            ]
        }
        "verfahren-waehlen" => vec![paare("Welches Verfahren nimmst du?", 2, liste_paare(v, "faelle", "merkmal", "verfahren"), w)],
        "bild-zur-formel" => vec![paare("Was bedeuten die Zeichen in der Formel?", 1, liste_paare(v, "zeichen", "zeichen", "bedeutung"), w)],
        "urteil" => {
            let l = [("dafuer", "Dafür"), ("dagegen", "Dagegen")].into_iter().flat_map(|(f, n)| namen(f, "grund").into_iter().map(move |g| (g, n.to_string()))).collect();
            vec![seiten(&format!("{}\nSpricht der Grund dafür oder dagegen?", feld(v, "frage")), 2, l, &["Dafür".into(), "Dagegen".into()], w)]
        }
        "raumsteckbrief" => {
            let l = [("natur", "Natur"), ("nutzung", "Nutzung")].into_iter().flat_map(|(f, n)| liste(v, f).iter().map(move |g| (klar(g), n.to_string()))).collect();
            vec![seiten(&format!("{}: Gehört es zur Natur, oder nutzen es die Menschen so?", feld(v, "raum")), 1, l, &["Natur".into(), "Nutzung".into()], w)]
        }
        "wortverbindungen" => vec![paare("Was heißt das auf Deutsch?", 1, liste_paare(v, "woerter", "wort", "deutsch"), w)],
        "zeitenlinie" => vec![paare("Welche Zeitform steht im Satz?", 2, liste_paare(v, "formen", "satz", "zeitform"), w)],
        "satz-entschluesseln" => vec![paare(&format!("{}\nWelche Rolle hat welches Wort?", feld(v, "satz")), 2, liste_paare(v, "teile", "wort", "rolle"), w)],
        "textdeutung" => vec![paare("Was ist was in dieser Deutung?", 2, [("Behauptung", "behauptung"), ("Beleg aus dem Text", "beleg"), ("Wirkung", "wirkung"), ("Deutung", "deutung")].map(|(n, f)| (feld(v, f), n.to_string())), w)],
        "schreibbauplan" => vec![
            ordne(&format!("{}: In welcher Reihenfolge schreibst du?", feld(v, "textart")), 2, namen("bausteine", "baustein"), String::new()),
            paare("Wozu dient welcher Baustein?", 2, liste_paare(v, "bausteine", "baustein", "zweck"), w),
        ],
        "werk-betrachten" => vec![paare("Wie wirkt welches Mittel?", 2, liste_paare(v, "mittel", "mittel", "wirkung"), w)],
        _ => vec![],
    };
    // Netze und Kreisläufe zum Beschriften. Einen Ablauf ordnet man schon.
    aus.push(d.grafik().filter(|g| g.typ != GrafikTyp::Ablauf).and_then(|g| beschriften(&g, w)));
    aus.push(bild(d));
    aus
}

/// Das echte Bild zum Beschriften: Der Admin hat angetippt, wo die Teile sind. Die Namen verlassen den Server nur gemischt als Karten.
fn bild(d: &Darstellung) -> Option<Aufgabe> {
    let b = d.bild.as_ref()?;
    let da: Vec<&Bildpunkt> = b.punkte.iter().filter(|p| passt(&p.name)).take(8).collect();
    if da.len() < 2 { return None; }
    let p: Vec<(String, String)> = da.iter().enumerate().map(|(i, p)| (format!("Nummer {}", i + 1), p.name.trim().to_string())).collect();
    let (links, rechts, richtig) = zuordnung(&p, &[]);
    let punkte = da.into_iter().map(|p| Bildpunkt { name: String::new(), ..p.clone() }).collect();
    // Titel und Hinweis können die Lösung verraten.
    let ohne = crate::zettel::Bildnachweis { punkte, hinweis: String::new(), ..b.clone() };
    Some(Aufgabe { bild: Some(ohne), ..fertig("Beschrifte das Bild: Welcher Begriff gehört zu welcher Nummer?", 2, Form::Zuordnen { links, rechts, richtig }, String::new())? })
}

/// Aufgaben zu einer Darstellung samt ihrem Namen. Der ändert sich, wenn sich die Darstellung ändert.
pub fn aus_muster(d: &Darstellung) -> Vec<(String, Aufgabe)> {
    let punkte = d.bild.as_ref().map(|b| serde_json::to_string(&b.punkte).unwrap_or_default()).unwrap_or_default();
    let kern = fingerabdruck(&format!("{}{}{}{punkte}", d.muster, d.titel, d.daten));
    alle(d, &mut Wuerfel(kern)).into_iter().enumerate().filter_map(|(n, a)| Some((format!("{:010x}{}", kern >> 24, char::from(b'a' + n as u8)), Aufgabe { titel: if d.muster == "bild" { String::new() } else { d.titel.chars().take(80).collect() }, ..a? }))).collect()
}

impl Inhalt {
    /// Alle Aufgaben aus den Darstellungen: Name, Erklärschritt, Aufgabe.
    pub fn musteraufgaben(&self, kapitel: i64) -> Vec<(String, u32, Aufgabe)> {
        let mut da = BTreeSet::new();
        self.muster.iter().flat_map(|d| aus_muster(d).into_iter().map(|(n, a)| (format!("m{kapitel}-{n}"), d.schritt as u32, a))).filter(|x| da.insert(x.0.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aufgaben::AufgabenArt;
    use serde_json::json;

    fn beispiele() -> Vec<Darstellung> {
        let k: Value = serde_json::from_str(include_str!("../../ki/muster.json")).unwrap();
        k["muster"].as_array().unwrap().iter().map(|m| Darstellung { muster: klar(&m["id"]), titel: "T".into(), daten: m["beispiel"].clone(), ..Default::default() }).collect()
    }

    #[test]
    fn jede_aufgabe_ist_loesbar_und_bleibt_gleich() {
        let mut mit = vec![];
        for d in beispiele() {
            let a = aus_muster(&d);
            assert_eq!(a, aus_muster(&d), "{}", d.muster);
            if !a.is_empty() { mit.push(d.muster.clone()); }
            for (name, mut x) in a {
                assert!(x.brauchbar(), "{name} {x:?}");
                x.mische(&mut Wuerfel(5));
                let richtig = match &x.form { Form::Auswahl { richtig, .. } | Form::Zuordnen { richtig, .. } | Form::Ordnen { richtig, .. } => json!(richtig).to_string(), Form::Rechnen { ergebnis, .. } => ergebnis.clone(), f => panic!("{f:?}") };
                assert!(x.pruefe(&richtig, false).unwrap().stimmt(), "{} {x:?}", d.muster);
                assert!(!x.text.contains("„“") && !x.text.contains("  "), "{}", x.text);
            }
        }
        for m in ["ablauf", "ursachenkette", "wirkungsgefuege", "begriffsnetz", "kreislauf", "zeitstrahl", "gegenueberstellung", "bau-und-funktion", "irrtum", "loesungsbeispiel", "figurennetz", "wortverbindungen", "satz-entschluesseln", "schreibbauplan", "textdeutung", "raumsteckbrief"] { assert!(mit.contains(&m.to_string()), "{m}: {mit:?}"); }
        for m in ["erklaerung", "abrufkarten", "quelle", "drei-ebenen"] { assert!(!mit.contains(&m.to_string()), "{m}"); }
    }

    #[test]
    fn kette_und_pfeil_fragen_nach_dem_richtigen() {
        let k = beispiele().into_iter().find(|d| d.muster == "ursachenkette").unwrap();
        let a = aus_muster(&k);
        let (_, w) = a.iter().find(|x| x.1.art() == AufgabenArt::Auswahl).unwrap();
        let vorher = w.text.lines().nth(1).unwrap().trim_end_matches(" → …").to_string();
        let kette: Vec<String> = std::iter::once(feld(&k.daten, "anfang")).chain(liste(&k.daten, "glieder").iter().map(|g| feld(g, "dann"))).collect();
        assert_eq!(w.loesungstext(), kette[kette.iter().position(|x| *x == vorher).unwrap() + 1]);
        // Steht zwischen denselben beiden noch ein Pfeil, ist er keine falsche Antwort.
        let d = Darstellung { muster: "begriffsnetz".into(), daten: json!({"begriffe": ["A", "B", "C"], "pfeile": [{"von": "A", "zu": "B", "text": "wählt"}, {"von": "B", "zu": "A", "text": "prüft"}, {"von": "B", "zu": "C", "text": "ernennt"}, {"von": "C", "zu": "A", "text": "berät"}]}), ..Default::default() };
        for (_, a) in aus_muster(&d) { if let Form::Auswahl { optionen, .. } = &a.form && a.text.contains("A → … → B") { assert!(!optionen.contains(&"prüft".to_string())); } }
    }

    #[test]
    fn bild_beschriften_verraet_nichts() {
        let p = |n: &str, x| Bildpunkt { name: n.into(), x, y: 10.0, b: 8.0, h: 4.0 };
        let d = Darstellung { muster: "bild".into(), titel: "Herz".into(), bild: Some(crate::zettel::Bildnachweis { id: 3, hinweis: "1 Aorta".into(), punkte: vec![p("Aorta", 10.0), p("linker Vorhof", 40.0)], ..Default::default() }), ..Default::default() };
        let a = aus_muster(&d);
        let [(name, a)] = &a[..] else { panic!("{a:?}") };
        assert_eq!((a.art(), a.bild.as_ref().unwrap().punkte.len()), (AufgabenArt::Beschriften, 2));
        assert!(!serde_json::to_string(&a.bild).unwrap().contains("Aorta"));
        let mut e = d.clone();
        e.bild.as_mut().unwrap().punkte[0].x = 11.0;
        assert_ne!(aus_muster(&e)[0].0, *name, "andere Stelle, andere Aufgabe");
        e.bild.as_mut().unwrap().punkte.pop();
        assert!(aus_muster(&e).is_empty(), "ein Punkt ist zu wenig");
    }
}
