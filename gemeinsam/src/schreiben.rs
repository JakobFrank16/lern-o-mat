//! Schreibtrainer: kurze Bausteine mit festen Merkmalen. Die KI sucht nur, welche Merkmale im Text schon vorkommen, und nennt die Stelle.
//! Sie urteilt nicht und schreibt nichts vor: Die Ratschläge stehen fest hier. Ob eine Stelle wirklich im Text steht, prüft die App.
use serde::{Deserialize, Serialize};

pub const TEXT_LAENGE: usize = 3000;
pub const THEMA_LAENGE: usize = 160;
pub const TEXTE: i64 = 60;
pub const RUECKMELDUNGEN: usize = 20;

/// `suche`: die Frage an die KI. `rat`: steht da, wenn nichts gefunden ist. `anders_als`: Dieselbe Stelle darf nicht für beide zählen.
#[derive(Debug, PartialEq)]
pub struct Merkmal { pub kuerzel: &'static str, pub name: &'static str, pub suche: &'static str, pub rat: &'static str, pub anders_als: &'static [&'static str] }

/// `art`: wie die KI den Text einordnet. `fragen`: was nur man selbst prüfen kann.
#[derive(Debug, PartialEq)]
pub struct Baustein { pub kuerzel: &'static str, pub gruppe: &'static str, pub name: &'static str, pub art: &'static str, pub thema: &'static str, pub merkmale: &'static [Merkmal], pub anfaenge: &'static [&'static str], pub fragen: &'static [&'static str] }

const fn k(kuerzel: &'static str, name: &'static str, suche: &'static str, rat: &'static str) -> Merkmal { Merkmal { kuerzel, name, suche, rat, anders_als: &[] } }
const fn a(kuerzel: &'static str, name: &'static str, suche: &'static str, rat: &'static str, anders_als: &'static [&'static str]) -> Merkmal { Merkmal { kuerzel, name, suche, rat, anders_als } }

pub const BAUSTEINE: &[Baustein] = &[
    Baustein { kuerzel: "analyse-einleitung", gruppe: "Texte untersuchen", name: "Einleitung einer Analyse", art: "Einleitung einer Textanalyse", thema: "Zu welchem Text schreibst du?",
        merkmale: &[
            k("verfasser", "Verfasser", "Wo wird der Name der Autorin oder des Autors genannt?", "Nenne, wer den Text geschrieben hat."),
            k("titel", "Titel", "Wo wird der Titel des Werks genannt?", "Nenne den Titel in Anführungszeichen."),
            k("textsorte", "Textsorte", "Wo wird die Textsorte genannt, zum Beispiel Gedicht, Kurzgeschichte oder Roman?", "Sag, was für ein Text es ist, zum Beispiel ein Gedicht."),
            k("thema", "Worum es geht", "Wo wird gesagt, wovon das Werk handelt?", "Fass in einem Satz zusammen, wovon der Text handelt."),
            a("deutung", "Deine Deutung oder Leitfrage", "Wo steht eine eigene Deutung oder Leitfrage, also was gezeigt oder untersucht werden soll? Eine bloße Inhaltsangabe zählt nicht.", "Sag am Ende, was du zeigen willst. Darauf baut der Hauptteil auf.", &["thema"]),
        ],
        anfaenge: &["Das Gedicht „…“ von … aus dem Jahr … handelt von …", "In der Kurzgeschichte „…“ von … geht es um …", "Im Folgenden soll gezeigt werden, dass …"],
        fragen: &["Steht alles im Präsens?", "Kommen Zitate und Stilmittel erst im Hauptteil?"] },
    Baustein { kuerzel: "analyse-absatz", gruppe: "Texte untersuchen", name: "Deutungsabsatz mit Zitat", art: "Absatz aus dem Hauptteil einer Textanalyse", thema: "Zu welchem Text schreibst du?",
        merkmale: &[
            k("these", "Behauptung", "Wo steht die Behauptung über den Text oder eine Figur, um die es im Absatz geht?", "Beginn mit einer Aussage über den Text, die du belegen willst."),
            k("zitat", "Zitat", "Wo wird wörtlich aus dem Werk zitiert, also mit Anführungszeichen?", "Beleg deine Aussage mit einem Zitat."),
            k("fundstelle", "Fundstelle", "Wo wird angegeben, an welcher Stelle das Zitat steht, zum Beispiel Vers, Zeile oder Seite?", "Schreib dazu, wo das Zitat steht, zum Beispiel (V. 3) oder (Z. 12)."),
            a("wirkung", "Wirkung oder Bedeutung", "Wo wird erklärt, was das Zitat bedeutet oder wie es wirkt? Die Behauptung am Anfang zählt nicht.", "Erklär, was das Zitat zeigt und wie es wirkt. Erst das macht aus dem Zitat einen Beleg.", &["these", "zitat"]),
        ],
        anfaenge: &["Gleich zu Beginn wird deutlich, dass …", "Das zeigt sich an der Formulierung „…“ (V. …).", "Dadurch wirkt …", "Damit wird unterstrichen, dass …"],
        fragen: &["Passt das Zitat wirklich zu deiner Behauptung?", "Ist das Zitat genau abgeschrieben?"] },
    Baustein { kuerzel: "eroerterung-einleitung", gruppe: "Erörtern", name: "Einleitung einer Erörterung", art: "Einleitung einer Erörterung", thema: "Wie heißt deine Frage?",
        merkmale: &[
            k("einstieg", "Einstieg", "Wo steht ein Einstieg, der zum Thema hinführt, zum Beispiel ein Ereignis, eine Beobachtung oder eine Zahl?", "Beginn mit etwas, das neugierig macht: einer Beobachtung, einem Ereignis oder einer Zahl."),
            a("frage", "Streitfrage", "Wo steht die Frage oder das Streitthema, das erörtert werden soll?", "Nenne die Frage, um die es geht, klar in einem Satz.", &["einstieg"]),
            a("ueberleitung", "Überleitung", "Wo wird angekündigt, was als Nächstes im Text geschieht, zum Beispiel dass Gründe abgewogen werden?", "Leite zum Hauptteil über, zum Beispiel: „Im Folgenden wäge ich … ab.“", &["einstieg", "frage"]),
        ],
        anfaenge: &["In vielen Schulen wird darüber gestritten, ob …", "Deshalb stellt sich die Frage, ob …", "Im Folgenden wäge ich ab, was dafür und was dagegen spricht."],
        fragen: &["Verrätst du deine eigene Meinung erst am Schluss?"] },
    Baustein { kuerzel: "eroerterung-absatz", gruppe: "Erörtern", name: "Argument ausführen", art: "Absatz einer Erörterung", thema: "Wie heißt deine Frage?",
        merkmale: &[
            k("these", "Behauptung", "Wo steht die Behauptung, also was gefordert oder für richtig gehalten wird? Eine Erzählung oder ein Beispiel zählt nicht.", "Beginn mit einer klaren Behauptung."),
            a("grund", "Begründung", "Wo steht der sachliche Grund für die Behauptung? Beleidigungen und bloßes Gefallen zählen nicht.", "Sag, warum das so ist: mit „weil“, „da“ oder „denn“.", &["beispiel"]),
            k("beispiel", "Beispiel oder Beleg", "Wo steht ein konkretes Beispiel oder ein Beleg, also eine bestimmte Situation, Zahl oder Quelle? Eine allgemeine Begründung zählt nicht.", "Zeig es an einem Beispiel, einer Zahl oder etwas, das du gelesen hast."),
            a("folgerung", "Folgerung", "Wo wird nach dem Beispiel erklärt, was es für die Behauptung zeigt?", "Sag zum Schluss, was dein Beispiel für die Behauptung bedeutet.", &["these", "beispiel"]),
        ],
        anfaenge: &["Dafür spricht, dass …", "Der wichtigste Grund ist, dass …", "Das sieht man zum Beispiel daran, dass …", "Daran wird deutlich, dass …"],
        fragen: &["Ist die Sprache sachlich?", "Passt das Beispiel genau zu deiner Begründung?"] },
    Baustein { kuerzel: "eroerterung-schluss", gruppe: "Erörtern", name: "Schluss einer Erörterung", art: "Schluss einer Erörterung", thema: "Wie heißt deine Frage?",
        merkmale: &[
            k("abwaegen", "Abwägen", "Wo werden die Gründe dafür und dagegen gegeneinander abgewogen oder zusammengefasst?", "Fass kurz zusammen, welche Gründe am meisten zählen."),
            k("meinung", "Deine Meinung", "Wo steht die eigene Meinung oder Entscheidung zur Streitfrage?", "Entscheide dich und sag es deutlich."),
            a("ausblick", "Vorschlag oder Ausblick", "Wo steht ein Vorschlag, eine Bedingung oder ein Blick in die Zukunft?", "Schließ mit einem Vorschlag oder einem Blick nach vorn.", &["abwaegen", "meinung"]),
        ],
        anfaenge: &["Wägt man die Gründe ab, so …", "Meiner Meinung nach …", "Sinnvoll wäre deshalb …"],
        fragen: &["Kommt kein neues Argument mehr dazu?"] },
    Baustein { kuerzel: "quelle-vorstellen", gruppe: "Material auswerten", name: "Quelle vorstellen", art: "Vorstellung einer historischen Quelle", thema: "Welche Quelle hast du vor dir?",
        merkmale: &[
            k("verfasser", "Verfasser", "Wo wird gesagt, wer die Quelle verfasst hat?", "Schreib, von wem die Quelle stammt und was du über die Person weißt."),
            k("zeit", "Entstehung", "Wo wird gesagt, wann die Quelle entstanden ist, zum Beispiel ein Jahr oder Datum?", "Nenne, wann die Quelle entstanden ist."),
            k("quellenart", "Art der Quelle", "Wo wird die Art der Quelle genannt, zum Beispiel Rede, Brief, Gesetz, Zeitungsartikel oder Plakat?", "Sag, was es ist: eine Rede, ein Brief, ein Gesetz, ein Plakat …"),
            k("adressat", "An wen sie sich richtet", "Wo wird gesagt, an wen sich die Quelle richtet?", "Überleg, für wen die Quelle gedacht war."),
            k("thema", "Worum es geht", "Wo wird gesagt, worum es in der Quelle geht?", "Fass das Thema in einem Satz zusammen."),
        ],
        anfaenge: &["Bei der Quelle handelt es sich um …", "Verfasst wurde sie im Jahr … von …", "Sie richtet sich an …", "Darin geht es um …"],
        fragen: &["Ist es eine Quelle aus der Zeit selbst oder ein späterer Text darüber?"] },
    Baustein { kuerzel: "quelle-beurteilen", gruppe: "Material auswerten", name: "Quelle beurteilen", art: "Beurteilung einer historischen Quelle", thema: "Welche Quelle hast du vor dir?",
        merkmale: &[
            k("absicht", "Absicht", "Wo wird gesagt, was der Verfasser mit der Quelle erreichen wollte?", "Sag, was der Verfasser erreichen wollte."),
            k("sicht", "Standpunkt", "Wo wird gesagt, auf welcher Seite der Verfasser steht oder aus welcher Sicht er schreibt?", "Sag, aus welcher Sicht geschrieben wird: Wer war die Person, auf wessen Seite stand sie?"),
            k("glaubwuerdig", "Glaubwürdigkeit", "Wo wird beurteilt, wie glaubwürdig, zuverlässig oder einseitig die Quelle ist?", "Beurteile, wie weit man der Quelle trauen kann."),
            k("begruendung", "Begründung", "Wo steht ein Grund dafür, dass man der Quelle trauen oder nicht trauen kann?", "Begründe dein Urteil, zum Beispiel mit dem Anlass oder mit dem, was verschwiegen wird."),
        ],
        anfaenge: &["Der Verfasser möchte erreichen, dass …", "Da er selbst …, schreibt er aus der Sicht …", "Die Quelle ist nur eingeschränkt glaubwürdig, weil …"],
        fragen: &["Beurteilst du nach der damaligen Zeit und nicht nur nach heute?"] },
    Baustein { kuerzel: "diagramm", gruppe: "Material auswerten", name: "Diagramm beschreiben", art: "Beschreibung eines Diagramms", thema: "Was zeigt das Diagramm?",
        merkmale: &[
            k("thema", "Thema", "Wo wird gesagt, was das Diagramm zeigt?", "Beginn damit, was das Diagramm zeigt."),
            k("zeitraum", "Zeit oder Ort", "Wo wird gesagt, für welche Zeit oder welchen Ort die Zahlen gelten?", "Nenne den Zeitraum und den Ort."),
            k("werte", "Genaue Werte", "Wo wird mindestens ein Wert mit einer Zahl und Einheit aus dem Diagramm genannt? Jahreszahlen zählen nicht.", "Nenne die wichtigsten Werte mit Einheit, zum Beispiel den höchsten."),
            k("entwicklung", "Entwicklung oder Vergleich", "Wo wird gesagt, wie sich etwas verändert oder was größer und kleiner ist?", "Beschreib, was steigt, sinkt oder am größten ist."),
            a("erklaerung", "Erklärung", "Wo wird eine mögliche Ursache für die Werte genannt?", "Überleg, woran es liegen könnte. Das steht nicht im Diagramm, schreib also „vermutlich“.", &["thema", "zeitraum"]),
        ],
        anfaenge: &["Das Diagramm zeigt …", "Der höchste Wert liegt bei …", "Von … bis … steigt …", "Das liegt vermutlich daran, dass …"],
        fragen: &["Trennst du, was man ablesen kann und was du vermutest?", "Stimmen die Einheiten?"] },
    Baustein { kuerzel: "karte", gruppe: "Material auswerten", name: "Karte beschreiben", art: "Beschreibung einer thematischen Karte", thema: "Was zeigt die Karte?",
        merkmale: &[
            k("thema", "Thema", "Wo wird gesagt, was die Karte zeigt?", "Beginn damit, was die Karte zeigt. Oft steht es in der Überschrift."),
            k("raum", "Raum", "Wo wird das Land, die Region oder der Ort genannt, den die Karte zeigt?", "Nenne den Raum, den die Karte zeigt."),
            k("legende", "Legende", "Wo wird erklärt, was Farben, Zeichen oder Linien auf der Karte bedeuten?", "Erklär mit der Legende, was Farben und Zeichen bedeuten."),
            k("verteilung", "Verteilung", "Wo wird gesagt, an welchen Stellen etwas häufig oder selten vorkommt?", "Beschreib, wo etwas oft und wo es selten vorkommt. Himmelsrichtungen helfen."),
            a("erklaerung", "Erklärung", "Wo wird eine mögliche Ursache für die Verteilung genannt?", "Überleg, woran die Verteilung liegen könnte.", &["thema", "raum", "legende"]),
        ],
        anfaenge: &["Die Karte zeigt …", "Dunkle Flächen stehen für …", "Im Norden …, im Süden dagegen …", "Das liegt vermutlich daran, dass …"],
        fragen: &["Hast du auf Maßstab und Jahr geachtet?"] },
];

pub fn baustein(kuerzel: &str) -> Option<&'static Baustein> { BAUSTEINE.iter().find(|b| b.kuerzel == kuerzel) }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextNeu { pub baustein: String, pub thema: String, pub text: String }

/// `stellen`: je Merkmal die gefundene Stelle, sobald man sich eine Rückmeldung geholt hat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SchreibText { pub id: i64, pub baustein: String, pub thema: String, pub text: String, pub stellen: Option<Vec<Option<String>>>, pub am: i64 }

const ZITAT: [char; 4] = ['„', '"', '»', '“'];
fn glatt(s: &str) -> String { s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join(" ") }
fn enthaelt(a: &str, b: &str) -> bool { format!(" {a} ").contains(&format!(" {b} ")) }

/// Behält nur Stellen, die wirklich im Text stehen und nicht schon für etwas anderes zählen. `roh`: Antworten der KI, je Merkmal eine.
pub fn belegt(b: &Baustein, text: &str, roh: &[String]) -> Vec<Option<String>> {
    let ganz = glatt(text);
    let da: Vec<String> = b.merkmale.iter().enumerate().map(|(i, m)| {
        let r = roh.get(i).map_or("", String::as_str);
        // Was die App selbst sehen kann, muss die KI nicht glauben machen.
        let geht = match m.kuerzel { "zitat" => text.contains(ZITAT), "fundstelle" | "werte" => r.contains(|c: char| c.is_ascii_digit()), _ => true };
        let s = glatt(r);
        if geht && !s.is_empty() && enthaelt(&ganz, &s) { s } else { String::new() }
    }).collect();
    let saetze = |i: usize| roh[i].split(['.', '!', '?']).map(glatt).filter(|s| !s.is_empty()).collect::<Vec<_>>();
    // Reicht eine Stelle über mehrere Sätze, zählt nur, was darin neu ist.
    let gleich = |i: usize, j: usize| match (saetze(i), saetze(j)) { (a, b) if a.len() > 1 => a.iter().all(|s| b.contains(s)), (_, b) if b.len() > 1 => false, _ => enthaelt(&da[j], &da[i]) || enthaelt(&da[i], &da[j]) };
    b.merkmale.iter().enumerate().map(|(i, m)| {
        let selbe = |k: &str| b.merkmale.iter().position(|x| x.kuerzel == k).is_some_and(|j| !da[j].is_empty() && gleich(i, j));
        (!da[i].is_empty() && !m.anders_als.iter().any(|k| selbe(k))).then(|| roh[i].trim().trim_matches(['"', '„', '“', '”']).to_string())
    }).collect()
}

/// Was sich ohne KI erkennen lässt.
pub fn hinweise(b: &Baustein, text: &str) -> Vec<String> {
    let mut l = vec![];
    let lang = text.split(['.', '!', '?', '\n']).map(|s| s.split_whitespace().count()).max().unwrap_or(0);
    if lang > 32 { l.push(format!("Ein Satz hat {lang} Wörter. Teil ihn auf, dann liest er sich leichter.")); }
    let locker: Vec<&str> = ["krass", "mega", "voll gut", "bescheuert", "blöd", "geil", "cool", "irgendwie", "nervt", "halt so", "keine ahnung"].into_iter().filter(|w| enthaelt(&glatt(text), w)).collect();
    if !locker.is_empty() { l.push(format!("Klingt nach Umgangssprache: {}.", locker.join(", "))); }
    if b.merkmale.iter().any(|m| m.kuerzel == "zitat") && !text.contains(ZITAT) { l.push("Es gibt noch kein Zitat in Anführungszeichen.".into()); }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bausteine_sind_vollstaendig() {
        let mut da = std::collections::HashSet::new();
        for b in BAUSTEINE {
            assert!(da.insert(b.kuerzel) && b.merkmale.len() >= 3 && !b.anfaenge.is_empty() && !b.fragen.is_empty(), "{}", b.kuerzel);
            for m in b.merkmale { assert!(m.suche.contains('?') && m.rat.ends_with(['.', '?', '“', '…']), "{} {}", b.kuerzel, m.kuerzel); for k in m.anders_als { assert!(b.merkmale.iter().any(|x| x.kuerzel == *k && x.kuerzel != m.kuerzel), "{k}"); } }
        }
    }

    #[test]
    fn nur_was_im_text_steht_zaehlt() {
        let b = baustein("eroerterung-absatz").unwrap();
        let text = "Die Stadt braucht mehr Radwege. In der Bahnhofstraße gab es zwölf Unfälle.";
        let roh = ["Die Stadt braucht mehr Radwege.", "In der Bahnhofstraße gab es zwölf Unfälle.", "„In der Bahnhofstraße gab es zwölf Unfälle“", "Radfahren ist gesund"].map(String::from);
        assert_eq!(belegt(b, text, &roh), [Some("Die Stadt braucht mehr Radwege.".to_string()), None, Some("In der Bahnhofstraße gab es zwölf Unfälle".into()), None]);
        assert_eq!(belegt(b, text, &[]), [None, None, None, None]);
        assert_eq!(belegt(b, text, &["Rad".into()])[0], None, "nur ganze Wörter");
        // Zwei Sätze, von denen einer neu ist, zählen.
        let roh = ["Die Stadt braucht mehr Radwege.", "", "In der Bahnhofstraße gab es zwölf Unfälle.", "In der Bahnhofstraße gab es zwölf Unfälle. Das muss sich ändern."].map(String::from);
        assert!(belegt(b, &format!("{text} Das muss sich ändern."), &roh)[3].is_some());
        let z = baustein("analyse-absatz").unwrap();
        assert_eq!(belegt(z, "Der Vater ist streng.", &["Der Vater ist streng.", "Der Vater ist streng.", "Der Vater ist streng.", ""].map(String::from)), [Some("Der Vater ist streng.".to_string()), None, None, None]);
    }

    #[test]
    fn hinweise_ohne_ki() {
        let b = baustein("analyse-absatz").unwrap();
        assert_eq!(hinweise(b, "Das ist krass und mega.").len(), 2);
        assert!(hinweise(b, "Das lyrische Ich trauert: „das Meer weint“ (V. 3).").is_empty());
        assert!(hinweise(b, &format!("„a“ {}.", "Wort ".repeat(40)))[0].contains("41"));
    }
}
