//! Aufgabenformen für Quiz und Probearbeit: wie sie aussehen, wie die App sie auswertet und wie aus der Antwort einer KI eine Aufgabe wird.
//! Geschlossene Aufgaben wertet die App selbst aus, freie Antworten bewertet die KI nach dem Erwartungshorizont.
use crate::zettel::{Aufgabe, Grafik, GrafikTyp, Kante, als_text, normal, punkte, text, texte};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Was die Person bei einer Aufgabe tut. Die Lösungen fehlen, solange sie noch nicht geantwortet hat.
/// Antworten sind immer ein Text: bei `Frei` und `Rechnen` das Geschriebene, sonst eine JSON-Liste.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "lowercase")]
pub enum Form {
    #[default]
    Frei,
    /// Antwort: Liste der angekreuzten Stellen.
    Auswahl { optionen: Vec<String>, #[serde(default)] richtig: Vec<usize>, #[serde(default)] mehrere: bool },
    /// Zu jedem Eintrag links gehört einer rechts; rechts darf öfter oder gar nicht vorkommen. Antwort: je Eintrag die Stelle rechts oder null.
    Zuordnen { links: Vec<String>, rechts: Vec<String>, #[serde(default)] richtig: Vec<usize> },
    /// `[[]]` steht für eine Lücke. Antwort: Liste der Texte. `woerter` sind Vorschläge zum Einsetzen.
    Luecken { text: String, #[serde(default)] loesungen: Vec<Vec<String>>, #[serde(default)] woerter: Vec<String> },
    /// Gemischt; `richtig` nennt die Stellen in der richtigen Reihenfolge. Antwort: Liste der Stellen.
    Ordnen { schritte: Vec<String>, #[serde(default)] richtig: Vec<usize> },
    Rechnen { #[serde(default)] ergebnis: String, einheit: String },
}

/// Art einer Aufgabe, wie sie Personen kennen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AufgabenArt { Auswahl, Mehrfach, Wahr, Zuordnen, Beschriften, Luecken, Ordnen, Rechnen, Frei }

impl AufgabenArt {
    pub const ALLE: [Self; 9] = [Self::Auswahl, Self::Mehrfach, Self::Wahr, Self::Zuordnen, Self::Beschriften, Self::Luecken, Self::Ordnen, Self::Rechnen, Self::Frei];
    pub fn name(self) -> &'static str {
        match self { Self::Auswahl => "Auswählen", Self::Mehrfach => "Mehrere Antworten", Self::Wahr => "Richtig oder falsch", Self::Zuordnen => "Zuordnen", Self::Beschriften => "Abbildung beschriften", Self::Luecken => "Lückentext", Self::Ordnen => "Reihenfolge", Self::Rechnen => "Rechnen", Self::Frei => "Erklären" }
    }
    pub fn kuerzel(self) -> &'static str {
        match self { Self::Auswahl => "auswahl", Self::Mehrfach => "mehrfach", Self::Wahr => "wahr", Self::Zuordnen => "zuordnen", Self::Beschriften => "beschriften", Self::Luecken => "luecken", Self::Ordnen => "ordnen", Self::Rechnen => "rechnen", Self::Frei => "frei" }
    }
    pub fn von(s: &str) -> Option<Self> { Self::ALLE.into_iter().find(|a| a.kuerzel() == s) }
}

/// Ergebnis einer geschlossenen Aufgabe: Anteil 0 bis 1 und je Eintrag, Lücke oder Kreuz, ob es stimmt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geprueft { pub anteil: f64, pub teile: Vec<bool> }

impl Geprueft { pub fn stimmt(&self) -> bool { self.anteil >= 1.0 - 1e-9 } }

/// Hat die Person noch nichts eingetragen?
pub fn leer(antwort: &str) -> bool {
    let a = antwort.trim();
    if a.is_empty() { return true; }
    match serde_json::from_str::<Value>(a) {
        Ok(Value::Array(l)) => l.iter().all(|x| match x { Value::Null => true, Value::String(s) => s.trim().is_empty(), _ => false }),
        _ => false,
    }
}

/// Fehlt noch ein Teil der Antwort?
pub fn unfertig(a: &Aufgabe, antwort: &str) -> bool {
    let da = |n: usize| serde_json::from_str::<Vec<Value>>(antwort).is_ok_and(|l| l.len() == n && l.iter().all(|x| !x.is_null() && x.as_str().is_none_or(|s| !s.trim().is_empty())));
    match &a.form { Form::Zuordnen { links, .. } => !da(links.len()), Form::Luecken { .. } => !da(a.luecken()), _ => leer(antwort) }
}

/// Kleine Modelle schreiben Lücken gern als „___“ und die Lösungen getrennt dahinter: „a pris|attend“.
fn striche_gefuellt(text: &str, loesung: &str) -> Option<String> {
    if text.contains("[[") { return None; }
    let mut teile = vec![String::new()];
    let mut rest = text;
    while let Some(i) = rest.find("___") {
        teile.last_mut()?.push_str(&rest[..i]);
        teile.push(String::new());
        rest = rest[i..].trim_start_matches('_');
    }
    teile.last_mut()?.push_str(rest);
    let trenner = if loesung.contains('|') { '|' } else if loesung.contains('\n') { '\n' } else if loesung.contains(';') { ';' } else { ',' };
    let worte: Vec<&str> = loesung.split(trenner).map(str::trim).filter(|w| !w.is_empty()).collect();
    if worte.is_empty() || worte.len() + 1 != teile.len() || worte.iter().any(|w| w.chars().count() > 40) { return None; }
    Some(teile.iter().enumerate().map(|(i, t)| worte.get(i).map_or(t.clone(), |w| format!("{t}[[{w}]]"))).collect())
}

/// „20.0“ wird „20“ und „2.5“ wird „2,5“. Bei „1.500“ kann der Punkt Tausender trennen, es bleibt stehen.
fn deutsche_zahl(s: &str) -> String {
    let Some((g, n)) = s.split_once('.') else { return s.into() };
    if n.is_empty() || n.len() == 3 || !n.chars().all(|c| c.is_ascii_digit()) || g.parse::<i64>().is_err() { return s.into(); }
    if n.chars().all(|c| c == '0') { g.into() } else { format!("{g},{n}") }
}

/// Zahl am Anfang eines Textes, auch „1.200“, „12,5 m/s“, „3/4“ und „v = 12,5“.
pub(crate) fn zahl_aus(s: &str) -> Vec<f64> {
    let s = s.rsplit(['=', '≈']).next().unwrap_or(s).trim().replace(['−', '–'], "-");
    let ende = s.char_indices().find(|(i, c)| !(c.is_ascii_digit() || matches!(c, ',' | '.' | '/' | '\'') || (*i == 0 && matches!(c, '-' | '+')))).map_or(s.len(), |x| x.0);
    let z = s[..ende].trim_end_matches(['.', ',', '/']).replace('\'', "");
    if let Some((a, b)) = z.split_once('/') { return match (a.replace(',', ".").parse::<f64>(), b.replace(',', ".").parse::<f64>()) { (Ok(a), Ok(b)) if b != 0.0 => vec![a / b], _ => vec![] }; }
    let mut aus = vec![];
    if z.contains(',') { aus.extend(z.replace('.', "").replace(',', ".").parse::<f64>()); } else {
        aus.extend(z.parse::<f64>());
        // „1.200“ kann auch zwölfhundert heißen.
        if z.split('.').skip(1).all(|t| t.len() == 3) && z.contains('.') { aus.extend(z.replace('.', "").parse::<f64>()); }
    }
    aus
}

/// Gleiche Zahl bis auf übliches Runden: ein Prozent, bei Kommazahlen auch die letzte Stelle.
pub(crate) fn gleiche_zahl(antwort: &str, loesung: &str) -> Option<bool> {
    let soll = *zahl_aus(loesung).last()?;
    let stellen = loesung.split_once(',').map_or(0, |(_, r)| r.chars().take_while(char::is_ascii_digit).count());
    let spiel = (soll.abs() * 0.01).max(if stellen > 0 { 0.51 * 10f64.powi(-(stellen as i32)) } else { 1e-9 });
    Some(zahl_aus(antwort).iter().any(|a| (a - soll).abs() <= spiel))
}

/// Unterscheiden sich zwei Wörter höchstens durch einen Tippfehler?
pub(crate) fn fast_gleich(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 { return false; }
    let vorn = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let hinten = a[vorn..].iter().rev().zip(b[vorn..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (a.len() - vorn - hinten, b.len() - vorn - hinten);
    (ra <= 1 && rb <= 1) || (ra == 2 && rb == 2 && a[vorn] == b[vorn + 1] && a[vorn + 1] == b[vorn])
}

/// Passt das Wort in die Lücke? `streng`: In Fremdsprachen zählt jeder Buchstabe, sonst ist ein Tippfehler in längeren Wörtern erlaubt.
pub fn wort_passt(antwort: &str, loesungen: &[String], streng: bool) -> bool {
    if antwort.trim().is_empty() { return false; }
    let ohne = |s: &str| { let s = s.trim(); let k = s.to_lowercase(); ["der ", "die ", "das ", "ein ", "eine "].iter().find(|a| !streng && k.starts_with(**a)).map_or_else(|| normal(s), |a| normal(&s[a.len()..])).replace('ß', "ss") };
    let a = ohne(antwort);
    loesungen.iter().any(|l| {
        let l_n = ohne(l);
        if l.trim_start_matches(['-', '−']).starts_with(|c: char| c.is_ascii_digit()) && let Some(ja) = gleiche_zahl(antwort, l) { return ja || (a == l_n && !a.is_empty()); }
        !a.is_empty() && (a == l_n || !streng && l_n.chars().count() >= 6 && !l_n.contains(|c: char| c.is_ascii_digit()) && fast_gleich(&a, &l_n))
    })
}

fn stellen(antwort: &str) -> Option<Vec<Option<usize>>> { serde_json::from_str(antwort).ok() }

/// Kleiner Zufall ohne weitere Bibliothek. Gleicher Start, gleiche Reihe.
pub struct Wuerfel(pub u64);
impl Wuerfel {
    pub fn naechster(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9); z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb); z ^ (z >> 31) }
    pub fn bis(&mut self, n: usize) -> usize { if n == 0 { 0 } else { (self.naechster() % n as u64) as usize } }
    pub fn mische<T>(&mut self, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, self.bis(i + 1)); } }
}

impl Aufgabe {
    pub fn art(&self) -> AufgabenArt {
        match &self.form {
            Form::Frei => AufgabenArt::Frei,
            Form::Auswahl { optionen, .. } if optionen[..] == ["Richtig", "Falsch"] => AufgabenArt::Wahr,
            Form::Auswahl { mehrere: true, .. } => AufgabenArt::Mehrfach,
            Form::Auswahl { .. } => AufgabenArt::Auswahl,
            Form::Zuordnen { .. } if self.grafik.is_some() || self.bild.is_some() => AufgabenArt::Beschriften,
            Form::Zuordnen { .. } => AufgabenArt::Zuordnen,
            Form::Luecken { .. } => AufgabenArt::Luecken,
            Form::Ordnen { .. } => AufgabenArt::Ordnen,
            Form::Rechnen { .. } => AufgabenArt::Rechnen,
        }
    }

    /// Zahl der Lücken im Text.
    pub fn luecken(&self) -> usize { match &self.form { Form::Luecken { text, .. } => text.matches("[[]]").count(), _ => 0 } }

    /// Nimmt alles weg, was die Lösung verrät.
    pub fn ohne_loesung(&mut self) {
        self.loesung.clear();
        self.erwartung.clear();
        match &mut self.form {
            Form::Frei => {}
            Form::Auswahl { richtig, .. } | Form::Zuordnen { richtig, .. } | Form::Ordnen { richtig, .. } => richtig.clear(),
            Form::Luecken { loesungen, .. } => loesungen.clear(),
            Form::Rechnen { ergebnis, .. } => ergebnis.clear(),
        }
    }

    /// Wertet geschlossene Aufgaben aus. None: Das muss die KI oder die Person selbst bewerten.
    pub fn pruefe(&self, antwort: &str, streng: bool) -> Option<Geprueft> {
        if leer(antwort) { return Some(Geprueft::default()); }
        let anteil = |teile: Vec<bool>| Geprueft { anteil: teile.iter().filter(|x| **x).count() as f64 / teile.len().max(1) as f64, teile };
        match &self.form {
            Form::Frei => None,
            Form::Auswahl { richtig, .. } => {
                let kreuze: Vec<usize> = stellen(antwort)?.into_iter().flatten().collect();
                let gut = kreuze.iter().filter(|k| richtig.contains(k)).count();
                // Wer alles ankreuzt, bekommt nichts: Falsche Kreuze gehen ab.
                let punkte = gut.saturating_sub(kreuze.len() - gut);
                Some(Geprueft { anteil: punkte as f64 / richtig.len().max(1) as f64, teile: kreuze.iter().map(|k| richtig.contains(k)).collect() })
            }
            Form::Zuordnen { richtig, .. } => { let a = stellen(antwort)?; Some(anteil(richtig.iter().enumerate().map(|(i, r)| a.get(i).copied().flatten() == Some(*r)).collect())) }
            Form::Ordnen { richtig, .. } => { let a = stellen(antwort)?; Some(anteil(richtig.iter().enumerate().map(|(i, r)| a.get(i).copied().flatten() == Some(*r)).collect())) }
            Form::Luecken { loesungen, .. } => {
                let a: Vec<Option<String>> = serde_json::from_str(antwort).ok()?;
                Some(anteil(loesungen.iter().enumerate().map(|(i, l)| a.get(i).and_then(Option::as_ref).is_some_and(|a| wort_passt(a, l, streng))).collect()))
            }
            Form::Rechnen { ergebnis, .. } => {
                let ohne = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
                let ja = if zahl_aus(ergebnis).is_empty() { ohne(antwort) == ohne(ergebnis) || normal(antwort) == normal(ergebnis) } else { gleiche_zahl(antwort, ergebnis) == Some(true) || ohne(antwort) == ohne(ergebnis) };
                Some(anteil(vec![ja]))
            }
        }
    }

    /// Punkte zu einem Anteil, auf halbe gerundet. Volle Punkte gibt es nur, wenn alles stimmt.
    pub fn punkte_fuer(&self, anteil: f64) -> f64 {
        let voll = f64::from(self.punkte);
        let p = (anteil.clamp(0.0, 1.0) * voll * 2.0).round() / 2.0;
        if anteil < 1.0 && p >= voll { voll - 0.5 } else { p }
    }

    /// Mischt Antworten und Schritte neu, damit sich niemand die Stelle merkt.
    pub fn mische(&mut self, w: &mut Wuerfel) {
        let neu = |n: usize, w: &mut Wuerfel| { let mut r: Vec<usize> = (0..n).collect(); w.mische(&mut r); r };
        if self.art() == AufgabenArt::Wahr { return; }
        // `r[neu]` ist die alte Stelle, gesucht ist oft die neue Stelle zur alten.
        let wo = |r: &[usize], alt: usize| r.iter().position(|x| *x == alt).unwrap_or(alt);
        match &mut self.form {
            Form::Auswahl { optionen, richtig, .. } => { let r = neu(optionen.len(), w); *optionen = r.iter().map(|i| optionen[*i].clone()).collect(); for x in richtig.iter_mut() { *x = wo(&r, *x); } richtig.sort_unstable(); }
            Form::Zuordnen { rechts, richtig, .. } => { let r = neu(rechts.len(), w); *rechts = r.iter().map(|i| rechts[*i].clone()).collect(); for x in richtig.iter_mut() { *x = wo(&r, *x); } }
            Form::Ordnen { schritte, richtig } => {
                let alt = schritte.clone();
                for _ in 0..5 {
                    let r = neu(schritte.len(), w);
                    let ziel: Vec<usize> = richtig.iter().map(|x| wo(&r, *x)).collect();
                    // Schon richtig sortiert wäre keine Aufgabe.
                    if ziel.windows(2).all(|p| p[0] < p[1]) { continue; }
                    *schritte = r.iter().map(|i| alt[*i].clone()).collect();
                    *richtig = ziel;
                    break;
                }
            }
            Form::Luecken { woerter, .. } => w.mische(woerter),
            _ => {}
        }
    }

    /// Die richtige Lösung als Text, ohne die Erklärung dazu.
    pub fn loesungstext(&self) -> String {
        match &self.form {
            Form::Frei => self.loesung.clone(),
            Form::Auswahl { optionen, richtig, .. } => richtig.iter().filter_map(|i| optionen.get(*i)).cloned().collect::<Vec<_>>().join("\n"),
            Form::Zuordnen { links, rechts, richtig } => links.iter().zip(richtig).filter_map(|(l, r)| Some(format!("{l} → {}", rechts.get(*r)?))).collect::<Vec<_>>().join("\n"),
            Form::Ordnen { schritte, richtig } => richtig.iter().filter_map(|i| schritte.get(*i)).enumerate().map(|(n, s)| format!("{}. {s}", n + 1)).collect::<Vec<_>>().join("\n"),
            Form::Luecken { text, loesungen, .. } => fuelle(text, |i| loesungen.get(i).and_then(|l| l.first()).cloned().unwrap_or_default()),
            Form::Rechnen { ergebnis, einheit } => format!("{ergebnis} {einheit}").trim().into(),
        }
    }

    /// Was die Person geantwortet hat, als Text.
    pub fn antworttext(&self, antwort: &str) -> String {
        if leer(antwort) { return String::new(); }
        let s = stellen(antwort);
        match (&self.form, s) {
            (Form::Auswahl { optionen, .. }, Some(s)) => s.iter().flatten().filter_map(|i| optionen.get(*i)).cloned().collect::<Vec<_>>().join("\n"),
            (Form::Zuordnen { links, rechts, .. }, Some(s)) => links.iter().zip(s).map(|(l, r)| format!("{l} → {}", r.and_then(|r| rechts.get(r)).map_or("–", |r| r))).collect::<Vec<_>>().join("\n"),
            (Form::Ordnen { schritte, .. }, Some(s)) => s.iter().flatten().filter_map(|i| schritte.get(*i)).enumerate().map(|(n, s)| format!("{}. {s}", n + 1)).collect::<Vec<_>>().join("\n"),
            (Form::Luecken { text, .. }, _) => match serde_json::from_str::<Vec<Option<String>>>(antwort) { Ok(a) => fuelle(text, |i| a.get(i).cloned().flatten().filter(|x| !x.trim().is_empty()).unwrap_or("___".into())), Err(_) => antwort.into() },
            (Form::Rechnen { einheit, .. }, _) if !einheit.is_empty() && !antwort.contains(einheit.as_str()) => format!("{antwort} {einheit}"),
            _ => antwort.into(),
        }
    }

    /// Alles zusammen, wie es eine KI zum Prüfen braucht.
    pub fn als_text(&self) -> String {
        let mut t = vec![];
        if !self.material.is_empty() { t.push(format!("Material: {}", self.material)); }
        t.push(self.text.clone());
        match &self.form {
            Form::Auswahl { optionen, .. } => t.push(format!("Zur Auswahl: {}", optionen.join(" | "))),
            Form::Zuordnen { links, rechts, .. } => t.push(format!("Zuordnen: {} – Möglichkeiten: {}", links.join(" | "), rechts.join(" | "))),
            Form::Ordnen { schritte, .. } => t.push(format!("Ordnen: {}", schritte.join(" | "))),
            Form::Luecken { text, .. } => t.push(text.replace("[[]]", "___")),
            _ => {}
        }
        t.join("\n")
    }

    /// Fällt an dieser Aufgabe etwas auf, das sie unlösbar macht?
    pub fn brauchbar(&self) -> bool {
        let voll = |l: &[String]| l.iter().all(|x| !x.trim().is_empty());
        let verschieden = |l: &[String]| { let mut n: Vec<String> = l.iter().map(|x| x.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()).collect(); n.sort(); n.dedup(); n.len() == l.len() };
        if self.text.trim().is_empty() || !(1..=30).contains(&self.punkte) { return false; }
        match &self.form {
            Form::Frei => !self.loesung.trim().is_empty(),
            Form::Auswahl { optionen, richtig, mehrere } => (2..=8).contains(&optionen.len()) && voll(optionen) && verschieden(optionen) && !richtig.is_empty() && richtig.len() < optionen.len() && (*mehrere || richtig.len() == 1) && richtig.iter().all(|r| *r < optionen.len()),
            Form::Zuordnen { links, rechts, richtig } => (2..=10).contains(&links.len()) && rechts.len() >= 2 && voll(links) && voll(rechts) && verschieden(links) && verschieden(rechts) && richtig.len() == links.len() && richtig.iter().all(|r| *r < rechts.len()),
            Form::Ordnen { schritte, richtig } => { let mut r = richtig.clone(); r.sort_unstable(); (3..=10).contains(&schritte.len()) && voll(schritte) && verschieden(schritte) && r.iter().copied().eq(0..schritte.len()) }
            Form::Luecken { loesungen, .. } => (1..=10).contains(&loesungen.len()) && self.luecken() == loesungen.len() && loesungen.iter().all(|l| !l.is_empty() && voll(l)),
            Form::Rechnen { ergebnis, .. } => !ergebnis.trim().is_empty(),
        }
    }

    /// Übliche Punkte: je Teil ein halber, frei je Punkt im Erwartungshorizont einer.
    pub fn uebliche_punkte(&self) -> u32 {
        let halbe = |n: usize, hoechstens: u32| (n as u32).div_ceil(2).clamp(1, hoechstens);
        match &self.form {
            Form::Frei => (self.erwartung.len() as u32).clamp(1, 10),
            Form::Auswahl { mehrere: true, richtig, .. } => (richtig.len() as u32).clamp(2, 3),
            Form::Auswahl { .. } => 1,
            Form::Zuordnen { links, .. } => halbe(links.len(), 5),
            Form::Ordnen { schritte, .. } => halbe(schritte.len(), 4),
            Form::Luecken { loesungen, .. } => halbe(loesungen.len(), 5),
            Form::Rechnen { .. } => 2,
        }
    }

    // ── Von Hand ändern ───────────────────────────────────────────────────

    /// Antworten und Lösungen als Zeilen zum Bearbeiten.
    pub fn form_als_zeilen(&self) -> String {
        match &self.form {
            Form::Frei => self.erwartung.join("\n"),
            Form::Auswahl { optionen, richtig, .. } => optionen.iter().enumerate().map(|(i, o)| format!("{} {o}", if richtig.contains(&i) { "+" } else { "-" })).collect::<Vec<_>>().join("\n"),
            Form::Zuordnen { links, rechts, richtig } => {
                let mut z: Vec<String> = links.iter().zip(richtig).filter_map(|(l, r)| Some(format!("{l} = {}", rechts.get(*r)?))).collect();
                z.extend(rechts.iter().enumerate().filter(|(i, _)| !richtig.contains(i)).map(|(_, r)| format!("= {r}")));
                z.join("\n")
            }
            Form::Ordnen { schritte, richtig } => richtig.iter().filter_map(|i| schritte.get(*i)).cloned().collect::<Vec<_>>().join("\n"),
            Form::Luecken { text, loesungen, .. } => fuelle(text, |i| format!("[[{}]]", loesungen.get(i).map(|l| l.join("|")).unwrap_or_default())),
            Form::Rechnen { ergebnis, einheit } => format!("{ergebnis} {einheit}").trim().into(),
        }
    }

    /// Übernimmt die Zeilen. Die Art der Aufgabe bleibt.
    pub fn form_aus_zeilen(&mut self, s: &str, w: &mut Wuerfel) -> Result<(), String> {
        if s.trim() == self.form_als_zeilen().trim() { return Ok(()); }
        let zeilen: Vec<String> = s.lines().map(|z| z.trim().to_string()).filter(|z| !z.is_empty()).collect();
        let wahr = self.art() == AufgabenArt::Wahr;
        let mut neu = self.clone();
        match &mut neu.form {
            Form::Frei => { neu.erwartung = zeilen; }
            Form::Auswahl { optionen, richtig, mehrere } => {
                *richtig = zeilen.iter().enumerate().filter(|(_, z)| z.starts_with('+')).map(|x| x.0).collect();
                *optionen = zeilen.iter().map(|z| z.trim_start_matches(['+', '-']).trim().to_string()).collect();
                *mehrere = !wahr && (*mehrere || richtig.len() > 1);
            }
            Form::Zuordnen { links, rechts, richtig } => {
                let paare: Vec<(String, String)> = zeilen.iter().filter_map(|z| z.rsplit_once('=')).map(|(a, b)| (a.trim().into(), b.trim().into())).collect();
                (*links, *rechts, *richtig) = zuordnung(&paare.iter().filter(|p| !p.0.is_empty()).cloned().collect::<Vec<_>>(), &paare.iter().filter(|p| p.0.is_empty()).map(|p| p.1.clone()).collect::<Vec<_>>());
            }
            Form::Ordnen { schritte, richtig } => { *richtig = (0..zeilen.len()).collect(); *schritte = zeilen; }
            Form::Luecken { text, loesungen, woerter } => { let mit_woertern = !woerter.is_empty(); (*text, *loesungen) = luecken_aus(s.trim()); if mit_woertern { *woerter = loesungen.iter().filter_map(|l| l.first().cloned()).collect(); } }
            Form::Rechnen { ergebnis, einheit } => { let (e, h) = s.trim().split_once(' ').unwrap_or((s.trim(), "")); (*ergebnis, *einheit) = (e.into(), h.trim().into()); }
        }
        if !matches!(neu.form, Form::Auswahl { .. }) { neu.mische(w); }
        if !neu.brauchbar() { return Err(format!("Die Lösung zu „{}“ passt so nicht. Prüfe die Zeilen.", self.text.chars().take(60).collect::<String>())); }
        *self = neu;
        Ok(())
    }
}

/// Eine Aufgabe zum Bearbeiten von Hand. In `zeilen` steht die Lösung wie bei `form_als_zeilen`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AufgabenText { pub art: Option<AufgabenArt>, pub teil: bool, pub titel: String, pub material: String, pub text: String, pub zeilen: String, pub loesung: String, pub tipp: String, pub punkte: u32, pub stufe: u8 }

impl AufgabenText {
    pub fn aus(a: &Aufgabe) -> Self {
        Self { art: Some(a.art()), teil: a.teil, titel: a.titel.clone(), material: a.material.clone(), text: a.text.clone(), zeilen: a.form_als_zeilen(), loesung: a.loesung.clone(), tipp: a.tipp.clone(), punkte: a.punkte, stufe: a.stufe }
    }
    pub fn uebernimm(&self, a: &mut Aufgabe, w: &mut Wuerfel) -> Result<(), String> {
        let mut neu = a.clone();
        neu.form_aus_zeilen(&self.zeilen, w)?;
        let t = |s: &str| s.trim().to_string();
        (neu.titel, neu.material, neu.text, neu.loesung, neu.tipp) = (t(&self.titel), t(&self.material), t(&self.text), t(&self.loesung), t(&self.tipp));
        (neu.punkte, neu.stufe) = (self.punkte, self.stufe.min(3));
        if !neu.brauchbar() { return Err("Jede Aufgabe braucht Text, Lösung und 1 bis 30 Punkte.".into()); }
        *a = neu;
        Ok(())
    }
}

/// Setzt in jede Lücke etwas ein.
fn fuelle(text: &str, mut mit: impl FnMut(usize) -> String) -> String {
    let teile: Vec<&str> = text.split("[[]]").collect();
    teile.iter().enumerate().map(|(i, t)| if i + 1 < teile.len() { format!("{t}{}", mit(i)) } else { t.to_string() }).collect()
}

/// Trennt „Die [[Zelle|Zellen]] …“ in Text mit leeren Lücken und ihre Lösungen.
fn luecken_aus(s: &str) -> (String, Vec<Vec<String>>) {
    let (mut text, mut loesungen, mut rest) = (String::new(), vec![], s);
    while let Some((vor, nach)) = rest.split_once("[[") {
        let Some((loesung, danach)) = nach.split_once("]]") else { break };
        text.push_str(vor);
        text.push_str("[[]]");
        loesungen.push(loesung.split('|').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
        rest = danach;
    }
    text.push_str(rest);
    (text, loesungen)
}

pub(crate) fn zuordnung(paare: &[(String, String)], dazu: &[String]) -> (Vec<String>, Vec<String>, Vec<usize>) {
    let (mut links, mut rechts, mut richtig) = (vec![], Vec::<String>::new(), vec![]);
    for (l, r) in paare {
        let stelle = rechts.iter().position(|x| normal(x) == normal(r)).unwrap_or_else(|| { rechts.push(r.clone()); rechts.len() - 1 });
        links.push(l.clone());
        richtig.push(stelle);
    }
    for d in dazu { if !d.trim().is_empty() && !rechts.iter().any(|x| normal(x) == normal(d)) { rechts.push(d.trim().into()); } }
    (links, rechts, richtig)
}

// ── Haupt- und Teilaufgaben ───────────────────────────────────────────────

/// Fasst Teilaufgaben zusammen: je Hauptaufgabe der Bereich ihrer Teile.
pub fn gruppen(aufgaben: &[Aufgabe]) -> Vec<std::ops::Range<usize>> {
    let mut aus: Vec<std::ops::Range<usize>> = vec![];
    for (i, a) in aufgaben.iter().enumerate() { match aus.last_mut() { Some(g) if a.teil => g.end = i + 1, _ => aus.push(i..i + 1) } }
    aus
}

/// „3“ oder „3b“, je Aufgabe.
pub fn nummern(aufgaben: &[Aufgabe]) -> Vec<String> {
    gruppen(aufgaben).into_iter().enumerate().flat_map(|(n, g)| { let mehrere = g.len() > 1; g.enumerate().map(move |(t, _)| if mehrere { format!("{}{}", n + 1, char::from(b'a' + (t % 26) as u8)) } else { (n + 1).to_string() }).collect::<Vec<_>>() }).collect()
}

// ── Was die KI liefert ────────────────────────────────────────────────────

fn paare<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, String)>, D::Error> {
    let eins = |v: &Value| -> Option<(String, String)> { match v {
        Value::Array(a) if a.len() >= 2 => Some((als_text(&a[0]), als_text(&a[1]))),
        Value::Object(o) if o.len() >= 2 => { let mut w = o.values(); Some((als_text(w.next()?), als_text(w.next()?))) }
        Value::Object(o) if o.len() == 1 => o.iter().next().map(|(k, w)| (k.trim().to_string(), als_text(w))),
        Value::String(s) => ["→", " = ", ": ", " - "].iter().find_map(|t| s.split_once(t)).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())),
        _ => None,
    } };
    Ok(match Value::deserialize(d)? { Value::Array(a) => a.iter().filter_map(eins).collect(), Value::Object(o) => o.iter().map(|(k, w)| (k.trim().to_string(), als_text(w))).collect(), _ => vec![] })
}

/// Eine Aufgabe, wie sie eine KI schreibt. `baue` prüft sie und macht eine lösbare Aufgabe daraus.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RohAufgabe {
    #[serde(deserialize_with = "text", alias = "typ")]
    pub art: String,
    #[serde(deserialize_with = "text", alias = "text", alias = "aufgabe", alias = "aussage")]
    pub frage: String,
    #[serde(deserialize_with = "texte")]
    pub richtig: Vec<String>,
    #[serde(deserialize_with = "texte")]
    pub falsch: Vec<String>,
    #[serde(deserialize_with = "paare")]
    pub paare: Vec<(String, String)>,
    #[serde(deserialize_with = "texte")]
    pub dazu: Vec<String>,
    #[serde(deserialize_with = "text", alias = "lücken", alias = "lueckentext")]
    pub luecken: String,
    #[serde(deserialize_with = "texte", alias = "schritte")]
    pub reihenfolge: Vec<String>,
    #[serde(deserialize_with = "text")]
    pub ergebnis: String,
    #[serde(deserialize_with = "text")]
    pub einheit: String,
    #[serde(deserialize_with = "texte")]
    pub erwartung: Vec<String>,
    #[serde(deserialize_with = "text", alias = "lösung", alias = "erklaerung", alias = "erklärung", alias = "musterloesung")]
    pub loesung: String,
    #[serde(deserialize_with = "text")]
    pub tipp: String,
    #[serde(deserialize_with = "punkte")]
    pub punkte: u32,
}

/// Eine Aufzählung der KI beginnt oft trotzdem mit „1.“, „a)“ oder „- “.
fn ohne_nummer(s: &str) -> String {
    let s = s.trim().trim_start_matches(['-', '•', '*']).trim();
    let k = s.find(['.', ')']).filter(|k| *k <= 2 && *k > 0 && s[*k + 1..].starts_with(' ') && (s[..*k].chars().all(|c| c.is_ascii_digit()) || s.as_bytes()[*k] == b')' && s[..*k].len() == 1));
    k.map_or(s, |k| s[k + 1..].trim()).to_string()
}

impl RohAufgabe {
    pub fn baue(self, w: &mut Wuerfel) -> Result<Aufgabe, String> {
        let mut a = Aufgabe { text: self.frage.trim().into(), loesung: self.loesung.trim().into(), tipp: self.tipp.trim().into(), ..Default::default() };
        let art = AufgabenArt::von(self.art.trim().to_lowercase().as_str()).ok_or_else(|| format!("Unbekannte Art: {}", self.art))?;
        let putzen = |v: Vec<String>| v.into_iter().map(|x| ohne_nummer(&x)).filter(|x| !x.is_empty()).collect::<Vec<_>>();
        a.form = match art {
            AufgabenArt::Frei => { a.erwartung = putzen(self.erwartung); if a.erwartung.is_empty() || a.erwartung.len() > 10 { return Err("Der Erwartungshorizont fehlt.".into()); }
                if a.loesung.is_empty() { a.loesung = a.erwartung.join("\n"); } Form::Frei }
            AufgabenArt::Wahr => {
                let ja = self.richtig.first().map(|x| normal(x)).ok_or("Es fehlt, ob die Aussage stimmt.")?;
                let stelle = if ["richtig", "wahr", "ja", "true"].contains(&ja.as_str()) { 0 } else if ["falsch", "unwahr", "nein", "false"].contains(&ja.as_str()) { 1 } else { return Err("Es fehlt, ob die Aussage stimmt.".into()) };
                Form::Auswahl { optionen: vec!["Richtig".into(), "Falsch".into()], richtig: vec![stelle], mehrere: false }
            }
            AufgabenArt::Auswahl | AufgabenArt::Mehrfach => {
                let (mut gut, mut schlecht) = (putzen(self.richtig), putzen(self.falsch));
                schlecht.retain(|s| !gut.iter().any(|g| normal(g) == normal(s)));
                let mehrere = art == AufgabenArt::Mehrfach;
                gut.truncate(if mehrere { 4 } else { 1 });
                schlecht.truncate(if mehrere { 4 } else { 3 });
                if schlecht.len() < 2 { return Err("Es fehlen falsche Antworten.".into()); }
                Form::Auswahl { richtig: (0..gut.len()).collect(), optionen: [gut, schlecht].concat(), mehrere }
            }
            AufgabenArt::Zuordnen | AufgabenArt::Beschriften => {
                let mut p: Vec<(String, String)> = self.paare.into_iter().filter(|p| !p.0.is_empty() && !p.1.is_empty()).collect();
                p.truncate(8);
                let (links, rechts, richtig) = zuordnung(&p, &self.dazu.into_iter().take(3).collect::<Vec<_>>());
                if links.len() < 3 { return Err("Zu wenige Paare.".into()); }
                Form::Zuordnen { links, rechts, richtig }
            }
            AufgabenArt::Luecken => {
                let gefuellt = [&self.luecken, &self.frage].into_iter().find_map(|t| striche_gefuellt(t, &self.loesung));
                if gefuellt.is_some() { a.loesung.clear(); if a.text.contains("___") { a.text.clear(); } }
                let quelle = if let Some(t) = gefuellt { t } else if self.luecken.contains("[[") { self.luecken } else { let t = std::mem::replace(&mut a.text, "Ergänze die Lücken.".into()); if !t.contains("[[") { return Err("Der Text hat keine Lücken.".into()); } t };
                let (text, loesungen) = luecken_aus(quelle.trim());
                if a.text.is_empty() { a.text = "Ergänze die Lücken.".into(); }
                if a.text.contains("[[") { a.text = "Ergänze die Lücken.".into(); }
                Form::Luecken { text, loesungen, woerter: vec![] }
            }
            AufgabenArt::Ordnen => { let s = putzen(self.reihenfolge); Form::Ordnen { richtig: (0..s.len()).collect(), schritte: s } }
            AufgabenArt::Rechnen => {
                let (e, h) = (self.ergebnis.trim().to_string(), self.einheit.trim().to_string());
                // „12,5 m/s“ mit Einheit im Ergebnis
                let e = if h.is_empty() { e } else { e.strip_suffix(h.as_str()).unwrap_or(&e).trim().to_string() };
                if zahl_aus(&e).is_empty() && e.split_whitespace().count() > 3 { return Err("Das Ergebnis ist keine Zahl.".into()); }
                Form::Rechnen { ergebnis: deutsche_zahl(&e), einheit: h.replace("^2", "²").replace("^3", "³") }
            }
        };
        a.punkte = a.uebliche_punkte();
        // Verrät der Tipp die Lösung, fällt er weg.
        let verraten = match &a.form { Form::Auswahl { optionen, richtig, .. } if art != AufgabenArt::Wahr => richtig.iter().any(|r| normal(&optionen[*r]).len() > 3 && normal(&a.tipp).contains(&normal(&optionen[*r]))), Form::Rechnen { ergebnis, .. } => !ergebnis.is_empty() && a.tipp.contains(ergebnis.as_str()), Form::Luecken { loesungen, .. } => loesungen.iter().flatten().any(|l| normal(l).len() > 3 && normal(&a.tipp).contains(&normal(l))), _ => false };
        if verraten { a.tipp.clear(); }
        a.mische(w);
        if !a.brauchbar() { return Err("Die Aufgabe ist unvollständig.".into()); }
        Ok(a)
    }
}

/// Eine Aufgabe zum Beschriften aus einer Grafik des Lernzettels, ohne KI: Die Kästen bekommen Nummern, die Begriffe sind zuzuordnen.
pub fn beschriften(g: &Grafik, w: &mut Wuerfel) -> Option<Aufgabe> {
    if !matches!(g.typ, GrafikTyp::Mindmap | GrafikTyp::Kreislauf | GrafikTyp::Beziehungen | GrafikTyp::Ablauf) || !g.brauchbar() || !(3..=8).contains(&g.punkte.len()) { return None; }
    if g.punkte.iter().any(|p| p.chars().count() > 60) { return None; }
    // Bei einer reinen Aufzählung um einen Begriff wäre jede Verteilung gleich richtig.
    if g.typ == GrafikTyp::Mindmap { return None; }
    let nr = |p: &str| g.punkte.iter().position(|x| x == p).map_or(p.to_string(), |i| (i + 1).to_string());
    let bild = Grafik { punkte: (1..=g.punkte.len()).map(|i| i.to_string()).collect(), kanten: g.kanten.iter().map(|k| Kante { von: nr(&k.von), zu: nr(&k.zu), text: k.text.clone() }).collect(), ..g.clone() };
    if !bild.brauchbar() { return None; }
    // Beim Kreislauf und Ablauf muss ein Anfang feststehen.
    let mut links: Vec<String> = bild.punkte.clone();
    let mut wahr: Vec<String> = g.punkte.clone();
    let mut grafik = bild;
    if matches!(g.typ, GrafikTyp::Kreislauf | GrafikTyp::Ablauf) { grafik.punkte[0] = g.punkte[0].clone(); links.remove(0); wahr.remove(0); }
    if links.len() < 2 { return None; }
    let p: Vec<(String, String)> = links.into_iter().map(|l| format!("Nummer {l}")).zip(wahr).collect();
    let (links, rechts, richtig) = zuordnung(&p, &[]);
    if rechts.len() < links.len() { return None; }
    let mut a = Aufgabe { text: "Beschrifte die Abbildung: Ordne jeder Nummer den passenden Begriff zu.".into(), stufe: 2, grafik: Some(grafik), form: Form::Zuordnen { links, rechts, richtig }, ..Default::default() };
    a.punkte = a.uebliche_punkte();
    a.mische(w);
    a.brauchbar().then_some(a)
}

/// Eine Frage aus dem Lernzettel als Aufgabe.
pub fn aus_frage(f: &crate::zettel::Frage) -> Aufgabe {
    let mut optionen = vec![f.antwort.trim().to_string()];
    for x in &f.falsch { if optionen.len() < 4 && !optionen.iter().any(|o| normal(o) == normal(x)) { optionen.push(x.trim().into()); } }
    Aufgabe { text: f.frage.clone(), punkte: 1, stufe: f.stufe.clamp(1, 3), form: Form::Auswahl { optionen, richtig: vec![0], mehrere: false }, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn baue(v: Value) -> Result<Aufgabe, String> { serde_json::from_value::<RohAufgabe>(v).unwrap().baue(&mut Wuerfel(7)) }
    fn teile(a: &Aufgabe, s: &str) -> f64 { a.pruefe(s, false).unwrap().anteil }

    #[test]
    fn auswahl_auch_mit_mehreren() {
        let a = baue(json!({"art": "mehrfach", "frage": "Was ist abiotisch?", "richtig": ["Licht", "Wasser"], "falsch": ["a) Pilze", "Tiere", "Licht"]})).unwrap();
        let Form::Auswahl { optionen, richtig, mehrere: true } = &a.form else { panic!() };
        assert_eq!((optionen.len(), richtig.len(), a.punkte), (4, 2, 2));
        assert!(optionen.contains(&"Pilze".to_string()), "Nummer ist weg");
        let falsch = (0..4).find(|i| !richtig.contains(i)).unwrap();
        assert_eq!(teile(&a, &json!(richtig).to_string()), 1.0);
        assert_eq!(teile(&a, &json!([richtig[0]]).to_string()), 0.5);
        assert_eq!(teile(&a, &json!([richtig[0], falsch]).to_string()), 0.0);
        assert_eq!(teile(&a, "[0,1,2,3]"), 0.0, "alles ankreuzen bringt nichts");
        assert_eq!(a.antworttext(&json!([falsch]).to_string()), optionen[falsch]);
        assert!(baue(json!({"art": "auswahl", "frage": "F", "richtig": ["A"], "falsch": ["B"]})).is_err());
        let w = baue(json!({"art": "wahr", "frage": "Pilze sind Pflanzen.", "richtig": "Falsch"})).unwrap();
        assert_eq!((w.art(), teile(&w, "[1]"), teile(&w, "[0]")), (AufgabenArt::Wahr, 1.0, 0.0));
    }

    #[test]
    fn zuordnen_luecken_ordnen_rechnen() {
        let a = baue(json!({"art": "zuordnen", "frage": "Entscheide", "paare": [["Licht", "abiotisch"], {"links": "Fuchs", "rechts": "biotisch"}, "Regen → abiotisch"], "dazu": ["künstlich"]})).unwrap();
        let Form::Zuordnen { links, rechts, richtig } = &a.form else { panic!() };
        assert_eq!((links.len(), rechts.len(), a.punkte), (3, 3, 2));
        assert_eq!(richtig[0], richtig[2], "rechts darf öfter vorkommen");
        assert_eq!(teile(&a, &json!(richtig).to_string()), 1.0);
        assert!(unfertig(&a, "[0,null,1]") && !unfertig(&a, "[0,0,1]") && leer("[null,null,null]"));
        assert!((teile(&a, &json!([richtig[0], null, null]).to_string()) - 1.0 / 3.0).abs() < 1e-9);

        let l = baue(json!({"art": "luecken", "frage": "Ergänze.", "luecken": "In [[Mitochondrien|Mitochondrium]] entstehen [[1200|1.200]] Teile bei [[12,5]] °C."})).unwrap();
        assert_eq!((l.luecken(), l.punkte), (3, 2));
        assert_eq!(teile(&l, r#"["die Mitochondrien","1.200","12.5"]"#), 1.0);
        assert_eq!(l.pruefe(r#"["Mitochondrein","1100",null]"#, false).unwrap().teile, [true, false, false]);
        assert_eq!(l.pruefe(r#"["Mitochondrein","1200","12,5"]"#, true).unwrap().teile, [false, true, true], "in Sprachen zählt jeder Buchstabe");
        assert!(l.loesungstext().starts_with("In Mitochondrien entstehen 1200"));

        let o = baue(json!({"art": "ordnen", "frage": "Ordne", "reihenfolge": ["1. erst", "2. dann", "3. zuletzt"]})).unwrap();
        let Form::Ordnen { richtig, .. } = &o.form else { panic!() };
        assert_eq!((teile(&o, &json!(richtig).to_string()), o.loesungstext()), (1.0, "1. erst\n2. dann\n3. zuletzt".to_string()));
        assert!(!richtig.is_sorted(), "schon sortiert wäre keine Aufgabe");

        let r = baue(json!({"art": "rechnen", "frage": "Wie schnell?", "ergebnis": "12,5 m/s", "einheit": "m/s", "tipp": "Es kommt 12,5 heraus"})).unwrap();
        assert_eq!(r.tipp, "");
        for (a, ja) in [("12,5", 1.0), ("v = 12.5 m/s", 1.0), ("12,6", 1.0), ("12", 0.0), ("125", 0.0), ("viel", 0.0)] { assert_eq!(teile(&r, a), ja, "{a}"); }
        let g = baue(json!({"art": "rechnen", "frage": "?", "ergebnis": 1200, "einheit": "J"})).unwrap();
        assert_eq!((teile(&g, "1.200"), teile(&g, "1200 J"), teile(&g, "1,2")), (1.0, 1.0, 0.0));
        let x = baue(json!({"art": "rechnen", "frage": "Löse", "ergebnis": "x = 3"})).unwrap();
        assert_eq!((teile(&x, "3"), teile(&x, "x=3"), teile(&x, "4")), (1.0, 1.0, 0.0));
    }

    #[test]
    fn freies_und_eingelesenes_wertet_die_ki() {
        let a = baue(json!({"art": "frei", "frage": "Erkläre", "erwartung": ["1. eins", "zwei"], "lösung": "Muster"})).unwrap();
        assert_eq!((a.punkte, a.pruefe("Text", false), a.pruefe(" ", false)), (2, None, Some(Geprueft::default())));
        let z = baue(json!({"art": "zuordnen", "frage": "Z", "paare": [["a", "1"], ["b", "2"], ["c", "3"]]})).unwrap();
        assert_eq!(z.pruefe("a gehört zu 1", false), None, "von Hand geschrieben");
        assert_eq!(z.antworttext("a gehört zu 1"), "a gehört zu 1");
    }

    #[test]
    fn ohne_loesung_verraet_nichts() {
        for v in [json!({"art": "auswahl", "frage": "F", "richtig": ["A"], "falsch": ["B", "C"], "loesung": "GEHEIM"}), json!({"art": "luecken", "frage": "F", "luecken": "x [[GEHEIM]]"}), json!({"art": "rechnen", "frage": "F", "ergebnis": "777"}),
            json!({"art": "ordnen", "frage": "F", "reihenfolge": ["a", "b", "c"]}), json!({"art": "frei", "frage": "F", "erwartung": ["GEHEIM"]}), json!({"art": "zuordnen", "frage": "F", "paare": [["a", "1"], ["b", "2"], ["c", "3"]]})] {
            let mut a = baue(v).unwrap();
            a.ohne_loesung();
            let s = serde_json::to_string(&a).unwrap();
            assert!(!s.contains("GEHEIM") && !s.contains("777") && (s.contains("\"richtig\":[]") || !s.contains("richtig")), "{s}");
        }
    }

    #[test]
    fn punkte_und_nummern() {
        let a = Aufgabe { punkte: 3, ..Default::default() };
        assert_eq!((a.punkte_fuer(1.0), a.punkte_fuer(0.95), a.punkte_fuer(0.5), a.punkte_fuer(0.0)), (3.0, 2.5, 1.5, 0.0));
        let t = |teil| Aufgabe { teil, ..Default::default() };
        let l = [t(false), t(false), t(true), t(true), t(false)];
        assert_eq!(gruppen(&l), [0..1, 1..4, 4..5]);
        assert_eq!(nummern(&l), ["1", "2a", "2b", "2c", "3"]);
        // Eine erste Aufgabe, die sich „Teil“ nennt, geht nicht verloren.
        assert_eq!(nummern(&[t(true)]), ["1"]);
    }

    #[test]
    fn von_hand_aendern() {
        let mut w = Wuerfel(3);
        for v in [json!({"art": "auswahl", "frage": "F", "richtig": ["A"], "falsch": ["B", "C"]}), json!({"art": "zuordnen", "frage": "F", "paare": [["a", "1"], ["b", "2"], ["c", "1"]], "dazu": ["3"]}), json!({"art": "luecken", "frage": "F", "luecken": "x [[a|b]] y"}),
            json!({"art": "ordnen", "frage": "F", "reihenfolge": ["a", "b", "c"]}), json!({"art": "rechnen", "frage": "F", "ergebnis": "3", "einheit": "m"}), json!({"art": "frei", "frage": "F", "erwartung": ["x"]})] {
            let mut a = baue(v).unwrap();
            let (vorher, zeilen) = (a.clone(), a.form_als_zeilen());
            a.form_aus_zeilen(&zeilen, &mut w).unwrap();
            assert_eq!(a, vorher, "unverändert bleibt unverändert");
        }
        let mut a = baue(json!({"art": "zuordnen", "frage": "F", "paare": [["a", "1"], ["b", "2"], ["c", "3"]]})).unwrap();
        a.form_aus_zeilen("a = 2\nb = 2\n= 9", &mut w).unwrap();
        assert_eq!(a.loesungstext(), "a → 2\nb → 2");
        assert!(a.form_aus_zeilen("a = 2", &mut w).is_err());
    }

    #[test]
    fn grafik_zum_beschriften() {
        let g = Grafik { typ: GrafikTyp::Kreislauf, titel: "Wasser".into(), punkte: vec!["Verdunsten".into(), "Wolken".into(), "Regen".into(), "Fluss".into()], ..Default::default() };
        let a = beschriften(&g, &mut Wuerfel(1)).unwrap();
        assert_eq!((a.art(), a.grafik.as_ref().unwrap().punkte.clone()), (AufgabenArt::Beschriften, vec!["Verdunsten".to_string(), "2".into(), "3".into(), "4".into()]));
        assert_eq!(a.loesungstext(), "Nummer 2 → Wolken\nNummer 3 → Regen\nNummer 4 → Fluss");
        assert!(beschriften(&Grafik { typ: GrafikTyp::Mindmap, mitte: "M".into(), ..g }, &mut Wuerfel(1)).is_none());
    }

    #[test]
    fn zahlen_stehen_deutsch_da() {
        for (a, b) in [("20.0", "20"), ("2.5", "2,5"), ("0.40", "0,40"), ("1.500", "1.500"), ("3,5", "3,5"), ("-4.0", "-4"), ("x.5", "x.5")] { assert_eq!(deutsche_zahl(a), b); }
    }

    #[test]
    fn striche_werden_zu_luecken() {
        let a = baue(json!({"art": "luecken", "frage": "Ergänze.", "luecken": "Léa ___ (attendre) le bus. Elle ____ tôt.", "loesung": "a attendu|est partie"})).unwrap();
        let Form::Luecken { text, loesungen, .. } = &a.form else { panic!() };
        assert_eq!((text.as_str(), loesungen.len(), a.loesung.as_str()), ("Léa [[]] (attendre) le bus. Elle [[]] tôt.", 2, ""));
        assert_eq!(loesungen[1], ["est partie"]);
        assert!(baue(json!({"art": "luecken", "frage": "Ergänze.", "luecken": "Léa ___ le bus.", "loesung": "a|b"})).is_err(), "Zahl der Lücken passt nicht");
    }
}
