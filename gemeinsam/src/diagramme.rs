//! Diagramme lesen üben. Alle Zahlen und Orte sind erfunden, die App berechnet die Lösungen selbst.
use crate::Wuerfel;
use crate::rechnen::{zahl, zahl_stimmt};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiagrammArt { Saeulen, Linie, Klima }
impl DiagrammArt {
    pub const ALLE: [Self; 3] = [Self::Saeulen, Self::Linie, Self::Klima];
    pub fn kuerzel(self) -> &'static str { match self { Self::Saeulen => "saeulen", Self::Linie => "linie", Self::Klima => "klima" } }
    pub fn name(self) -> &'static str { match self { Self::Saeulen => "Säulendiagramm", Self::Linie => "Liniendiagramm", Self::Klima => "Klimadiagramm" } }
    pub fn text(self) -> &'static str { match self { Self::Saeulen => "Vergleichen, was größer und kleiner ist", Self::Linie => "Entwicklung über die Zeit", Self::Klima => "Temperatur, Niederschlag und Klimazone" } }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Loesung { Auswahl { optionen: Vec<String>, richtig: usize }, Zahl { wert: f64, einheit: &'static str, gerundet: bool } }

/// Ein Schritt der Auswertung. `darum` erklärt die Lösung.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagrammschritt { pub name: &'static str, pub text: String, pub loesung: Loesung, pub darum: String }

/// `regen` gibt es nur beim Klimadiagramm, `werte` sind dort die Temperaturen.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagramm { pub art: DiagrammArt, pub titel: String, pub einheit: &'static str, pub namen: Vec<String>, pub werte: Vec<f64>, pub regen: Vec<f64>, pub schritte: Vec<Diagrammschritt> }

impl Diagrammschritt {
    pub fn stimmt(&self, antwort: &str) -> bool {
        match &self.loesung {
            Loesung::Auswahl { richtig, .. } => antwort.parse() == Ok(*richtig),
            // Beim Runden auf Ganze darf es eins daneben sein.
            Loesung::Zahl { wert, gerundet, .. } => zahl_stimmt(antwort, *wert, false) || *gerundet && [wert - 1.0, wert + 1.0].iter().any(|w| zahl_stimmt(antwort, *w, false)),
        }
    }
    pub fn loesungstext(&self) -> String { match &self.loesung { Loesung::Auswahl { optionen, richtig } => optionen[*richtig].clone(), Loesung::Zahl { wert, einheit, .. } => format!("{} {einheit}", zahl(*wert)).trim_end().to_string() } }
}

fn auswahl(w: &mut Wuerfel, richtig: String, mut falsch: Vec<String>) -> Loesung {
    w.mische(&mut falsch);
    let mut o = vec![richtig.clone()];
    for f in falsch { if o.len() < 4 && !o.contains(&f) { o.push(f); } }
    w.mische(&mut o);
    Loesung::Auswahl { richtig: o.iter().position(|x| *x == richtig).unwrap_or(0), optionen: o }
}
fn stelle(l: &[f64], besser: impl Fn(f64, f64) -> bool) -> usize { (1..l.len()).fold(0, |b, i| if besser(l[i], l[b]) { i } else { b }) }
fn andere(namen: &[String], nicht: usize) -> Vec<String> { namen.iter().enumerate().filter(|(i, _)| *i != nicht).map(|x| x.1.clone()).collect() }

pub fn diagramm(art: DiagrammArt, start: u64) -> Diagramm {
    let mut w = Wuerfel(start.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    match art { DiagrammArt::Saeulen => saeulen(&mut w), DiagrammArt::Linie => linie(&mut w), DiagrammArt::Klima => klima(&mut w) }
}

// ── Säulen: Vergleich ─────────────────────────────────────────────────────

/// Titel, was gezählt wird, Einheit, Namen, kleinster Wert, Schritt, was sich nicht ablesen lässt, falsche Themen.
type Vergleich = (&'static str, &'static str, &'static [&'static str], u32, u32, &'static str, [&'static str; 3]);
const VERGLEICHE: &[Vergleich] = &[
    ("So kommen die Schülerinnen und Schüler der Lindenschule zur Schule", "Personen", &["zu Fuß", "Fahrrad", "Bus", "Bahn", "Auto"], 30, 10, "warum so viele mit dem Bus fahren", ["Wie lange der Schulweg dauert", "Wie viele Lehrkräfte mit dem Auto kommen", "Wie teuer die Busfahrt ist"]),
    ("Stromverbrauch im Haushalt der Familie Beispiel in einem Jahr", "kWh", &["Kühlen", "Kochen", "Licht", "Wäsche", "Computer"], 150, 50, "wie alt der Kühlschrank ist", ["Was der Strom im Monat kostet", "Wie sich der Verbrauch über zehn Jahre ändert", "Wie viel Strom die ganze Stadt braucht"]),
    ("Fläche der Wälder in fünf erfundenen Landkreisen", "km²", &["Aldorf", "Bergau", "Cassel", "Dorntal", "Eichheim"], 80, 20, "welche Bäume dort wachsen", ["Wie viele Menschen in den Landkreisen leben", "Wie sich die Wälder seit 1950 verändert haben", "Wie viel Holz verkauft wird"]),
    ("Ausleihen der Stadtbücherei Musterstadt im letzten Jahr", "Medien", &["Romane", "Comics", "Sachbücher", "Filme", "Spiele"], 200, 100, "ob die Leute die Bücher auch gelesen haben", ["Wie viele Bücher die Bücherei besitzt", "Wie viele Besucher am Tag kommen", "Was ein Ausweis kostet"]),
];

fn saeulen(w: &mut Wuerfel) -> Diagramm {
    let (titel, einheit, namen, unten, schritt, nicht, falsch) = VERGLEICHE[w.bis(VERGLEICHE.len())];
    let namen: Vec<String> = namen.iter().map(|n| n.to_string()).collect();
    // Lauter verschiedene Werte, damit höchster und niedrigster eindeutig sind.
    let mut stufen: Vec<u32> = (0..14).collect();
    w.mische(&mut stufen);
    let werte: Vec<f64> = stufen.iter().take(namen.len()).map(|s| f64::from(unten + s * schritt)).collect();
    let (hoch, tief, summe) = (stelle(&werte, |a, b| a > b), stelle(&werte, |a, b| a < b), werte.iter().sum::<f64>());
    let anteil = (100.0 * werte[hoch] / summe).round();
    let k = (0..werte.len()).find(|i| *i != hoch && *i != tief).unwrap_or(0);
    let schritte = vec![
        Diagrammschritt { name: "Thema", text: "Was zeigt das Diagramm?".into(), loesung: auswahl(w, titel.into(), falsch.iter().map(|f| f.to_string()).collect()), darum: "Das Thema steht in der Überschrift. Lies sie immer zuerst.".into() },
        Diagrammschritt { name: "Einheit", text: format!("Was bedeutet die Säule bei „{}“?", namen[k]), loesung: auswahl(w, format!("{} {einheit}", zahl(werte[k])), vec![format!("{} Prozent", zahl(werte[k])), format!("{} Tausend {einheit}", zahl(werte[k])), format!("Platz {}", zahl(werte[k]))]), darum: format!("Die Einheit steht an der Achse: {einheit}.") },
        Diagrammschritt { name: "Höchster Wert", text: "Welche Säule ist am höchsten?".into(), loesung: auswahl(w, namen[hoch].clone(), andere(&namen, hoch)), darum: format!("„{}“ hat mit {} {einheit} den höchsten Wert.", namen[hoch], zahl(werte[hoch])) },
        Diagrammschritt { name: "Unterschied", text: format!("Wie groß ist der Unterschied zwischen „{}“ und „{}“?", namen[hoch], namen[tief]), loesung: Loesung::Zahl { wert: werte[hoch] - werte[tief], einheit, gerundet: false }, darum: format!("{} - {} = {}", zahl(werte[hoch]), zahl(werte[tief]), zahl(werte[hoch] - werte[tief])) },
        Diagrammschritt { name: "Anteil", text: format!("Alle Säulen zusammen ergeben {} {einheit}. Wie viel Prozent davon sind „{}“? Runde auf ganze Prozent.", zahl(summe), namen[hoch]), loesung: Loesung::Zahl { wert: anteil, einheit: "%", gerundet: true }, darum: format!("{} / {} · 100 ≈ {} %", zahl(werte[hoch]), zahl(summe), zahl(anteil)) },
        Diagrammschritt { name: "Grenzen", text: "Was kannst du aus dem Diagramm nicht ablesen?".into(), loesung: auswahl(w, gross(nicht), vec![format!("Dass „{}“ den niedrigsten Wert hat", namen[tief]), format!("Dass „{}“ größer ist als „{}“", namen[hoch], namen[k]), format!("Den Wert für „{}“", namen[k])]), darum: "Ein Diagramm zeigt Werte, aber keine Gründe und nichts, was nicht gemessen wurde.".into() },
    ];
    Diagramm { art: DiagrammArt::Saeulen, titel: titel.into(), einheit, namen, werte, regen: vec![], schritte }
}
fn gross(s: &str) -> String { let mut c = s.chars(); c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

// ── Linie: Entwicklung ────────────────────────────────────────────────────

/// Titel ohne Zeitraum, Einheit, Anfangswert, Schritt, was sich nicht ablesen lässt.
const VERLAEUFE: &[(&str, &str, u32, u32, &str)] = &[
    ("Einwohner der erfundenen Stadt Neuhafen", "Tausend Einwohner", 60, 4, "warum die Menschen umgezogen sind"),
    ("Besucher im Freibad Musterstadt", "Tausend Besucher", 40, 3, "ob das Wetter in diesen Jahren gut war"),
    ("Strom aus Windrädern im erfundenen Landkreis Nordau", "Millionen kWh", 50, 5, "ob neue Windräder gebaut wurden"),
    ("Verkaufte Fahrräder im Laden „Radblitz“", "Fahrräder", 200, 20, "was ein Fahrrad gekostet hat"),
    ("Störche im erfundenen Tal der Aue", "Brutpaare", 40, 4, "warum die Störche wiederkommen oder wegbleiben"),
];

fn linie(w: &mut Wuerfel) -> Diagramm {
    let (was, einheit, anfang, schritt, nicht) = VERLAEUFE[w.bis(VERLAEUFE.len())];
    let jahr = 2010 + w.bis(4) as u32;
    let namen: Vec<String> = (0..7).map(|i| (jahr + i * 2).to_string()).collect();
    let titel = format!("{was} von {} bis {}", namen[0], namen[6]);
    // 0 steigt immer, 1 sinkt immer, 2 steigt mit einem Einbruch, 3 sinkt mit einer Erholung
    let form = w.bis(4);
    let knick = 2 + w.bis(3);
    let mut wert = f64::from(anfang + schritt * if form % 2 == 1 { 24 } else { w.bis(5) as u32 });
    let mut werte = vec![wert];
    for i in 1..7 {
        let auf = form.is_multiple_of(2) != (form >= 2 && i == knick);
        let d = f64::from(schritt * (1 + w.bis(3) as u32));
        wert += if auf { d } else { -d };
        werte.push(wert);
    }
    let (hoch, tief, diff) = (stelle(&werte, |a, b| a > b), stelle(&werte, |a, b| a < b), werte[6] - werte[0]);
    let p = (100.0 * diff.abs() / werte[0]).round();
    let mehr = diff > 0.0;
    let verlauf = |f: usize, k: usize| match f { 0 => "Die Werte steigen durchgehend.".to_string(), 1 => "Die Werte sinken durchgehend.".into(), 2 => format!("Die Werte steigen insgesamt, nur {} gibt es einen Rückgang.", namen[k]), _ => format!("Die Werte sinken insgesamt, nur {} gibt es einen Anstieg.", namen[k]) };
    let rest: Vec<String> = (0..4).filter(|f| *f != form).map(|f| verlauf(f, knick)).collect();
    let i = 1 + w.bis(5);
    let schritte = vec![
        Diagrammschritt { name: "Thema", text: "Was zeigt das Diagramm?".into(), loesung: auswahl(w, titel.clone(), vec![format!("{was} nur im Jahr {}", namen[6]), format!("Eine Vorhersage bis {}", jahr + 40), format!("{was} an jedem Tag des Jahres {}", namen[0])]), darum: "Überschrift und untere Achse sagen dir Thema und Zeitraum.".into() },
        Diagrammschritt { name: "Ablesen", text: format!("Wie hoch ist der Wert im Jahr {}?", namen[i]), loesung: Loesung::Zahl { wert: werte[i], einheit, gerundet: false }, darum: format!("Geh von {} nach oben bis zum Punkt. Dort steht {}.", namen[i], zahl(werte[i])) },
        Diagrammschritt { name: "Höchster Wert", text: "In welchem Jahr ist der Wert am höchsten?".into(), loesung: auswahl(w, namen[hoch].clone(), andere(&namen, hoch)), darum: format!("{} liegt der Punkt mit {} am höchsten, {} mit {} am tiefsten.", namen[hoch], zahl(werte[hoch]), namen[tief], zahl(werte[tief])) },
        Diagrammschritt { name: "Veränderung", text: format!("Um wie viel {} der Wert von {} bis {}?", if mehr { "steigt" } else { "sinkt" }, namen[0], namen[6]), loesung: Loesung::Zahl { wert: diff.abs(), einheit, gerundet: false }, darum: format!("{} - {} = {}", zahl(werte[0].max(werte[6])), zahl(werte[0].min(werte[6])), zahl(diff.abs())) },
        Diagrammschritt { name: "Prozent", text: format!("Wie viel Prozent sind das, gemessen am Wert von {}? Runde auf ganze Prozent.", namen[0]), loesung: Loesung::Zahl { wert: p, einheit: "%", gerundet: true }, darum: format!("Geteilt wird immer durch den Anfangswert: {} / {} · 100 ≈ {} %", zahl(diff.abs()), zahl(werte[0]), zahl(p)) },
        Diagrammschritt { name: "Verlauf", text: "Welcher Satz beschreibt den Verlauf am besten?".into(), loesung: auswahl(w, verlauf(form, knick), rest), darum: "Beschreib erst die große Richtung, dann die Ausnahme.".into() },
        Diagrammschritt { name: "Grenzen", text: "Was kannst du aus dem Diagramm nicht ablesen?".into(), loesung: auswahl(w, gross(nicht), vec![format!("Den Wert im Jahr {}", namen[i]), "Ob der Wert am Ende höher ist als am Anfang".into(), "In welchem Jahr der Wert am niedrigsten ist".into()]), darum: "Gründe stehen nicht im Diagramm. Wenn du einen nennst, schreib „vermutlich“ dazu.".into() },
    ];
    Diagramm { art: DiagrammArt::Linie, titel, einheit, namen, werte, regen: vec![], schritte }
}

// ── Klima ─────────────────────────────────────────────────────────────────

const MONATE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
/// Klima, wie es auf der Nordhalbkugel aussieht: Name, mittlere Temperatur, halbe Schwankung, Regen je Monat, Erklärung.
const KLIMATE: &[(&str, f64, f64, [u32; 12], &str)] = &[
    ("Tropischer Regenwald", 26.0, 1.0, [260, 240, 280, 300, 250, 180, 160, 170, 200, 240, 290, 280], "Das ganze Jahr heiß und nass, fast ohne Jahreszeiten."),
    ("Savanne", 26.0, 3.0, [2, 4, 12, 40, 95, 150, 210, 230, 160, 65, 10, 3], "Immer warm, aber mit einer Regenzeit und einer Trockenzeit."),
    ("Wüste", 24.0, 10.0, [4, 3, 3, 2, 1, 0, 0, 0, 0, 1, 2, 4], "Fast kein Regen, alle Monate sind trocken."),
    ("Mittelmeerklima", 17.0, 8.0, [95, 85, 70, 55, 28, 10, 4, 8, 28, 70, 100, 105], "Trockene, heiße Sommer und milde, feuchte Winter."),
    ("Gemäßigtes Klima", 10.0, 9.0, [55, 48, 52, 50, 65, 75, 80, 75, 62, 56, 60, 62], "Deutliche Jahreszeiten und das ganze Jahr über Regen."),
    ("Polares Klima", -11.0, 14.0, [14, 12, 13, 12, 14, 18, 28, 30, 24, 20, 17, 15], "Lange, eisige Winter und nur wenige Monate über null Grad."),
];

fn klima(w: &mut Wuerfel) -> Diagramm {
    let nr = w.bis(KLIMATE.len());
    let (name, mitte, halb, regen, warum) = KLIMATE[nr];
    // Ohne Jahreszeiten sieht man die Halbkugel nicht, bei der Regenzeit lässt sie sich leicht verwechseln.
    let sueden = halb >= 8.0 && w.bis(2) == 1;
    let mitte = mitte + w.bis(3) as f64 - 1.0;
    let (mut t, mut n) = (vec![], vec![]);
    for i in 0..12 {
        let j = if sueden { (i + 6) % 12 } else { i };
        // Wärmster Monat ist der Juli, kältester der Januar.
        let grad = (mitte - halb * (std::f64::consts::TAU * j as f64 / 12.0).cos()).round();
        let mut mm = (f64::from(regen[j]) * (0.9 + w.bis(5) as f64 * 0.05)).round();
        // Nah an der Grenze wäre trocken oder feucht nicht zu erkennen.
        if grad > 0.0 && (mm - 2.0 * grad).abs() < 6.0 { mm = if mm >= 2.0 * grad { 2.0 * grad + 6.0 } else { (2.0 * grad - 6.0).max(0.0) }; }
        t.push(grad); n.push(mm);
    }
    let monate: Vec<String> = MONATE.map(String::from).to_vec();
    let trocken: Vec<usize> = (0..12).filter(|i| n[*i] < 2.0 * t[*i]).collect();
    let (warm, kalt) = (t.iter().copied().fold(f64::MIN, f64::max), t.iter().copied().fold(f64::MAX, f64::min));
    let nass = stelle(&n, |a, b| a > b);
    let gleich_nass = n.iter().filter(|x| **x == n[nass]).count() > 1;
    let m = w.bis(12);
    let ist_trocken = trocken.contains(&m);
    let mut schritte = vec![
        Diagrammschritt { name: "Achsen", text: "Was zeigt die rote Linie?".into(), loesung: auswahl(w, "Die mittlere Temperatur je Monat in °C".into(), vec!["Den Niederschlag je Monat in mm".into(), "Die höchste je gemessene Temperatur".into(), "Die Sonnenstunden je Monat".into()]), darum: "Rot ist die Temperatur (linke Achse), Blau der Niederschlag (rechte Achse). 10 °C liegen immer auf gleicher Höhe wie 20 mm.".into() },
        Diagrammschritt { name: "Temperatur", text: "Wie groß ist der Unterschied zwischen dem wärmsten und dem kältesten Monat? Schau in die Tabelle, wenn du es nicht genau siehst.".into(), loesung: Loesung::Zahl { wert: warm - kalt, einheit: "°C", gerundet: true }, darum: if kalt < 0.0 { format!("{} - ({}) = {} °C. Das nennt man Jahresschwankung.", zahl(warm), zahl(kalt), zahl(warm - kalt)) } else { format!("{} - {} = {} °C. Das nennt man Jahresschwankung.", zahl(warm), zahl(kalt), zahl(warm - kalt)) } },
    ];
    if halb >= 8.0 {
        let (richtig, falsch) = if sueden { ("Auf der Südhalbkugel", "Auf der Nordhalbkugel") } else { ("Auf der Nordhalbkugel", "Auf der Südhalbkugel") };
        schritte.push(Diagrammschritt { name: "Lage", text: "Auf welcher Halbkugel liegt der Ort?".into(), loesung: auswahl(w, richtig.into(), vec![falsch.into()]), darum: format!("Am wärmsten ist es im {}. Auf der Nordhalbkugel ist der Sommer im Juli, auf der Südhalbkugel im Januar.", if sueden { "Januar" } else { "Juli" }) });
    }
    if !gleich_nass { let falsch = andere(&monate, nass); schritte.push(Diagrammschritt { name: "Niederschlag", text: "In welchem Monat fällt am meisten Niederschlag?".into(), loesung: auswahl(w, monate[nass].clone(), falsch), darum: format!("Im {} ist die blaue Säule mit {} mm am höchsten.", monate[nass], zahl(n[nass])) }); }
    schritte.push(Diagrammschritt { name: "Trocken oder feucht", text: format!("Ist der {} trocken (arid) oder feucht (humid)?", monate[m]), loesung: auswahl(w, if ist_trocken { "Trocken (arid)" } else { "Feucht (humid)" }.into(), vec![if ist_trocken { "Feucht (humid)" } else { "Trocken (arid)" }.into()]),
        darum: if ist_trocken { "Die Säule bleibt unter der Temperaturlinie: Es verdunstet mehr, als fällt.".into() } else { "Die Säule reicht über die Temperaturlinie: Es fällt mehr, als verdunstet.".into() } });
    schritte.push(Diagrammschritt { name: "Trockene Monate", text: "Wie viele Monate sind trocken (arid)?".into(), loesung: Loesung::Zahl { wert: trocken.len() as f64, einheit: "", gerundet: false }, darum: match trocken.len() { 0 => "Kein Monat: Alle Säulen reichen über die Temperaturlinie.".into(), 12 => "Alle zwölf: Keine Säule erreicht die Temperaturlinie.".into(), _ => format!("Trocken: {}.", trocken.iter().map(|i| MONATE[*i]).collect::<Vec<_>>().join(", ")) } });
    let andere_klimate: Vec<String> = KLIMATE.iter().filter(|k| k.0 != name).map(|k| k.0.to_string()).collect();
    schritte.push(Diagrammschritt { name: "Klima", text: "Welches Klima passt dazu?".into(), loesung: auswahl(w, name.into(), andere_klimate), darum: warum.into() });
    Diagramm { art: DiagrammArt::Klima, titel: "Klimadiagramm eines erfundenen Ortes".into(), einheit: "°C", namen: monate, werte: t, regen: n, schritte }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loesungen_sind_eindeutig() {
        for art in DiagrammArt::ALLE { for start in 0..3000 {
            let d = diagramm(art, start);
            assert_eq!(d.namen.len(), d.werte.len());
            assert!(d.schritte.len() >= 5);
            for s in &d.schritte {
                assert!(!s.darum.is_empty() && !s.text.is_empty());
                match &s.loesung {
                    Loesung::Auswahl { optionen, richtig } => { let mut o = optionen.clone(); o.sort(); o.dedup(); assert!(o.len() == optionen.len() && o.len() >= 2 && s.stimmt(&richtig.to_string()) && !s.stimmt(&(richtig + 1).to_string()), "{art:?} {start} {s:?}"); }
                    Loesung::Zahl { wert, .. } => assert!(wert.is_finite() && *wert >= 0.0 && s.stimmt(&zahl(*wert)) && !s.stimmt(&zahl(wert + 7.0)), "{art:?} {start} {s:?}"),
                }
            }
            if art != DiagrammArt::Klima { assert!(d.werte.iter().all(|x| *x > 0.0), "{start} {:?}", d.werte); }
        } }
    }

    #[test]
    fn klima_hat_klare_monate() {
        for start in 0..3000 {
            let d = diagramm(DiagrammArt::Klima, start);
            for (t, n) in d.werte.iter().zip(&d.regen) { assert!(*n >= 0.0 && (*t <= 0.0 || (n - 2.0 * t).abs() >= 1.0), "{start} {t} {n}"); }
            let klima = d.schritte.last().unwrap().loesungstext();
            let arid = d.werte.iter().zip(&d.regen).filter(|(t, n)| **n < 2.0 * **t).count();
            assert!(match klima.as_str() { "Wüste" => arid == 12, "Tropischer Regenwald" | "Gemäßigtes Klima" | "Polares Klima" => arid == 0, _ => (2..=8).contains(&arid) }, "{start} {klima} {arid}");
        }
    }
}
