//! Lernpfad: teilt den Stoff in Lerneinheiten und legt sie auf die Tage bis zur Prüfung. Rechnet ohne KI.
//!
//! Jede Einheit besteht aus Stationen: lesen, Karten, Quiz, dazwischen Wiederholungen. Der Plan steht fest, bis sich
//! Stoff oder Anzahl ändern. Begonnene und geschaffte Einheiten bleiben dabei, wie sie sind, nur der Rest wird neu verteilt.
//! Die Tage dazu werden jedes Mal neu berechnet. Verpasstes rückt dadurch von selbst nach.
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Eine Frage, eindeutig über Zettel hinweg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FrageRef {
    pub zettel: i64,
    pub frage: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SchrittRef {
    pub zettel: i64,
    pub schritt: u32,
}

/// Was ein Kapitel zum Pfad beiträgt.
#[derive(Clone, Debug)]
pub struct Stoff {
    pub zettel: i64,
    /// Lesezeit je Erklärschritt in Minuten.
    pub lesen: Vec<u32>,
    /// (Frage, Stufe, Erklärschritt)
    pub fragen: Vec<(u32, u8, u32)>,
}

/// Karteikasten: Fach 0 = neu oder zuletzt falsch, jedes „richtig“ rückt eins weiter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kartenstand {
    pub fach: u8,
    pub zuletzt: Option<NaiveDate>,
}

pub const HOECHSTES_FACH: u8 = 4;

impl Kartenstand {
    pub fn nach_antwort(self, richtig: bool, heute: NaiveDate) -> Self {
        // Am selben Tag rückt eine Karte nur einmal vor, sonst wäre Auswendiglernen am Stück genug.
        let schon_heute = self.zuletzt == Some(heute) && self.fach > 0;
        let fach = match (richtig, schon_heute) {
            (false, _) => 0,
            (true, true) => self.fach,
            (true, false) => (self.fach + 1).min(HOECHSTES_FACH),
        };
        Self { fach, zuletzt: Some(heute) }
    }

    /// Selbst eingeschätzt: 1 nochmal, 2 schwer (bleibt stehen), 3 gut, 4 einfach (rückt zwei vor).
    pub fn nach_bewertung(self, bewertung: u8, heute: NaiveDate) -> Self {
        let mut neu = self.nach_antwort(bewertung > 1, heute);
        if bewertung == 2 { neu.fach = self.fach.max(1); }
        if bewertung == 4 && neu.fach > self.fach { neu.fach = (neu.fach + 1).min(HOECHSTES_FACH); }
        neu
    }

    pub fn faellig(self, heute: NaiveDate) -> bool {
        let pause = [1, 1, 2, 4, 7][self.fach.min(HOECHSTES_FACH) as usize];
        self.zuletzt.is_none_or(|z| z + Days::new(pause) <= heute)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub gelesen: BTreeSet<SchrittRef>,
    pub karten: BTreeMap<FrageRef, Kartenstand>,
}

/// Höchste Stufe, die zur Zielnote gehört, nötiges Kartenfach und Wiederholungen je Tag.
fn anspruch(ziel: u8) -> (u8, u8, usize) {
    match ziel {
        0 | 1 => (3, 3, 18),
        2 => (3, 2, 14),
        3 => (2, 2, 10),
        _ => (1, 2, 8),
    }
}

/// Ein Erklärschritt mit den Fragen, die zum Ziel gehören, das Leichte zuerst.
#[derive(Clone, Debug, PartialEq)]
pub struct Schritt { pub schritt: SchrittRef, pub lesen: u32, pub fragen: Vec<FrageRef> }

pub fn schritte(stoff: &[Stoff], ziel: u8) -> Vec<Schritt> {
    let (stufe, _, _) = anspruch(ziel);
    let mut aus = vec![];
    for s in stoff {
        let mut fragen: Vec<_> = s.fragen.iter().filter(|f| f.1 <= stufe).collect();
        fragen.sort_by_key(|f| (f.1, f.0));
        let anzahl = s.lesen.len().max(1) as u32;
        for n in 0..anzahl {
            let teil = fragen.iter().filter(|f| f.2.min(anzahl - 1) == n);
            aus.push(Schritt { schritt: SchrittRef { zettel: s.zettel, schritt: n }, lesen: s.lesen.get(n as usize).copied().unwrap_or(1).max(1), fragen: teil.map(|f| FrageRef { zettel: s.zettel, frage: f.0 }).collect() });
        }
    }
    aus
}

// ── Lerneinheiten ─────────────────────────────────────────────────────────

/// Mehr Einheiten lassen sich nicht planen.
pub const HOECHSTENS_EINHEITEN: u32 = 20;

/// Eine Lerneinheit. Ohne Schritte wiederholt sie nur, was vorher dran war.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Einheit { pub nr: u32, pub schritte: Vec<SchrittRef> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StationsArt {
    /// Was heute zu wiederholen ist. Geht vor allem Neuen, zählt nicht zu den festen Stationen.
    Heute,
    Wiederholen,
    Lesen,
    Karten,
    Quiz,
    Pruefen,
    /// Die Probearbeit.
    Aufgaben,
}

impl StationsArt {
    pub const ALLE: [Self; 7] = [Self::Heute, Self::Wiederholen, Self::Lesen, Self::Karten, Self::Quiz, Self::Pruefen, Self::Aufgaben];
    pub fn kuerzel(self) -> &'static str {
        match self { Self::Heute => "heute", Self::Wiederholen => "wiederholen", Self::Lesen => "lesen", Self::Karten => "karten", Self::Quiz => "quiz", Self::Pruefen => "pruefen", Self::Aufgaben => "aufgaben" }
    }
    pub fn aus(s: &str) -> Option<Self> { Self::ALLE.into_iter().find(|x| x.kuerzel() == s) }
    /// Hier gibt es Sterne nach dem ersten Versuch, und zwei Drittel müssen stimmen.
    pub fn mit_sternen(self) -> bool { matches!(self, Self::Quiz | Self::Pruefen) }
}

/// Teilt eine Liste in gleich große, aufeinanderfolgende Stücke. Gibt es mehr Stücke als Einträge, bleiben die letzten leer.
fn stuecke(l: &[SchrittRef], n: usize) -> Vec<Vec<SchrittRef>> {
    let teile = n.min(l.len());
    (0..teile).map(|i| l[i * l.len() / teile..(i + 1) * l.len() / teile].to_vec()).chain((teile..n).map(|_| vec![])).collect()
}

/// Einheiten, die beim Umplanen bleiben: begonnene und geschaffte, soweit ihr Stoff noch da ist.
fn bleibende(alle: &[SchrittRef], alt: &[Einheit], begonnen: &BTreeSet<u32>, gelesen: &BTreeSet<SchrittRef>) -> Vec<Einheit> {
    alt.iter().filter_map(|e| {
        let da: Vec<_> = e.schritte.iter().copied().filter(|s| alle.contains(s)).collect();
        let fertig = !da.is_empty() && da.iter().all(|s| gelesen.contains(s));
        ((begonnen.contains(&e.nr) || fertig) && (e.schritte.is_empty() || !da.is_empty())).then_some(Einheit { nr: e.nr, schritte: da })
    }).collect()
}

/// So wenige Einheiten sind noch möglich, ohne dass Geschafftes verloren geht.
pub fn mindestens(alle: &[SchrittRef], alt: &[Einheit], begonnen: &BTreeSet<u32>, gelesen: &BTreeSet<SchrittRef>) -> u32 {
    let bleibt = bleibende(alle, alt, begonnen, gelesen);
    let offen = alle.iter().any(|s| !gelesen.contains(s) && !bleibt.iter().any(|e| e.schritte.contains(s)));
    (bleibt.len() as u32 + u32::from(offen)).max(1)
}

/// Der Plan mit `anzahl` Einheiten. Was schon gelernt ist, aber in keiner Einheit steht (ältere Pfade), wird zu geschafften Einheiten am Anfang.
pub fn plane(alle: &[SchrittRef], alt: &[Einheit], begonnen: &BTreeSet<u32>, gelesen: &BTreeSet<SchrittRef>, anzahl: u32) -> Vec<Einheit> {
    if alle.is_empty() { return vec![]; }
    let anzahl = anzahl.clamp(1, HOECHSTENS_EINHEITEN) as usize;
    let bleibt = bleibende(alle, alt, begonnen, gelesen);
    let frei: Vec<_> = alle.iter().copied().filter(|s| !bleibt.iter().any(|e| e.schritte.contains(s))).collect();
    let (gekonnt, offen): (Vec<_>, Vec<_>) = frei.into_iter().partition(|s| gelesen.contains(s));
    let mut nr = alt.iter().map(|e| e.nr).chain(begonnen.iter().copied()).max().unwrap_or(0);
    let mut neue = |teile: Vec<Vec<SchrittRef>>| teile.into_iter().map(|schritte| { nr += 1; Einheit { nr, schritte } }).collect::<Vec<_>>();
    // Schon Gelerntes in etwa so großen Stücken wie der Rest.
    let platz = anzahl.saturating_sub(bleibt.len() + usize::from(!offen.is_empty()));
    let geschafft = if gekonnt.is_empty() { 0 } else { (anzahl * gekonnt.len()).div_ceil(alle.len()).min(platz).clamp(1, gekonnt.len()) };
    let mut plan = neue(stuecke(&gekonnt, geschafft));
    plan.extend(bleibt);
    let rest = anzahl.saturating_sub(plan.len()).max(usize::from(!offen.is_empty()));
    plan.extend(neue(stuecke(&offen, rest)));
    plan
}

/// Die festen Stationen einer Einheit. `stelle`: der wievielte Platz im Plan, ab 0. `frueher`: Es gibt schon Fragen zum Wiederholen.
pub fn stationen(e: &Einheit, stelle: usize, fragen: bool, frueher: bool) -> Vec<StationsArt> {
    use StationsArt::*;
    if e.schritte.is_empty() { return if frueher { vec![Wiederholen, Pruefen] } else { vec![] }; }
    let mut l = vec![];
    // Jede zweite Einheit ab der dritten beginnt mit einem Blick zurück.
    if frueher && stelle >= 2 && stelle.is_multiple_of(2) { l.push(Wiederholen); }
    l.push(Lesen);
    if fragen { l.extend([Karten, Quiz]); }
    l
}

pub const KARTEN_JE_STATION: usize = 12;
pub const FRAGEN_JE_QUIZ: usize = 10;
/// So viele alte Fragen kommen in jedem Quiz dazu.
pub const AUFFRISCHEN: usize = 3;
pub const FRAGEN_ZUM_WIEDERHOLEN: usize = 8;
pub const FRAGEN_ZUM_PRUEFEN: usize = 12;

/// Fragen für eine Station: reihum aus jedem Schritt, damit nichts fehlt. Bei sehr vielen Schritten aus jedem eine, höchstens 20.
pub fn reihum(je_schritt: &[&[FrageRef]], hoechstens: usize) -> Vec<FrageRef> {
    let mit = je_schritt.iter().filter(|f| !f.is_empty()).count();
    let laengste = je_schritt.iter().map(|f| f.len()).max().unwrap_or(0);
    (0..laengste).flat_map(|i| je_schritt.iter().filter_map(move |f| f.get(i).copied())).take(hoechstens.max(mit).min(20)).collect()
}

/// Geschätzte Dauer einer Station in Minuten.
pub fn minuten(art: StationsArt, lesen: u32, fragen: usize) -> u32 {
    let f = fragen as u32;
    match art { StationsArt::Lesen => lesen.max(1), StationsArt::Karten => (f * 2).div_ceil(5).max(1), StationsArt::Aufgaben => 45, _ => (f * 3).div_ceil(5).max(1) }
}

/// Lernzeit für diese Schritte: lesen, Karten und Quiz.
pub fn lernzeit(s: &[&Schritt]) -> u32 {
    let je: Vec<&[FrageRef]> = s.iter().map(|s| &s.fragen[..]).collect();
    let (k, q) = (reihum(&je, KARTEN_JE_STATION).len(), reihum(&je, FRAGEN_JE_QUIZ).len());
    let lesen = minuten(StationsArt::Lesen, s.iter().map(|s| s.lesen).sum(), 0);
    lesen + if k == 0 { 0 } else { minuten(StationsArt::Karten, 0, k) + minuten(StationsArt::Quiz, 0, q) }
}

/// Tage zum Lernen. Die letzten vor der Prüfung gehören dem Wiederholen, wenn genug Zeit bleibt. Am Tag selbst bleibt nur heute.
fn lerntage(tage: i64) -> usize {
    let puffer = match tage { ..=3 => 0, 4..=7 => 1, _ => 2 };
    (tage - puffer).max(1) as usize
}

/// Wie viele Einheiten zum Stoff, zur Lernzeit am Tag und zur Prüfung passen. `tage`: bis zur Prüfung, ohne Termin leer.
pub fn vorschlag(s: &[Schritt], minuten_am_tag: u32, tage: Option<i64>) -> u32 {
    if s.is_empty() { return 1; }
    // Einzeln gerechnet, denn in kleinen Einheiten kommt jede Frage dran.
    let gesamt: u32 = s.iter().map(|s| lernzeit(&[s])).sum();
    let nach_zeit = gesamt.div_ceil(minuten_am_tag.max(5)).max(1);
    // Ist die Prüfung bald, sind es trotzdem bis zu drei kurze Einheiten statt einer langen.
    let platz = tage.map_or(usize::MAX, |t| lerntage(t).max(3)).min(s.len()).min(HOECHSTENS_EINHEITEN as usize) as u32;
    nach_zeit.max(3).min(platz)
}

/// Die Tage der noch offenen Einheiten. Heute schon geschaffte verbrauchen ihren Platz, damit nach jeder Einheit nicht gleich die nächste „heute“ heißt.
pub fn tage(offen: usize, heute_geschafft: usize, heute: NaiveDate, pruefung: Option<NaiveDate>) -> Vec<NaiveDate> {
    let alle = offen + heute_geschafft;
    // Eine Einheit am Tag, solange die Tage reichen, sonst gleichmäßig verteilt.
    let platz = pruefung.map_or(alle, |p| { let t = (p - heute).num_days(); lerntage(t).max(alle.min(t.max(0) as usize)) }).max(1);
    (heute_geschafft..alle).map(|i| heute + Days::new(if alle <= platz { i } else { i * platz / alle } as u64)).collect()
}

// ── Wiederholen ───────────────────────────────────────────────────────────

/// Fragen zu schon Gelerntem, die heute fällig sind: Schwieriges und lange nicht Geübtes zuerst. Am Tag der Prüfung und danach leer.
pub fn faellige(stoff: &[Stoff], stand: &Stand, ziel: u8, heute: NaiveDate, pruefung: NaiveDate) -> Vec<FrageRef> {
    let tage = (pruefung - heute).num_days();
    if tage <= 0 { return vec![]; }
    let (_, soll, je_tag) = anspruch(ziel);
    let mut wieder: Vec<_> = schritte(stoff, ziel).into_iter()
        .filter(|s| stand.gelesen.contains(&s.schritt))
        .flat_map(|s| s.fragen)
        .map(|f| (stand.karten.get(&f).copied().unwrap_or_default(), f))
        .filter(|(k, _)| k.faellig(heute) && k.fach < soll)
        .collect();
    wieder.sort_by_key(|(k, f)| (k.fach, k.zuletzt, *f));
    // Liegt mehr an, als bis zur Prüfung in das Tagesmaß passt, wird das Maß größer.
    let menge = je_tag.max(wieder.len().div_ceil(tage as usize));
    wieder.into_iter().take(menge).map(|x| x.1).collect()
}

/// Station geschafft? Zwei Drittel beim ersten Versuch richtig; alles andere muss danach noch richtig beantwortet sein.
pub fn verstanden(richtig: u32, gesamt: u32) -> bool { richtig * 3 >= gesamt * 2 }

/// Sterne für eine Station nach dem ersten Versuch; 0 heißt: noch nicht geschafft.
pub fn sterne(richtig: u32, gesamt: u32) -> u8 {
    if !verstanden(richtig, gesamt) { 0 } else if richtig >= gesamt { 3 } else if richtig * 5 >= gesamt * 4 { 2 } else { 1 }
}

/// Fragen aus früheren Stationen zum Festigen: je Station eine, was am schlechtesten sitzt und am längsten her ist, zuerst.
/// Andere Kapitel gehen vor, damit sich die Themen mischen.
pub fn auffrischen(frueher: &[(SchrittRef, Vec<FrageRef>)], kapitel: i64, karten: &BTreeMap<FrageRef, Kartenstand>, heute: NaiveDate, hoechstens: usize) -> Vec<FrageRef> {
    let wert = |f: &FrageRef| { let k = karten.get(f).copied().unwrap_or_default(); (k.zuletzt == Some(heute) && k.fach > 0, k.fach, k.zuletzt, *f) };
    let mut runden: Vec<_> = frueher.iter().flat_map(|(s, fragen)| {
        let mut f: Vec<_> = fragen.iter().map(wert).collect();
        f.sort();
        f.into_iter().enumerate().map(move |(runde, w)| (runde, s.zettel == kapitel, w))
    }).collect();
    runden.sort();
    runden.into_iter().take(hoechstens).map(|x| x.2.3).collect()
}


// ── Meilensteine ──────────────────────────────────────────────────────────

/// Kleine Belohnungen auf dem Weg: (ab so vielen Einheiten, Name). Ein kurzer Plan hat weniger davon.
pub fn meilensteine(einheiten: u32) -> Vec<(u32, &'static str)> {
    let mut l = vec![(1, "Guter Start")];
    if einheiten >= 4 { l.push((einheiten.div_ceil(2), "Halbzeit")); }
    if einheiten >= 2 { l.push((einheiten, "Alles gelernt")); }
    l
}

// ── Themen finden ─────────────────────────────────────────────────────────

const FUELLWOERTER: [&str; 34] = ["der", "die", "das", "den", "dem", "des", "ein", "eine", "einer", "eines", "und", "oder", "von", "vom", "zum", "zur", "mit", "bei", "für", "fuer", "auf", "aus", "über", "ueber", "unter", "nach", "als", "ist", "sind", "wie", "was", "thema", "themen", "kapitel"];

/// Wörter mit Bedeutung, klein geschrieben.
pub fn stichworte(t: &str) -> Vec<String> {
    t.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| w.chars().count() >= 3 && !FUELLWOERTER.contains(&w.as_str())).collect()
}

/// Dasselbe Wort, auch mit anderer Endung: „Gleichung“ und „Gleichungen“.
fn verwandt(a: &str, b: &str) -> bool {
    if a == b { return true; }
    let gleich = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let (kurz, lang) = { let (x, y) = (a.chars().count(), b.chars().count()); (x.min(y), x.max(y)) };
    gleich >= 5 && gleich + 2 >= kurz && gleich + 4 >= lang
}

/// Meint ein selbst eingetipptes Thema dieses Kapitel? Alle Stichworte der einen Seite müssen auf der anderen vorkommen.
pub fn meint(wunsch: &str, thema: &str) -> bool {
    let (w, t) = (stichworte(wunsch), stichworte(thema));
    let alle = |a: &[String], b: &[String]| !a.is_empty() && a.iter().all(|x| b.iter().any(|y| verwandt(x, y)));
    alle(&w, &t) || alle(&t, &w)
}

/// Kommt das Thema in einem Text vor? Mindestens drei Viertel seiner Stichworte müssen dort stehen.
pub fn kommt_vor(thema: &str, worte: &BTreeSet<String>) -> bool {
    let t = stichworte(thema);
    let da = t.iter().filter(|x| worte.contains(*x) || worte.iter().any(|y| verwandt(x, y))).count();
    !t.is_empty() && da * 4 >= t.len() * 3
}

/// Zeilen, die wie Überschriften aussehen: kurz, ohne Satzzeichen am Ende. Als Vorschläge für Themen.
pub fn ueberschriften(text: &str, hoechstens: usize) -> Vec<String> {
    let mut aus = Vec::<String>::new();
    for z in text.lines() {
        let z = z.trim_start_matches(|c: char| !c.is_alphabetic()).trim_end_matches([':', ' ', '\t', '#', '*']).trim();
        let worte = z.split_whitespace().count();
        let laenge = z.chars().count();
        if !(4..=60).contains(&laenge) || worte > 6 || z.ends_with(['.', ',', ';', '?', '!']) || !z.starts_with(char::is_uppercase) || stichworte(z).is_empty() { continue; }
        if aus.iter().any(|a| a.eq_ignore_ascii_case(z)) { continue; }
        aus.push(z.into());
        if aus.len() == hoechstens { break; }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(t: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2027, 1, t).unwrap() }
    fn stoff() -> Vec<Stoff> {
        (1..=3).map(|z| Stoff { zettel: z, lesen: vec![2; 4], fragen: (0..24).map(|f| (f, (f / 8 + 1) as u8, f % 4)).collect() }).collect()
    }
    fn refs() -> Vec<SchrittRef> { schritte(&stoff(), 2).iter().map(|s| s.schritt).collect() }
    fn nichts() -> (BTreeSet<u32>, BTreeSet<SchrittRef>) { (BTreeSet::new(), BTreeSet::new()) }
    fn zahl(p: &[Einheit]) -> Vec<usize> { p.iter().map(|e| e.schritte.len()).collect() }

    #[test]
    fn jeder_schritt_steht_genau_einmal_im_plan() {
        let (b, g) = nichts();
        for n in 1..=20 {
            let p = plane(&refs(), &[], &b, &g, n);
            assert_eq!(p.len(), n as usize);
            assert_eq!(p.iter().flat_map(|e| e.schritte.clone()).collect::<Vec<_>>(), refs(), "{n} Einheiten");
        }
        assert_eq!(zahl(&plane(&refs(), &[], &b, &g, 5)), [2, 2, 3, 2, 3]);
        assert_eq!(zahl(&plane(&refs(), &[], &b, &g, 14))[11..], [1, 0, 0], "mehr Einheiten als Schritte: am Ende nur wiederholen");
        assert_eq!(plane(&refs(), &[], &b, &g, 99).len(), 20);
        assert!(plane(&[], &[], &b, &g, 3).is_empty());
    }

    #[test]
    fn umplanen_behaelt_geschafftes_und_begonnenes() {
        let (_, mut g) = nichts();
        let p = plane(&refs(), &[], &BTreeSet::new(), &g, 6);
        g.extend(&p[0].schritte);
        // Einheit 1 geschafft, Einheit 2 begonnen.
        let b = BTreeSet::from([p[0].nr, p[1].nr]);
        assert_eq!(mindestens(&refs(), &p, &b, &g), 3);
        for n in [1, 3, 4, 10, 20] {
            let q = plane(&refs(), &p, &b, &g, n);
            assert_eq!(q[..2], p[..2], "{n} Einheiten");
            assert_eq!(q.len(), n.max(3) as usize);
            assert_eq!(q.iter().flat_map(|e| e.schritte.clone()).collect::<BTreeSet<_>>().len(), 12);
            let nummern: BTreeSet<_> = q.iter().map(|e| e.nr).collect();
            assert_eq!(nummern.len(), q.len(), "Nummern sind eindeutig");
            assert!(q[2..].iter().all(|e| e.nr > p[5].nr), "alte Nummern werden nicht neu vergeben");
        }
        // Neuer Stoff kommt dazu, alter fällt weg.
        let mut mehr = refs();
        mehr.push(SchrittRef { zettel: 9, schritt: 0 });
        assert_eq!(plane(&mehr, &p, &b, &g, 6)[..2], p[..2]);
        let ohne: Vec<_> = refs().into_iter().filter(|s| s.zettel != 1).collect();
        assert!(plane(&ohne, &p, &b, &g, 6).iter().all(|e| e.schritte.iter().all(|s| s.zettel != 1)));
    }

    #[test]
    fn alte_pfade_behalten_ihren_stand() {
        // Vor den Einheiten stand nur da, welche Schritte gelernt sind.
        let g: BTreeSet<_> = refs().into_iter().take(5).collect();
        let p = plane(&refs(), &[], &BTreeSet::new(), &g, 6);
        assert_eq!(p.len(), 6);
        let fertig = p.iter().filter(|e| !e.schritte.is_empty() && e.schritte.iter().all(|s| g.contains(s))).count();
        assert_eq!(fertig, 3);
        assert_eq!(p[..3].iter().flat_map(|e| e.schritte.clone()).collect::<BTreeSet<_>>(), g);
        let alle: BTreeSet<_> = refs().into_iter().collect();
        assert_eq!(plane(&refs(), &[], &BTreeSet::new(), &alle, 6).len(), 6, "alles geschafft");
    }

    #[test]
    fn einheiten_fallen_auf_passende_tage() {
        let t = |offen, geschafft, bis: Option<u32>| tage(offen, geschafft, tag(1), bis.map(tag)).iter().map(chrono::Datelike::day).collect::<Vec<_>>();
        assert_eq!(t(3, 0, None), [1, 2, 3]);
        assert_eq!(t(2, 1, None), [2, 3], "nach der heutigen geht es morgen weiter");
        assert_eq!(t(3, 0, Some(4)), [1, 2, 3], "am Tag der Prüfung wird nichts Neues mehr gelernt");
        assert_eq!(t(3, 0, Some(15)), [1, 2, 3]);
        assert_eq!(t(4, 0, Some(3)), [1, 1, 2, 2]);
        assert_eq!(t(3, 0, Some(1)), [1, 1, 1], "Prüfung heute");
        for bis in 2..=28 { for n in 1..=20 { assert!(t(n, 0, Some(bis)).iter().all(|d| *d < bis), "{n} Einheiten bis {bis}"); } }
    }

    #[test]
    fn vorschlag_passt_zu_zeit_und_stoff() {
        let s = schritte(&stoff(), 2);
        assert_eq!(vorschlag(&s, 20, Some(0)), 3);
        assert_eq!(vorschlag(&s, 20, Some(3)), 3);
        assert!(vorschlag(&s, 10, Some(20)) > vorschlag(&s, 30, Some(20)));
        assert_eq!(vorschlag(&s[..1], 20, Some(9)), 1, "ein Schritt, eine Einheit");
        assert!(vorschlag(&s, 5, None) <= 12);
        assert_eq!(vorschlag(&[], 5, None), 1);
    }

    #[test]
    fn stationen_einer_einheit() {
        use StationsArt::*;
        let e = Einheit { nr: 1, schritte: refs()[..2].to_vec() };
        assert_eq!(stationen(&e, 0, true, false), [Lesen, Karten, Quiz]);
        assert_eq!(stationen(&e, 1, true, true), [Lesen, Karten, Quiz]);
        assert_eq!(stationen(&e, 2, true, true), [Wiederholen, Lesen, Karten, Quiz]);
        assert_eq!(stationen(&e, 0, false, false), [Lesen], "ohne Fragen nur lesen");
        assert_eq!(stationen(&Einheit { nr: 2, schritte: vec![] }, 3, false, true), [Wiederholen, Pruefen]);
        for a in StationsArt::ALLE { assert_eq!(StationsArt::aus(a.kuerzel()), Some(a)); }
    }

    #[test]
    fn fragen_kommen_reihum() {
        let f = |z, n: std::ops::Range<u32>| n.map(|frage| FrageRef { zettel: z, frage }).collect::<Vec<_>>();
        let (a, b) = (f(1, 0..5), f(2, 0..2));
        assert_eq!(reihum(&[&a, &b], 4), [a[0], b[0], a[1], b[1]]);
        assert_eq!(reihum(&[&a, &b], 99).len(), 7);
        let viele: Vec<Vec<FrageRef>> = (0..15).map(|z| f(z, 0..3)).collect();
        assert_eq!(reihum(&viele.iter().map(|v| &v[..]).collect::<Vec<_>>(), 10).len(), 15, "jeder Schritt kommt vor");
    }

    #[test]
    fn faellig_ist_nur_gelerntes() {
        let mut s = Stand::default();
        assert!(faellige(&stoff(), &s, 2, tag(1), tag(15)).is_empty());
        s.gelesen.insert(refs()[0]);
        let alle = faellige(&stoff(), &s, 2, tag(1), tag(15));
        assert_eq!(alle.len(), 6);
        for f in &alle { s.karten.insert(*f, Kartenstand::default().nach_antwort(*f != alle[3], tag(1))); }
        assert!(faellige(&stoff(), &s, 2, tag(1), tag(15)).is_empty(), "heute schon geübt");
        assert_eq!(faellige(&stoff(), &s, 2, tag(2), tag(15))[0], alle[3], "Falsches zuerst");
        assert!(faellige(&stoff(), &s, 2, tag(15), tag(15)).is_empty());
        assert!(faellige(&stoff(), &s, 4, tag(2), tag(15)).len() < 6, "bescheidenes Ziel, weniger Fragen");
    }

    #[test]
    fn themen_werden_erkannt() {
        assert!(meint("Quadratische Funktion", "Quadratische Funktionen"));
        assert!(meint("fotosynthese", "Die Fotosynthese"));
        assert!(meint("Industrialisierung in England", "Industrialisierung"));
        assert!(!meint("Lineare Funktionen", "Quadratische Funktionen"));
        assert!(!meint("Zellatmung", "Zellteilung"));
        assert!(!meint("die", "Die Zelle") && !meint("", "Zelle"));
        let text = "Themen der Arbeit:\n1. Quadratische Funktionen\n- Scheitelpunktform\nWir haben gelernt, dass man das so macht.\n\n1. Quadratische Funktionen";
        let worte: BTreeSet<_> = stichworte(text).into_iter().collect();
        assert!(kommt_vor("Quadratische Funktionen", &worte) && !kommt_vor("Zellteilung und Zellzyklus", &worte));
        assert_eq!(ueberschriften(text, 5), ["Themen der Arbeit", "Quadratische Funktionen", "Scheitelpunktform"]);
    }

    #[test]
    fn meilensteine_passen_zur_laenge() {
        let ab = |n| meilensteine(n).iter().map(|m| m.0).collect::<Vec<_>>();
        assert_eq!((ab(1), ab(3), ab(7)), (vec![1], vec![1, 3], vec![1, 4, 7]));
    }

    #[test]
    fn selbst_bewerten() {
        let k = |fach| Kartenstand { fach, zuletzt: Some(tag(1)) };
        assert_eq!([1, 2, 3, 4].map(|b| k(2).nach_bewertung(b, tag(3)).fach), [0, 2, 3, 4]);
        assert_eq!([1, 2, 3, 4].map(|b| k(0).nach_bewertung(b, tag(3)).fach), [0, 1, 1, 2]);
        assert_eq!(k(2).nach_bewertung(4, tag(1)).fach, 2, "am selben Tag nur einmal");
    }

    #[test]
    fn sterne_und_alte_themen() {
        assert_eq!([(5, 5), (4, 5), (4, 6), (3, 6), (0, 0)].map(|(r, g)| sterne(r, g)), [3, 2, 1, 0, 3]);
        let s = |zettel, schritt| SchrittRef { zettel, schritt };
        let f = |zettel, frage| FrageRef { zettel, frage };
        let frueher = [(s(1, 0), vec![f(1, 0), f(1, 1)]), (s(1, 1), vec![f(1, 2)]), (s(2, 0), vec![f(2, 0), f(2, 1)])];
        let karten = BTreeMap::from([(f(1, 0), Kartenstand { fach: 2, zuletzt: Some(tag(1)) }), (f(1, 1), Kartenstand { fach: 0, zuletzt: Some(tag(2)) }), (f(2, 0), Kartenstand { fach: 1, zuletzt: Some(tag(3)) }), (f(2, 1), Kartenstand { fach: 3, zuletzt: Some(tag(1)) })]);
        // Kapitel 2 ist gerade dran: erst Kapitel 1, dort die falsche vor der gekonnten Frage; heute Gekonntes zuletzt.
        assert_eq!(auffrischen(&frueher, 2, &karten, tag(3), 3), [f(1, 2), f(1, 1), f(2, 1)]);
        assert!(auffrischen(&[], 2, &karten, tag(3), 3).is_empty());
        assert!(verstanden(2, 3) && verstanden(0, 0) && !verstanden(1, 2));
    }

    #[test]
    fn karte_rueckt_nur_einmal_am_tag_vor() {
        let k = Kartenstand::default().nach_antwort(true, tag(1)).nach_antwort(true, tag(1));
        assert_eq!(k.fach, 1);
        assert_eq!(k.nach_antwort(true, tag(2)).fach, 2);
        assert_eq!(k.nach_antwort(false, tag(2)).fach, 0);
    }
}
