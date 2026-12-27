//! Ein Durchgang durch eine Station des Lernpfads: erklären, gleich üben, am Ende die Fehler noch einmal. Rechnet ohne KI.
//! Server und App benutzen dieselbe Auswertung: Die App zeigt sofort, ob es stimmt, der Server hält es fest.
use crate::aufgaben::{AufgabenArt, Form, Geprueft, Wuerfel, aus_frage};
use crate::lernpfad::{self, FrageRef, Schritt, SchrittRef};
use crate::zettel::{Aufgabe, Inhalt, normal, stichwort};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Eine Aufgabe im Durchgang. `schluessel`: woher sie kommt, bei Fragen und Vorrat wie im Quiz.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Uebung {
    pub aufgabe: Aufgabe,
    pub schluessel: String,
    pub frage: Option<FrageRef>,
    /// Aus einer früheren Einheit.
    pub alt: bool,
    /// Fremdsprachen: Da zählt jeder Buchstabe.
    pub streng: bool,
}

/// Ein Stück auf dem Weg: Ohne Übung wird der Schritt erklärt, sonst wird er geübt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stueck {
    pub schritt: Option<SchrittRef>,
    pub uebung: Option<Uebung>,
    /// Stimmte der erste Versuch?
    #[serde(default)]
    pub erst: Option<bool>,
    #[serde(default)]
    pub geschafft: bool,
}

/// XP für ein verstandenes Konzept oder einen verbesserten Fehler, und für eine Aufgabe auf Anhieb.
const XP_KLEIN: u32 = 5;
const XP_RICHTIG: u32 = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Durchgang { pub stuecke: Vec<Stueck>, pub sekunden: u32 }

impl Durchgang {
    /// Was als Nächstes neu kommt. Ist alles einmal dran gewesen, bleiben nur die Fehler.
    pub fn naechstes(&self) -> Option<usize> { self.stuecke.iter().position(|s| !s.geschafft && s.erst.is_none()) }
    pub fn fehler(&self) -> Vec<usize> { self.stuecke.iter().enumerate().filter(|(_, s)| s.erst == Some(false) && !s.geschafft).map(|x| x.0).collect() }
    /// Der nächste Fehler nach diesem, reihum.
    pub fn naechster_fehler(&self, nach: Option<usize>) -> Option<usize> { let f = self.fehler(); f.iter().copied().find(|x| nach.is_some_and(|n| *x > n)).or(f.first().copied()) }
    /// So viel ist schon dran gewesen.
    /// So viele Stücke sitzen schon, Fehler zählen erst, wenn sie verbessert sind.
    pub fn geschafft(&self) -> u32 { self.stuecke.iter().filter(|s| s.geschafft).count() as u32 }
    pub fn erledigt(&self) -> u32 { self.stuecke.iter().filter(|s| s.geschafft || s.erst.is_some()).count() as u32 }
    pub fn aufgaben(&self) -> u32 { self.stuecke.iter().filter(|s| s.uebung.is_some()).count() as u32 }
    pub fn richtig(&self) -> u32 { self.stuecke.iter().filter(|s| s.erst == Some(true)).count() as u32 }
    /// Auf Anhieb richtig, in Prozent. Ohne Aufgaben volle Punkte.
    pub fn punkte(&self) -> u8 { if self.aufgaben() == 0 { 100 } else { (100 * self.richtig() / self.aufgaben()) as u8 } }
    pub fn xp(&self) -> u32 { self.stuecke.iter().map(|s| match (s.erst, s.geschafft) { (Some(true), _) => XP_RICHTIG, (_, true) => XP_KLEIN, _ => 0 }).sum() }

    /// Sterne für den Durchgang, 0 heißt: noch nicht geschafft. Wer alle Fehler verbessert, hat es immer geschafft;
    /// wer sie überspringt, nur mit zwei Dritteln auf Anhieb.
    pub fn sterne(&self) -> u8 {
        if self.naechstes().is_some() { return 0; }
        let s = lernpfad::sterne(self.richtig(), self.aufgaben());
        if self.fehler().is_empty() { s.max(1) } else { s }
    }

    /// Diese Schritte sind erklärt, und jede Aufgabe dazu war schon einmal dran.
    pub fn gelernt(&self) -> Vec<SchrittRef> {
        let alle: BTreeSet<SchrittRef> = self.stuecke.iter().filter_map(|s| s.schritt).collect();
        alle.into_iter().filter(|r| self.stuecke.iter().filter(|s| s.schritt == Some(*r)).all(|s| s.geschafft || s.erst.is_some())).collect()
    }
    /// Diese Schritte werden hier erklärt.
    pub fn schritte(&self) -> Vec<SchrittRef> { self.stuecke.iter().filter(|s| s.uebung.is_none()).filter_map(|s| s.schritt).collect() }

    /// Trägt eine Antwort ein. Ein Konzept ist mit jeder Antwort verstanden. None: Die Stelle gibt es nicht.
    pub fn antworte(&mut self, stelle: usize, antwort: &str) -> Option<Geprueft> {
        let s = self.stuecke.get_mut(stelle)?;
        let g = match &s.uebung { Some(u) => u.pruefe(antwort), None => Geprueft { anteil: 1.0, teile: vec![] } };
        let gut = g.stimmt();
        if s.uebung.is_some() { s.erst.get_or_insert(gut); }
        s.geschafft |= gut;
        Some(g)
    }
}

impl Uebung {
    /// Selbst Geschriebenes vergleicht die Person mit der Lösung. Die Antwort ist dann je Gedanke „steht da“ oder nicht; ihr Text bleibt auf dem Gerät.
    pub fn pruefe(&self, antwort: &str) -> Geprueft {
        if self.aufgabe.form != Form::Frei { return self.aufgabe.pruefe(antwort, self.streng).unwrap_or_default(); }
        let teile: Vec<bool> = serde_json::from_str(antwort).ok().filter(|l: &Vec<bool>| l.len() == self.gedanken().len()).unwrap_or_default();
        Geprueft { anteil: teile.iter().filter(|x| **x).count() as f64 / teile.len().max(1) as f64, teile }
    }
    /// Was in eine selbst geschriebene Antwort gehört.
    pub fn gedanken(&self) -> Vec<String> { if self.aufgabe.erwartung.is_empty() { vec![self.aufgabe.loesung.clone()] } else { self.aufgabe.erwartung.clone() } }
}

/// So viele freie Aufgaben aus dem Vorrat kommen in einem Durchgang zu den Übungen dazu.
pub const FREIE: usize = 2;
/// So viele Aufgaben aus den Darstellungen und Bildern kommen zusätzlich dazu. Sie ersetzen keine andere.
pub const AUS_MUSTERN: usize = 3;
/// So viele Fragen kommen höchstens zusätzlich „aus dem Kopf“. Sie ersetzen keine andere Aufgabe.
pub const AUS_DEM_KOPF: usize = 3;

/// Macht aus einer Frage zum Ankreuzen eine zum Selbstantworten: erst aus dem Kopf, dann vergleichen. Das prägt sich besser ein als Wiedererkennen.
/// None: Ohne die Antworten zur Auswahl ergibt die Frage keinen Sinn.
pub fn aus_dem_kopf(a: &Aufgabe) -> Option<Aufgabe> {
    let Form::Auswahl { optionen, richtig, mehrere: false } = &a.form else { return None };
    let (frage, antwort) = (a.text.to_lowercase(), optionen.get(*richtig.first()?)?);
    const BRAUCHT_AUSWAHL: [&str; 22] = ["folgend", "aussage", "welche antwort", "welches beispiel", "welcher satz", "welchen satz", "stimmt", "trifft", "richtig", "falsch", "korrekt", "korrekte", "gehört nicht", "gehören nicht", "passt", "was davon", "welche davon", "welches davon", "welcher davon", "am besten", "ausgenommen", "hiervon"];
    let nein = a.art() == AufgabenArt::Wahr || !frage.trim_end().ends_with('?') || BRAUCHT_AUSWAHL.iter().any(|w| frage.contains(w)) || frage.split(|c: char| !c.is_alphabetic()).any(|w| matches!(w, "nicht" | "kein" | "keine" | "keinen"));
    if nein || antwort.chars().count() > 160 || normal(antwort).is_empty() { return None; }
    Some(Aufgabe { form: Form::Frei, loesung: antwort.clone(), erwartung: vec![], ..a.clone() })
}

/// Dieselbe Frage noch einmal, aber ohne Auswahl.
fn ohne_auswahl(u: &Uebung) -> Option<Uebung> { u.frage?; Some(Uebung { aufgabe: aus_dem_kopf(&u.aufgabe)?, ..u.clone() }) }

// ── Zusammenstellen ───────────────────────────────────────────────────────

/// Was ein Kapitel zum Durchgang beiträgt. `vorrat`: fertige Aufgaben aus dem Quiz.
pub struct Kapitelstoff<'a> { pub id: i64, pub inhalt: &'a Inhalt, pub streng: bool, pub vorrat: Vec<(i64, Aufgabe)> }

/// Baut den Durchgang: jeden Schritt erklären und gleich üben, danach `alte` Fragen. Ohne Schritte gibt es nur Fragen.
/// `stufe`: höchste Stufe, die zur Zielnote gehört.
pub fn baue(schritte: &[Schritt], alte: &[FrageRef], stoff: &[Kapitelstoff], stufe: u8, w: &mut Wuerfel) -> Vec<Stueck> {
    let von = |id: i64| stoff.iter().find(|k| k.id == id);
    let frage = |f: &FrageRef, alt: bool, w: &mut Wuerfel| -> Option<Uebung> {
        let k = von(f.zettel)?;
        let mut aufgabe = aus_frage(k.inhalt.fragen.iter().find(|x| x.id == f.frage)?);
        aufgabe.kapitel = k.id;
        aufgabe.mische(w);
        aufgabe.brauchbar().then(|| Uebung { aufgabe, schluessel: format!("f{}-{}", f.zettel, f.frage), frage: Some(*f), alt, streng: k.streng })
    };
    let mut je: Vec<Vec<Uebung>> = vec![];
    let mut frei: Vec<Option<Uebung>> = vec![];
    for (i, s) in schritte.iter().enumerate() {
        let Some(k) = von(s.schritt.zettel) else { je.push(vec![]); frei.push(None); continue };
        let letzter = !schritte[i + 1..].iter().any(|x| x.schritt.zettel == k.id);
        let hier: Vec<u32> = schritte.iter().filter(|x| x.schritt.zettel == k.id).map(|x| x.schritt.schritt).collect();
        let mut fragen: Vec<Uebung> = s.fragen.iter().filter_map(|f| frage(f, false, w)).collect();
        let andere = andere_aufgaben(k, s.schritt.schritt, &hier, letzter, stufe, w);
        // Im Wechsel, damit es nicht zweimal dasselbe ist: erst eine Frage, dann etwas anderes.
        let mut gemischt = vec![];
        let mut dazu = andere.into_iter();
        for f in fragen.drain(..) { gemischt.push(f); gemischt.extend(dazu.next()); }
        gemischt.extend(dazu);
        je.push(gemischt);
        frei.push(freie(k, s.schritt.schritt, &hier, letzter, stufe, w));
    }
    // Reihum aus jedem Schritt, damit keiner leer ausgeht.
    let stellen: Vec<Vec<(usize, usize)>> = je.iter().enumerate().map(|(s, l)| (0..l.len()).map(|i| (s, i)).collect()).collect();
    let dabei: BTreeSet<(usize, usize)> = lernpfad::reihum(&stellen.iter().map(|l| &l[..]).collect::<Vec<_>>(), lernpfad::UEBUNGEN).into_iter().collect();
    let neu = |schritt, uebung| Stueck { schritt, uebung, erst: None, geschafft: false };
    let mut aus = vec![];
    let mut freie_da = 0;
    let muster = aus_darstellungen(schritte, stoff, stufe, w);
    let mut kopf: Vec<(usize, Stueck)> = vec![];
    for (s, ((schritt, l), frei)) in schritte.iter().zip(je).zip(frei).enumerate() {
        aus.push(neu(Some(schritt.schritt), None));
        let (mut hier, mut uebrig) = (vec![], vec![]);
        for (i, u) in l.into_iter().enumerate() { if dabei.contains(&(s, i)) { hier.push(u) } else { uebrig.push(u) } }
        // Am liebsten eine Frage, die sonst nicht drankäme, sonst eine schon geübte noch einmal ohne Auswahl.
        if let Some(u) = uebrig.iter().chain(&hier).find_map(ohne_auswahl) { kopf.push((s, neu(Some(schritt.schritt), Some(u)))); }
        if freie_da < FREIE && let Some(u) = frei { hier.push(u); freie_da += 1; }
        hier.extend(muster.iter().filter(|m| m.0 == s).map(|m| m.1.clone()));
        aus.extend(hier.into_iter().map(|u| neu(Some(schritt.schritt), Some(u))));
    }
    let mut zurueck: Vec<Uebung> = alte.iter().filter_map(|f| frage(f, !schritte.is_empty(), w)).collect();
    // Beim Wiederholen kommt auf je drei Fragen eine zusätzlich aus dem Kopf, die frühesten zuerst, damit etwas dazwischenliegt.
    if schritte.is_empty() {
        w.mische(&mut zurueck);
        let noch_einmal: Vec<Uebung> = zurueck.iter().filter_map(ohne_auswahl).take((zurueck.len() / 3).min(AUS_DEM_KOPF)).collect();
        zurueck.extend(noch_einmal);
    }
    aus.extend(zurueck.into_iter().map(|u| neu(None, Some(u))));
    // Ganz am Schluss, auch nach den alten Fragen: Mit etwas Abstand zeigt sich, was hängen geblieben ist.
    // Was eben erst dran war, wäre nur abgeschrieben.
    kopf.retain(|(_, k)| !aus.iter().rev().take(2).any(|s: &Stueck| s.uebung.as_ref().map(|u| &u.schluessel) == k.uebung.as_ref().map(|u| &u.schluessel)));
    w.mische(&mut kopf);
    kopf.truncate(AUS_DEM_KOPF);
    kopf.sort_by_key(|k| k.0);
    aus.extend(kopf.into_iter().map(|k| k.1));
    aus
}

/// Aufgaben aus den Mustern und Bildern, jede beim Schritt, bei dem die Darstellung gerade erklärt wurde. Reihum, damit nicht alle aus derselben kommen.
fn aus_darstellungen(schritte: &[Schritt], stoff: &[Kapitelstoff], stufe: u8, w: &mut Wuerfel) -> Vec<(usize, Uebung)> {
    let je: Vec<Vec<(usize, Uebung)>> = schritte.iter().enumerate().map(|(s, x)| {
        let Some(k) = stoff.iter().find(|k| k.id == x.schritt.zettel) else { return vec![] };
        let mut da: Vec<_> = k.inhalt.musteraufgaben(k.id).into_iter().filter(|(_, n, a)| *n == x.schritt.schritt && a.stufe <= stufe).map(|(schluessel, _, mut aufgabe)| {
            aufgabe.kapitel = k.id;
            aufgabe.mische(w);
            (s, Uebung { aufgabe, schluessel, frage: None, alt: false, streng: k.streng })
        }).collect();
        w.mische(&mut da);
        // Das echte Bild zuerst, dafür hat der Admin die Stellen angetippt.
        da.sort_by_key(|x| x.1.aufgabe.bild.is_none());
        da
    }).collect();
    let stellen: Vec<Vec<(usize, usize)>> = je.iter().enumerate().map(|(s, l)| (0..l.len()).map(|i| (s, i)).collect()).collect();
    let mut wahl = lernpfad::reihum(&stellen.iter().map(|l| &l[..]).collect::<Vec<_>>(), AUS_MUSTERN);
    wahl.truncate(AUS_MUSTERN);
    wahl.sort_unstable();
    wahl.into_iter().map(|(s, i)| je[s][i].clone()).collect()
}

/// Gehört eine Aufgabe aus dem Vorrat zu diesem Schritt? Passt sie zu keinem genau, dann erst, wenn das ganze Kapitel erklärt ist.
fn gehoert_zu(i: &Inhalt, a: &Aufgabe, schritt: u32, hier: &[u32], letzter: bool) -> bool {
    match i.schritt_zu(&a.als_text()) { Some(s) => s == schritt, None => letzter && hier.len() >= i.erklaerschritte.len() }
}

/// Eine freie Aufgabe aus dem Vorrat, bei der die Person selbst schreibt und dann vergleicht.
fn freie(k: &Kapitelstoff, schritt: u32, hier: &[u32], letzter: bool, stufe: u8, w: &mut Wuerfel) -> Option<Uebung> {
    let da: Vec<&(i64, Aufgabe)> = k.vorrat.iter().filter(|(_, a)| a.form == Form::Frei && a.stufe <= stufe && !a.teil && a.brauchbar() && !(a.erwartung.is_empty() && a.loesung.trim().is_empty()) && gehoert_zu(k.inhalt, a, schritt, hier, letzter)).collect();
    let (id, a) = da.get(w.bis(da.len()))?;
    let mut aufgabe = a.clone();
    aufgabe.kapitel = k.id;
    if aufgabe.punkte == 0 { aufgabe.punkte = aufgabe.uebliche_punkte(); }
    Some(Uebung { aufgabe, schluessel: format!("v{id}"), frage: None, alt: false, streng: k.streng })
}

/// Alles außer den Fragen zu einem Schritt: Paare finden, Aufgaben aus dem Vorrat, Lücken.
fn andere_aufgaben(k: &Kapitelstoff, schritt: u32, hier: &[u32], letzter: bool, stufe: u8, w: &mut Wuerfel) -> Vec<Uebung> {
    let i = k.inhalt;
    let mut aus = vec![];
    let mut dazu = |mut aufgabe: Aufgabe, schluessel: String, w: &mut Wuerfel| {
        aufgabe.kapitel = k.id;
        if aufgabe.punkte == 0 { aufgabe.punkte = aufgabe.uebliche_punkte(); }
        aufgabe.mische(w);
        if aufgabe.brauchbar() { aus.push(Uebung { aufgabe, schluessel, frage: None, alt: false, streng: k.streng }); }
    };
    if letzter && let Some(a) = paare(i, hier, w) { dazu(a, format!("p{}", k.id), w); }
    let mut vorrat: Vec<&(i64, Aufgabe)> = k.vorrat.iter().filter(|(_, a)| !matches!(a.art(), AufgabenArt::Frei | AufgabenArt::Auswahl) && a.stufe <= stufe && !a.teil).filter(|(_, a)| gehoert_zu(i, a, schritt, hier, letzter)).collect();
    w.mische(&mut vorrat);
    for (id, a) in vorrat { dazu(a.clone(), format!("v{id}"), w); }
    if let Some(text) = i.erklaerschritte.get(schritt as usize) && let Some(a) = luecke(text, &i.begriffe, w) { dazu(a, format!("l{}-{schritt}", k.id), w); }
    aus
}

/// So lang darf ein Begriff auf einer Karte sein, und so lang seine Erklärung.
const BEGRIFF: usize = 32;
const ERKLAERUNG: usize = 75;
const PAARE: usize = 4;

/// Begriffe und ihre Erklärungen zum Zuordnen. Nur was in diesen Schritten vorkommt oder wenn das ganze Kapitel dran ist.
fn paare(i: &Inhalt, schritte: &[u32], w: &mut Wuerfel) -> Option<Aufgabe> {
    let ganz = schritte.len() >= i.erklaerschritte.len();
    let mut da: Vec<(&str, &str)> = vec![];
    for b in &i.begriffe {
        let (Some(wort), text) = stichwort(b) else { continue };
        let erklaert = ganz || schritte.iter().filter_map(|s| i.erklaerschritte.get(*s as usize)).any(|t| wo(t, wort, true).is_some());
        let kurz = wort.chars().count() <= BEGRIFF && text.chars().count() <= ERKLAERUNG;
        if erklaert && kurz && !normal(text).contains(&normal(wort)) && !da.iter().any(|(a, b)| normal(a) == normal(wort) || normal(b) == normal(text)) { da.push((wort, text)); }
    }
    if da.len() < 3 { return None; }
    w.mische(&mut da);
    da.truncate(PAARE);
    let n = da.len();
    let (links, rechts) = da.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).unzip();
    Some(Aufgabe { text: "Finde die Paare: Was gehört zusammen?".into(), stufe: 1, form: Form::Zuordnen { links, rechts, richtig: (0..n).collect() }, ..Default::default() })
}

/// Ein Satz aus der Erklärung, in dem ein Begriff fehlt. Zur Wahl stehen andere Begriffe des Kapitels.
fn luecke(text: &str, begriffe: &[String], w: &mut Wuerfel) -> Option<Aufgabe> {
    let da: Vec<(&str, &str)> = begriffe.iter().filter_map(|b| { let (a, t) = stichwort(b); Some((a?, t)) }).filter(|b| b.0.chars().count() <= BEGRIFF).collect();
    // Zu ähnliche Wörter könnten beide passen.
    let aehnlich = |a: &str, b: &str| { let (a, b) = (normal(a), normal(b)); a.contains(&b) || b.contains(&a) || a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count() >= 5 };
    let mut moeglich = vec![];
    for satz in saetze(text).into_iter().filter(|s| (25..=200).contains(&s.chars().count())) {
        for (wort, erklaerung) in &da {
            let Some((von, bis)) = wo(satz, wort, false) else { continue };
            if wo(&satz[bis..], wort, true).is_some() { continue; }
            let mut falsch: Vec<&str> = vec![];
            for (x, _) in &da { if !aehnlich(x, wort) && wo(satz, x, true).is_none() && !falsch.iter().any(|f| aehnlich(f, x)) { falsch.push(x); } }
            if falsch.len() >= 2 { moeglich.push((format!("{}[[]]{}", &satz[..von], &satz[bis..]), *wort, *erklaerung, falsch)); }
        }
    }
    if moeglich.is_empty() { return None; }
    let (satz, wort, erklaerung, mut falsch) = moeglich.swap_remove(w.bis(moeglich.len()));
    w.mische(&mut falsch);
    falsch.truncate(3);
    let verraet = normal(erklaerung).contains(&normal(wort));
    Some(Aufgabe {
        text: "Welches Wort fehlt?".into(), stufe: 1, tipp: if verraet { String::new() } else { format!("Gesucht ist: {erklaerung}") }, loesung: format!("{wort}: {erklaerung}"),
        form: Form::Luecken { text: satz, loesungen: vec![vec![wort.into()]], woerter: falsch.into_iter().chain([wort]).map(String::from).collect() }, ..Default::default()
    })
}

// ── Text aufbereiten ──────────────────────────────────────────────────────

const KUERZEL: [&str; 20] = ["bzw", "ca", "dr", "nr", "abb", "vgl", "ggf", "evtl", "inkl", "mio", "mrd", "jh", "chr", "st", "sog", "allg", "max", "min", "prof", "geb"];

/// Teilt einen Text in Sätze. „z. B.“, „ca.“ und „19. Jahrhundert“ beenden keinen.
pub fn saetze(text: &str) -> Vec<&str> {
    let (mut aus, mut anfang) = (vec![], 0);
    for (i, c) in text.char_indices().filter(|(_, c)| matches!(c, '.' | '!' | '?')) {
        let rest = &text[i + 1..];
        let ohne_ende = rest.trim_start_matches(['“', '"', ')', '«', '’']);
        let danach = ohne_ende.trim_start();
        if danach.is_empty() || danach.len() == ohne_ende.len() || danach.starts_with(char::is_lowercase) { continue; }
        let wort = text[anfang..i].rsplit(|c: char| c.is_whitespace() || c == '(' || c == '.').next().unwrap_or("").to_lowercase();
        if c == '.' && (wort.chars().count() <= 1 || wort.len() <= 2 && wort.chars().all(|c| c.is_ascii_digit()) || KUERZEL.contains(&wort.as_str())) { continue; }
        let ende = text.len() - danach.len();
        aus.push(text[anfang..ende].trim());
        anfang = ende;
    }
    let rest = text[anfang..].trim();
    if !rest.is_empty() { aus.push(rest); }
    aus
}

/// Wo ein Wort allein steht. `endung`: auch mit bis zu zwei Buchstaben mehr, etwa in der Mehrzahl.
fn wo(text: &str, wort: &str, endung: bool) -> Option<(usize, usize)> {
    if wort.is_empty() { return None; }
    text.match_indices(wort).map(|(i, w)| (i, i + w.len())).find_map(|(von, bis)| {
        if text[..von].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '-') { return None; }
        let mehr: usize = text[bis..].chars().take_while(|c| c.is_alphanumeric()).map(char::len_utf8).sum();
        // Hinter einem Bindestrich geht das Wort weiter: „Licht-Reaktion“.
        let weiter = text[bis + mehr..].strip_prefix('-').is_some_and(|r| r.starts_with(char::is_alphanumeric));
        (!weiter && mehr <= if endung { 2 } else { 0 }).then_some((von, bis + mehr))
    })
}

/// Teilt einen Text auf und hebt darin jeden Begriff einmal hervor.
pub fn hervorheben<'a>(text: &'a str, begriffe: &[String]) -> Vec<(bool, &'a str)> {
    let mut stellen: Vec<(usize, usize)> = begriffe.iter().filter_map(|b| wo(text, stichwort(b).0?, true)).collect();
    // Liegt einer im anderen, zählt der längere.
    stellen.sort_by_key(|(a, b)| (*a, std::cmp::Reverse(*b)));
    let (mut aus, mut bis) = (vec![], 0);
    for (a, b) in stellen {
        if a < bis { continue; }
        if a > bis { aus.push((false, &text[bis..a])); }
        aus.push((true, &text[a..b]));
        bis = b;
    }
    if bis < text.len() { aus.push((false, &text[bis..])); }
    aus
}

impl Inhalt {
    /// Begriffe, die in diesem Schritt vorkommen, der Reihe nach.
    pub fn begriffe_in(&self, schritt: u32) -> Vec<&String> {
        let Some(text) = self.erklaerschritte.get(schritt as usize) else { return vec![] };
        let mut l: Vec<(usize, &String)> = self.begriffe.iter().filter_map(|b| Some((wo(text, stichwort(b).0?, true)?.0, b))).collect();
        l.sort();
        l.into_iter().map(|x| x.1).collect()
    }

    /// Überschrift für einen Schritt: sein Stichwort oder der erste Begriff, der hier neu ist.
    pub fn schritt_titel(&self, schritt: u32) -> Option<String> {
        if let Some(t) = self.erklaerschritte.get(schritt as usize) && let (Some(w), _) = stichwort(t) { return Some(w.into()); }
        let vorher: Vec<&String> = (0..schritt).flat_map(|s| self.begriffe_in(s)).collect();
        self.begriffe_in(schritt).into_iter().find(|b| !vorher.contains(b)).and_then(|b| stichwort(b).0).map(String::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lernpfad::{Stoff, schritte};
    use crate::zettel::Frage;

    fn inhalt() -> Inhalt {
        Inhalt {
            erklaerschritte: vec!["Das Blatt nimmt Licht auf. Der Farbstoff Chlorophyll fängt es in den Zellen ein.".into(), "Aus Wasser und Luft entsteht Glucose. Die Pflanze speichert sie als Stärke im Blatt.".into()],
            begriffe: ["Chlorophyll: grüner Farbstoff", "Glucose: Traubenzucker", "Stärke: Speicherstoff der Pflanze", "Spaltöffnung: kleines Loch im Blatt"].map(String::from).to_vec(),
            fragen: (0..12).map(|id| Frage { id, stufe: (id % 3 + 1) as u8, frage: format!("Frage {id}?"), antwort: "A".into(), falsch: vec!["B".into(), "C".into(), "D".into()] }).collect(),
            ..Default::default()
        }
    }
    fn plan(i: &Inhalt, ziel: u8) -> Vec<Schritt> { schritte(&[Stoff { zettel: 7, lesen: vec![1; i.erklaerschritte.len()], fragen: i.fragen.iter().map(|f| (f.id, f.stufe, f.id % 2)).collect() }], ziel) }
    fn bau(i: &Inhalt, vorrat: Vec<(i64, Aufgabe)>, alte: &[FrageRef], w: u64) -> Durchgang { Durchgang { stuecke: baue(&plan(i, 2), alte, &[Kapitelstoff { id: 7, inhalt: i, streng: false, vorrat }], 3, &mut Wuerfel(w)), sekunden: 0 } }

    /// Eine richtige Antwort, so wie die App sie schickt.
    fn loesung(a: &Aufgabe) -> String {
        match &a.form {
            Form::Auswahl { richtig, .. } | Form::Zuordnen { richtig, .. } | Form::Ordnen { richtig, .. } => serde_json::to_string(richtig).unwrap(),
            Form::Luecken { loesungen, .. } => serde_json::to_string(&loesungen.iter().map(|l| &l[0]).collect::<Vec<_>>()).unwrap(),
            Form::Rechnen { ergebnis, .. } => ergebnis.clone(),
            Form::Frei => serde_json::to_string(&vec![true; a.erwartung.len().max(1)]).unwrap(),
        }
    }

    #[test]
    fn erst_erklaeren_dann_ueben() {
        let i = inhalt();
        for w in 0..30 {
            let d = bau(&i, vec![], &[FrageRef { zettel: 7, frage: 0 }], w);
            assert_eq!(d.schritte().len(), 2);
            assert!(d.stuecke[0].uebung.is_none() && d.stuecke[1].uebung.is_some(), "nach jedem Konzept gleich eine Aufgabe");
            let zweiter = d.stuecke.iter().rposition(|s| s.uebung.is_none()).unwrap();
            assert!(d.stuecke[..zweiter].iter().all(|s| s.schritt.unwrap().schritt == 0) && d.stuecke[zweiter + 1].uebung.is_some());
            assert_eq!(d.aufgaben(), lernpfad::UEBUNGEN as u32 + 2 + 1, "dazu je Konzept eine aus dem Kopf und eine alte Frage");
            let l: Vec<bool> = d.stuecke[d.stuecke.len() - 3..].iter().map(|s| s.uebung.as_ref().unwrap().alt).collect();
            assert_eq!(l, [true, false, false], "nach der alten Frage noch zwei aus dem Kopf");
            let arten: BTreeSet<_> = d.stuecke.iter().filter_map(|s| s.uebung.as_ref()).map(|u| u.aufgabe.art()).collect();
            assert!(arten.contains(&AufgabenArt::Zuordnen) && arten.contains(&AufgabenArt::Luecken) && arten.contains(&AufgabenArt::Auswahl), "{arten:?}");
            for u in d.stuecke.iter().filter_map(|s| s.uebung.as_ref()) { assert!(u.aufgabe.brauchbar() && u.pruefe(&loesung(&u.aufgabe)).stimmt(), "{u:?}"); }
        }
    }

    #[test]
    fn vorrat_kommt_nur_zu_erklaertem() {
        let i = inhalt();
        let wahr = |text: &str, stufe| Aufgabe { text: text.into(), punkte: 1, stufe, form: Form::Auswahl { optionen: vec!["Wahr".into(), "Falsch".into()], richtig: vec![0], mehrere: false }, ..Default::default() };
        let v = vec![(1, Aufgabe { form: Form::Ordnen { schritte: vec!["Wasser".into(), "Glucose".into(), "Stärke speichern".into()], richtig: vec![0, 1, 2] }, ..wahr("Ordne: Wie entsteht aus Wasser Glucose und Stärke?", 1) }), (2, Aufgabe { form: Form::Frei, loesung: "L".into(), ..wahr("Erkläre.", 1) })];
        let p = plan(&i, 2);
        let nur = |s: &[Schritt]| baue(s, &[], &[Kapitelstoff { id: 7, inhalt: &i, streng: false, vorrat: v.clone() }], 3, &mut Wuerfel(3)).iter().filter_map(|s| s.uebung.as_ref()).filter(|u| u.schluessel.starts_with('v')).map(|u| u.schluessel.clone()).collect::<Vec<_>>();
        assert!(nur(&p[..1]).is_empty(), "gehört zum zweiten Schritt");
        assert_eq!(nur(&p), ["v1", "v2"], "freie Aufgaben kommen zuletzt");
    }

    #[test]
    fn selbst_antworten_kommt_dazu() {
        let f = |text: &str, antwort: &str| aus_frage(&Frage { frage: text.into(), antwort: antwort.into(), falsch: vec!["B".into(), "C".into(), "D".into()], ..Default::default() });
        let a = aus_dem_kopf(&f("Wo findet die Fotosynthese statt?", "In den Chloroplasten")).unwrap();
        assert_eq!((a.art(), a.loesung.as_str()), (AufgabenArt::Frei, "In den Chloroplasten"));
        for t in ["Welche Aussage ist wahr?", "Was gehört nicht dazu?", "Welches der folgenden Tiere fliegt?", "Ergänze den Satz."] { assert!(aus_dem_kopf(&f(t, "A")).is_none(), "{t}"); }
        assert!(aus_dem_kopf(&f("Warum?", &"lang ".repeat(40))).is_none());

        let i = inhalt();
        let alte: Vec<FrageRef> = (0..6).map(|frage| FrageRef { zettel: 7, frage }).collect();
        let uebungen = |s: &[Stueck]| s.iter().filter_map(|s| s.uebung.clone()).collect::<Vec<_>>();
        let vorrat = vec![(5, Aufgabe { text: "Ordne: Wie entsteht aus Wasser Glucose und Stärke?".into(), punkte: 1, stufe: 1, form: Form::Ordnen { schritte: vec!["Wasser".into(), "Glucose".into(), "Stärke speichern".into()], richtig: vec![0, 1, 2] }, ..Default::default() })];
        for w in 0..30 {
            let d = bau(&i, vorrat.clone(), &alte, w);
            let (kopf, andere): (Vec<Uebung>, Vec<Uebung>) = uebungen(&d.stuecke).into_iter().partition(|u| u.aufgabe.form == Form::Frei);
            // Alles Bisherige ist noch da, in voller Zahl und in jeder Art.
            assert_eq!((kopf.len(), andere.iter().filter(|u| !u.alt).count(), andere.iter().filter(|u| u.alt).count()), (2, lernpfad::UEBUNGEN, 6));
            let arten: BTreeSet<_> = andere.iter().map(|u| u.aufgabe.art()).collect();
            assert!([AufgabenArt::Auswahl, AufgabenArt::Zuordnen, AufgabenArt::Luecken, AufgabenArt::Ordnen].iter().all(|a| arten.contains(a)), "{arten:?}");
            // Erst nach dem Erklären und Üben aller Konzepte, und jede Frage höchstens einmal.
            let erste = d.stuecke.iter().position(|s| s.uebung.as_ref().is_some_and(|u| u.aufgabe.form == Form::Frei)).unwrap();
            assert_eq!(erste, d.stuecke.len() - 2);
            assert!(d.stuecke[erste..].iter().all(|s| s.schritt.is_some()), "gehört weiter zu seinem Konzept");
            assert_eq!(kopf.iter().map(|u| &u.schluessel).collect::<BTreeSet<_>>().len(), kopf.len());
        }
        // Beim Wiederholen genauso: alle Fragen wie immer, dazu zwei auf sechs.
        let stoff = [Kapitelstoff { id: 7, inhalt: &i, streng: false, vorrat: vec![] }];
        for (n, dazu) in [(1, 0), (2, 0), (3, 1), (6, 2), (12, 3)] {
            let fragen: Vec<FrageRef> = (0..n).map(|frage| FrageRef { zettel: 7, frage }).collect();
            let l = uebungen(&baue(&[], &fragen, &stoff, 3, &mut Wuerfel(4)));
            let auswahl: BTreeSet<_> = l.iter().filter(|u| u.aufgabe.art() == AufgabenArt::Auswahl).map(|u| u.frage.unwrap().frage).collect();
            assert_eq!((auswahl.len(), l.len()), (n as usize, (n + dazu) as usize));
        }

        // Drei Gedanken, zwei stehen da: noch nicht ganz.
        let u = Uebung { aufgabe: Aufgabe { text: "Erkläre.".into(), erwartung: vec!["a".into(), "b".into(), "c".into()], ..Default::default() }, schluessel: "v1".into(), frage: None, alt: false, streng: false };
        assert!((u.pruefe("[true,true,false]").anteil - 2.0 / 3.0).abs() < 1e-9 && u.pruefe("[true,true,true]").stimmt());
        for falsch in ["[true]", "", "[]", "Text", "[true,true,true,true]"] { assert_eq!(u.pruefe(falsch), Geprueft::default(), "{falsch}"); }
    }

    #[test]
    fn fehlerrunde_und_belohnung() {
        let i = Inhalt { begriffe: vec![], fragen: inhalt().fragen[..4].to_vec(), ..inhalt() };
        let mut d = bau(&i, vec![], &[], 1);
        // Zwei Schritte, vier Fragen, dazu eine aus dem Kopf. Die zum zweiten Schritt läge zu dicht hinter derselben Frage.
        assert_eq!((d.aufgaben(), d.stuecke.len(), d.sterne()), (5, 7, 0));
        // Die ersten beiden falsch, der Rest richtig.
        let mut n = 0;
        while let Some(s) = d.naechstes() {
            let l = d.stuecke[s].uebung.as_ref().map_or(String::new(), |u| { n += 1; if n <= 2 { "[9]".into() } else { loesung(&u.aufgabe) } });
            d.antworte(s, &l).unwrap();
        }
        assert_eq!((d.fehler().len(), d.punkte(), d.sterne(), d.xp()), (2, 60, 0, 2 * XP_KLEIN + 3 * XP_RICHTIG));
        assert!(d.gelernt().len() == 2 && d.erledigt() == 7);
        let f = d.fehler();
        assert_eq!((d.naechster_fehler(None), d.naechster_fehler(Some(f[0])), d.naechster_fehler(Some(f[1]))), (Some(f[0]), Some(f[1]), Some(f[0])));
        for s in f { let l = loesung(&d.stuecke[s].uebung.as_ref().unwrap().aufgabe); d.antworte(s, "[9]"); d.antworte(s, &l); }
        assert_eq!((d.fehler().len(), d.punkte(), d.sterne(), d.xp()), (0, 60, 1, 4 * XP_KLEIN + 3 * XP_RICHTIG), "gezählt wird der erste Versuch, geschafft ist es trotzdem");
        assert!(d.antworte(99, "").is_none());
        // Zwischenstand übersteht das Speichern.
        assert_eq!(serde_json::from_str::<Durchgang>(&serde_json::to_string(&d).unwrap()).unwrap(), d);
    }

    #[test]
    fn saetze_und_begriffe() {
        assert_eq!(saetze("Im 19. Jahrhundert gab es z. B. Fabriken. „Los!“ Das war ca. 1840. Ende"), ["Im 19. Jahrhundert gab es z. B. Fabriken.", "„Los!“", "Das war ca. 1840.", "Ende"]);
        assert_eq!(saetze(""), Vec::<&str>::new());
        let b = ["Bewegung: Ortsänderung", "gleichförmige Bewegung: gleich schnell", "Weg: Strecke"].map(String::from);
        assert_eq!(hervorheben("Eine gleichförmige Bewegung hat einen Bewegungsablauf.", &b), [(false, "Eine "), (true, "gleichförmige Bewegung"), (false, " hat einen Bewegungsablauf.")]);
        let i = inhalt();
        assert_eq!((i.schritt_titel(0), i.schritt_titel(1), i.schritt_titel(5)), (Some("Chlorophyll".into()), Some("Glucose".into()), None));
        // Kommt der Begriff zweimal vor, verriete ihn der Satz.
        let doppelt = luecke("Der Farbstoff Chlorophyll heißt Chlorophyll, weil er grün ist.", &i.begriffe, &mut Wuerfel(1));
        assert!(doppelt.is_none());
        let a = luecke(&i.erklaerschritte[0], &i.begriffe, &mut Wuerfel(1)).unwrap();
        assert!(matches!(&a.form, Form::Luecken { text, loesungen, woerter } if text == "Der Farbstoff [[]] fängt es in den Zellen ein." && loesungen[0] == ["Chlorophyll"] && woerter.len() == 4), "{a:?}");
    }
}
