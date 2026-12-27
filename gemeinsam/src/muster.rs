//! Lernstoff nach den Mustern aus `ki/muster.json`, als HTML für App und HTML-Datei gleich. Die KI liefert nur Daten, aller Text wird maskiert.
use crate::aufgaben::aus_frage;
use crate::durchgang::aus_dem_kopf;
use crate::grafik::{Marke, maskiere, netz, zeitenlinie};
use crate::zettel::{Bildherkunft, Bildnachweis, Bildpunkt, Darstellung, Grafik, GrafikTyp, Inhalt, Kante, als_text};
use serde_json::{Value, json};

const LEER: &[Value] = &[];

fn klar(v: &Value) -> String { als_text(v).replace("**", "") }
fn t(v: &Value, feld: &str) -> String { maskiere(&klar(&v[feld])) }
fn liste<'a>(v: &'a Value, feld: &str) -> &'a [Value] { v[feld].as_array().map_or(LEER, Vec::as_slice) }

/// Absatz mit fettem Anfang; leer, wenn nichts dazu dasteht.
fn zeile(kopf: &str, text: &str) -> String { if text.is_empty() { String::new() } else if kopf.is_empty() { format!("<p>{text}</p>") } else { format!("<p><strong>{kopf}</strong> {text}</p>") } }
/// Farbige Fläche. `art`: blau, gut, schlecht, gelb oder grau.
fn feld(art: &str, kopf: &str, innen: &str) -> String {
    if innen.is_empty() { return String::new(); }
    let kopf = if kopf.is_empty() { String::new() } else { format!("<strong class=\"mf-kopf\">{kopf}</strong>") };
    format!("<div class=\"mf {art}\">{kopf}<div>{innen}</div></div>")
}
fn merke(text: &str) -> String { feld("gelb", "Merke", text) }
fn nebeneinander(teile: &[String]) -> String { format!("<div class=\"m-reihe\">{}</div>", teile.concat()) }
fn punkte(l: &[Value]) -> String { format!("<ul>{}</ul>", l.iter().map(|x| format!("<li>{}</li>", maskiere(&klar(x)))).collect::<String>()) }
fn verdeckt(knopf: &str, innen: &str) -> String { if innen.is_empty() { String::new() } else { format!("<details class=\"mehr\"><summary>{knopf}</summary><div>{innen}</div></details>") } }
fn tabelle(kopf: &[&str], zeilen: Vec<Vec<String>>) -> String {
    let z = |z: Vec<String>, t: &str| format!("<tr>{}</tr>", z.into_iter().map(|c| format!("<{t}>{c}</{t}>")).collect::<String>());
    format!("<div class=\"scroll\"><table><thead>{}</thead><tbody>{}</tbody></table></div>", z(kopf.iter().map(|k| k.to_string()).collect(), "th"), zeilen.into_iter().map(|r| z(r, "td")).collect::<String>())
}
/// Untereinander mit Pfeilen dazwischen. Am Pfeil kann stehen, warum es weitergeht.
fn kette(glieder: impl IntoIterator<Item = (String, String)>) -> String {
    glieder.into_iter().enumerate().map(|(n, (pfeil, innen))| {
        let pfeil = if n == 0 { String::new() } else { format!("<p class=\"m-pfeil\">{}</p>", if pfeil.is_empty() { String::new() } else { format!("<span>{pfeil}</span>") }) };
        format!("{pfeil}<div class=\"mf blau\">{innen}</div>")
    }).collect()
}
fn schritte(l: impl IntoIterator<Item = String>) -> String { format!("<ol class=\"m-schritte\">{}</ol>", l.into_iter().map(|x| format!("<li>{x}</li>")).collect::<String>()) }

/// Die erste Zahl in einem Feld, auch „1,5 min“.
fn zahl(v: &Value) -> Option<f64> { klar(v).split_whitespace().next()?.replace(',', ".").parse().ok() }

impl Darstellung {
    /// Als Zeichnung, wo es passt. Daraus entstehen auch Aufgaben zum Beschriften.
    pub fn grafik(&self) -> Option<Grafik> {
        let (v, titel) = (&self.daten, self.titel.clone());
        let namen = |l: &str, k: &str| liste(v, l).iter().map(|x| if k.is_empty() { klar(x) } else { klar(&x[k]) }).collect::<Vec<_>>();
        let kanten = || liste(v, "pfeile").iter().map(|p| Kante { von: klar(&p["von"]), zu: klar(&p["zu"]), text: if p["dann"].is_null() { klar(&p["text"]) } else { format!("desto {}", klar(&p["dann"])) } }).collect();
        let g = match self.muster.as_str() {
            "ablauf" => Grafik { typ: GrafikTyp::Ablauf, punkte: namen("schritte", "schritt"), ..Default::default() },
            "ursachenkette" => Grafik { typ: GrafikTyp::Ablauf, punkte: std::iter::once(klar(&v["anfang"])).chain(namen("glieder", "dann")).collect(), ..Default::default() },
            "kreislauf" => Grafik { typ: GrafikTyp::Kreislauf, mitte: klar(&v["antrieb"]), punkte: namen("stationen", "station"), ..Default::default() },
            "begriffsnetz" => Grafik { typ: GrafikTyp::Beziehungen, punkte: namen("begriffe", ""), kanten: kanten(), ..Default::default() },
            "figurennetz" => Grafik { typ: GrafikTyp::Beziehungen, punkte: namen("figuren", "name"), kanten: kanten(), ..Default::default() },
            "wirkungsgefuege" => Grafik { typ: GrafikTyp::Beziehungen, punkte: namen("groessen", ""), kanten: kanten(), ..Default::default() },
            "darstellungswechsel" => {
                let kopf = liste(v, "tabelle").first()?;
                let x: Vec<f64> = liste(v, "tabelle").iter().skip(1).filter_map(|z| zahl(&z[0])).collect();
                Grafik { typ: GrafikTyp::Funktion, terme: vec![klar(&v["term"]).rsplit('=').next()?.trim().into()], x_von: x.iter().copied().reduce(f64::min)?, x_bis: x.iter().copied().reduce(f64::max)?, x_achse: klar(&kopf[0]), y_achse: klar(&kopf[1]), ..Default::default() }
            }
            _ => return None,
        };
        let g = Grafik { titel, ..g };
        g.brauchbar().then_some(g)
    }

    /// Alle Begriffe im Kreis. None, wenn es dafür zu eng wird.
    fn netz(&self) -> Option<String> {
        let g = self.grafik()?;
        let p: Vec<_> = g.kanten.iter().map(|k| (k.von.as_str(), k.zu.as_str(), match k.text.as_str() { "desto mehr" => Marke::Plus, "desto weniger" => Marke::Minus, t => Marke::Text(t) })).collect();
        netz(&g.punkte, &p)
    }

    /// Jeder Pfeil als Satz, zum Nachprüfen und zum Vorlesen.
    pub fn pfeilsaetze(&self) -> Vec<String> {
        liste(&self.daten, "pfeile").iter().map(|p| if self.muster == "wirkungsgefuege" { format!("Je mehr {}, desto {} {}.", klar(&p["von"]), klar(&p["dann"]), klar(&p["zu"])) } else { format!("{} {} {}.", klar(&p["von"]), klar(&p["text"]), klar(&p["zu"])) }).collect()
    }

    /// `bild`: Adresse des gespeicherten Bilds zu seiner Nummer.
    pub fn html(&self, bild: impl Fn(i64) -> String) -> String {
        let v = &self.daten;
        let svg = || self.grafik().and_then(|g| g.svg()).unwrap_or_default();
        let innen = match self.muster.as_str() {
            "loesungsbeispiel" => {
                let s = liste(v, "schritte").iter().map(|s| format!("<strong>{}</strong><span class=\"m-rechnung\">{}</span><span class=\"leise\">{}</span>", t(s, "tun"), t(s, "rechnung"), t(s, "warum")));
                feld("blau", "Aufgabe", &t(v, "aufgabe")) + &schritte(s) + &feld("gut", "Ergebnis", &t(v, "ergebnis")) + &zeile("Probe:", &t(v, "probe"))
                    + &if t(v, "selbst").is_empty() { String::new() } else { feld("gelb", "Jetzt du", &format!("{}{}", t(v, "selbst"), verdeckt("Ergebnis zeigen", &t(v, "selbst_ergebnis")))) }
            }
            "loesungswege" => {
                let w: Vec<String> = liste(v, "wege").iter().map(|w| feld("grau", &t(w, "name"), &format!("{}{}", schritte(liste(w, "schritte").iter().map(|s| format!("<span class=\"m-rechnung\">{}</span>", maskiere(&klar(s))))), zeile("Gut, wenn:", &t(w, "gut_wenn"))))).collect();
                feld("blau", "Aufgabe", &t(v, "aufgabe")) + &nebeneinander(&w) + &feld("gut", "Beide Male kommt heraus", &t(v, "ergebnis")) + &merke(&t(v, "merksatz"))
            }
            "verfahren-waehlen" => feld("blau", "Frag dich vor dem Rechnen", &t(v, "frage"))
                + &tabelle(&["Das siehst du", "Das nimmst du", "Beispiel"], liste(v, "faelle").iter().map(|f| vec![t(f, "merkmal"), format!("<strong>{}</strong>", t(f, "verfahren")), t(f, "beispiel")]).collect()),
            "bild-zur-formel" => {
                kette([(String::new(), format!("<strong class=\"mf-kopf\">1. Aus dem Alltag</strong>{}", t(v, "konkret"))), (String::new(), format!("<strong class=\"mf-kopf\">2. Als Bild gedacht</strong>{}", t(v, "bild"))),
                    (String::new(), format!("<strong class=\"mf-kopf\">3. Als Formel</strong><span class=\"m-rechnung gross\">{}</span>", t(v, "formel")))])
                    + &format!("<dl class=\"begriffe\">{}</dl>", liste(v, "zeichen").iter().map(|z| format!("<div><dt>{}</dt><dd>{}</dd></div>", t(z, "zeichen"), t(z, "bedeutung"))).collect::<String>()) + &merke(&t(v, "satz"))
            }
            "darstellungswechsel" => {
                let z: Vec<Vec<String>> = liste(v, "tabelle").iter().map(|z| z.as_array().map_or(LEER, Vec::as_slice).iter().map(|c| maskiere(&klar(c))).collect()).collect();
                let (kopf, rest) = z.split_first().map(|(k, r)| (k.iter().map(String::as_str).collect::<Vec<_>>(), r.to_vec())).unwrap_or_default();
                nebeneinander(&[feld("grau", "Als Text", &t(v, "text")), feld("grau", "Als Term", &format!("<span class=\"m-rechnung gross\">{}</span>", t(v, "term"))), feld("grau", "Als Tabelle", &tabelle(&kopf, rest)), feld("grau", "Als Graph", &format!("{}{}", svg(), t(v, "graph")))])
                    + "<h4>Dieselbe Zahl, viermal</h4>" + &tabelle(&["", "im Text", "in der Tabelle", "im Term", "im Graph"], liste(v, "verbindungen").iter().map(|x| vec![format!("<strong>{}</strong>", t(x, "was")), t(x, "im_text"), t(x, "in_der_tabelle"), t(x, "im_term"), t(x, "im_graph")]).collect())
            }
            "gegenueberstellung" => zeile("Gemeinsam:", &t(v, "gemeinsam"))
                + &tabelle(&["", &t(v, "a"), &t(v, "b")], liste(v, "zeilen").iter().map(|z| vec![format!("<strong>{}</strong>", t(z, "merkmal")), t(z, "a"), t(z, "b")]).collect()) + &merke(&t(v, "merksatz")),
            "ursachenkette" => kette(std::iter::once((String::new(), t(v, "anfang"))).chain(liste(v, "glieder").iter().map(|g| (t(g, "weil"), t(g, "dann"))))) + &merke(&t(v, "satz")),
            "wirkungsgefuege" => {
                let saetze = liste(v, "pfeile").iter().zip(self.pfeilsaetze()).map(|(p, s)| format!("<li>{} <span class=\"leise\">{}</span></li>", maskiere(&s), t(p, "warum"))).collect::<String>();
                self.netz().unwrap_or_default() + "<p class=\"leise m-legende\"><b class=\"m-plus\">+</b> je mehr, desto mehr <b class=\"m-minus\">−</b> je mehr, desto weniger</p>" + &format!("<ul>{saetze}</ul>") + &feld("gelb", "Im Kreis gelesen", &t(v, "rueckkopplung"))
            }
            "begriffsnetz" | "figurennetz" => {
                let bild = self.netz().unwrap_or_else(svg);
                let bild = if bild.is_empty() { format!("<ul>{}</ul>", self.pfeilsaetze().iter().map(|s| format!("<li>{}</li>", maskiere(s))).collect::<String>()) } else { bild };
                let wer = liste(v, "figuren").iter().map(|f| format!("<div><dt>{}</dt><dd>{}</dd></div>", t(f, "name"), t(f, "kurz"))).collect::<String>();
                bild + &if wer.is_empty() { wer } else { format!("<dl class=\"begriffe\">{wer}</dl>") } + &feld("gelb", "Darum geht es im Kern", &t(v, "konflikt"))
            }
            "ablauf" => schritte(liste(v, "schritte").iter().map(|s| format!("<strong>{}</strong><span>{}</span>", t(s, "schritt"), t(s, "was_passiert")))) + &feld("gut", "Am Ende", &t(v, "ergebnis")),
            "kreislauf" => svg() + &schritte(liste(v, "stationen").iter().map(|s| format!("<strong>{}</strong><span>{}</span>", t(s, "station"), t(s, "was_passiert")))),
            "zeitstrahl" => {
                let wende = klar(&v["wendepunkt"]);
                let e = liste(v, "ereignisse").iter().map(|e| { let jahr = klar(&e["jahr"]); format!("<li{}><b>{}</b><strong>{}</strong><span class=\"leise\">{}</span></li>", if !jahr.is_empty() && wende.starts_with(&jahr) { " class=\"wende\"" } else { "" }, maskiere(&jahr), t(e, "ereignis"), t(e, "bedeutung")) }).collect::<String>();
                format!("<ol class=\"m-zeit\">{e}</ol>") + &feld("gelb", "Wendepunkt", &maskiere(&wende))
            }
            "irrtum" => feld("schlecht", "✗ Das denken viele", &format!("{}{}", t(v, "irrtum"), zeile("Warum man es glaubt:", &t(v, "warum_man_es_glaubt")))) + &feld("gut", "✓ So ist es", &format!("{}{}", t(v, "richtig"), zeile("Daran sieht man es:", &t(v, "beweis")))),
            "drei-ebenen" => feld("blau", "Das sieht man", &t(v, "sehen")) + &feld("grau", "Das machen die Teilchen", &t(v, "teilchen")) + &feld("grau", "So schreibt man es", &format!("<span class=\"m-rechnung gross\">{}</span>", t(v, "formel"))) + &feld("gelb", "So gehört es zusammen", &t(v, "verbindung")),
            "versuch" => zeile("Frage:", &t(v, "frage")) + &zeile("Aufbau:", &t(v, "aufbau")) + &feld("gelb", "Was vermutest du?", &t(v, "was_vermutest_du"))
                + &verdeckt("Erst überlegen, dann aufdecken", &(feld("blau", "Beobachtung", &t(v, "beobachtung")) + &feld("grau", "Erklärung", &t(v, "erklaerung")) + &feld("gut", "Ergebnis", &t(v, "ergebnis")))),
            "bild" => self.foto(bild) + &if liste(v, "teile").is_empty() { String::new() } else { format!("<dl class=\"begriffe\">{}</dl>", liste(v, "teile").iter().map(|x| format!("<div><dt>{}</dt><dd>{}</dd></div>", t(x, "teil"), t(x, "aufgabe"))).collect::<String>()) } + &feld("gelb", "Zusammen", &t(v, "zusammen")),
            "erklaerung" => feld("blau", "", &t(v, "kern")) + &liste(v, "absaetze").iter().map(|a| format!("<h4>{}</h4><p>{}</p>", t(a, "frage"), t(a, "antwort"))).collect::<String>(),
            "bau-und-funktion" => zeile(&format!("{}:", t(v, "ganzes")), &t(v, "aufgabe")) + &tabelle(&["Teil", "So ist es gebaut", "Dafür ist das gut"], liste(v, "teile").iter().map(|x| vec![format!("<strong>{}</strong>", t(x, "teil")), t(x, "bau"), t(x, "gut_fuer")]).collect()),
            "quelle" => format!("<dl class=\"begriffe\">{}</dl>", [("Wer schreibt?", "wer"), ("Wann und wo?", "wann_und_wo"), ("An wen?", "an_wen"), ("Was steht darin?", "inhalt"), ("Was will die Person?", "absicht"), ("Was war damals los?", "zusammenhang")].iter().filter(|x| !t(v, x.1).is_empty()).map(|(k, f)| format!("<div><dt>{k}</dt><dd>{}</dd></div>", t(v, f))).collect::<String>())
                + &feld("gelb", "Wofür taugt die Quelle?", &t(v, "glaubwuerdig")),
            "urteil" => {
                let seite = |art, kopf, f| feld(art, kopf, &liste(v, f).iter().map(|g| format!("<p>{}<br/><span class=\"leise\">{}{}</span></p>", t(g, "grund"), t(g, "massstab"), if t(g, "wer").is_empty() { String::new() } else { format!(", wichtig für: {}", t(g, "wer")) })).collect::<String>());
                feld("blau", "Streitfrage", &t(v, "frage")) + &nebeneinander(&[seite("gut", "Dafür", "dafuer"), seite("schlecht", "Dagegen", "dagegen")]) + &feld("gelb", "Und du? Schreib weiter", &t(v, "satzanfang"))
            }
            "diagramm-lesen" => schritte([format!("<strong>Worum geht es?</strong><span>{}</span>", t(v, "thema")), format!("<strong>Was steht an den Achsen?</strong><span>{}</span>", t(v, "achsen")), format!("<strong>Was fällt auf?</strong>{}", punkte(liste(v, "auffaellig"))), format!("<strong>Woran liegt das?</strong><span>{}</span>", t(v, "erklaerung"))])
                + &feld("grau", "Das kann man nicht ablesen", &t(v, "nicht_ablesbar")),
            "form-und-gebrauch" => nebeneinander(&[feld("blau", "Wann?", &t(v, "wann")), feld("blau", "Wie gebildet?", &t(v, "form"))])
                + &if liste(v, "signalwoerter").is_empty() { String::new() } else { format!("<p><strong>Signalwörter:</strong> {}</p>", liste(v, "signalwoerter").iter().map(|w| format!("<span class=\"schild\">{}</span>", maskiere(&klar(w)))).collect::<Vec<_>>().join(" ")) }
                + &liste(v, "beispiele").iter().map(|b| format!("<p class=\"beispiel\">{}<br/><span class=\"leise\">{}</span></p>", t(b, "satz"), t(b, "deutsch"))).collect::<String>()
                + &zeile("Im Deutschen anders:", &t(v, "im_deutschen_anders")) + &zeile("Ausnahme:", &t(v, "ausnahme")),
            "zeitenlinie" => {
                let f: Vec<[String; 3]> = liste(v, "formen").iter().map(|f| [klar(&f["zeitform"]), klar(&f["zeit"]), klar(&f["lage"])]).collect();
                zeitenlinie(&f) + &liste(v, "formen").iter().map(|f| format!("<p class=\"beispiel\"><strong>{}:</strong> {}<br/><span class=\"leise\">{}</span></p>", t(f, "zeitform"), t(f, "satz"), t(f, "deutsch"))).collect::<String>() + &merke(&t(v, "merksatz"))
            }
            "wortverbindungen" => zeile("", &t(v, "gruppe")) + &tabelle(&["So sagt man es", "Deutsch", "Im Satz"], liste(v, "woerter").iter().map(|w| vec![format!("<strong>{}</strong>", t(w, "wort")), t(w, "deutsch"), t(w, "satz")]).collect()),
            "satz-entschluesseln" => feld("blau", "", &format!("<span class=\"m-rechnung gross\">{}</span>", t(v, "satz")))
                + &tabelle(&["Frage", "Wort", "Form", "Rolle"], liste(v, "teile").iter().map(|x| vec![t(x, "frage"), format!("<strong>{}</strong>", t(x, "wort")), t(x, "form"), t(x, "rolle")]).collect()) + &verdeckt("Übersetzung zeigen", &t(v, "uebersetzung")),
            "textdeutung" => kette([("Behauptung", t(v, "behauptung")), ("Beleg aus dem Text", format!("„{}“", t(v, "beleg").trim_matches(['„', '“', '”']))), ("So wirkt es", [t(v, "mittel"), t(v, "wirkung")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ")), ("Das heißt es für den ganzen Text", t(v, "deutung"))]
                .into_iter().map(|(k, x)| (String::new(), format!("<strong class=\"mf-kopf\">{k}</strong>{x}")))),
            "schreibbauplan" => zeile("Textart:", &t(v, "textart")) + &schritte(liste(v, "bausteine").iter().map(|b| format!("<strong>{}</strong><span>{}</span><em>{}</em>", t(b, "baustein"), t(b, "zweck"), t(b, "satzanfang"))))
                + &feld("gut", "Hast du alles?", &format!("<ul class=\"m-haken\">{}</ul>", liste(v, "ziele").iter().map(|z| format!("<li>{}</li>", maskiere(&klar(z)))).collect::<String>())),
            "raumsteckbrief" => zeile(&format!("{}:", t(v, "raum")), &t(v, "lage")) + &nebeneinander(&[feld("gut", "Natur", &punkte(liste(v, "natur"))), feld("blau", "So nutzen es Menschen", &punkte(liste(v, "nutzung")))])
                + &feld("gelb", "Das hängt zusammen", &t(v, "zusammenhang")) + &feld("schlecht", "Problem", &t(v, "problem")),
            "werk-betrachten" => zeile("", &format!("<strong>{}</strong>", t(v, "werk"))) + &schritte([format!("<strong>Das kann jeder sehen oder hören</strong>{}", punkte(liste(v, "beschreiben"))),
                format!("<strong>So wirkt es</strong><ul>{}</ul>", liste(v, "mittel").iter().map(|m| format!("<li>{} → {}</li>", t(m, "mittel"), t(m, "wirkung"))).collect::<String>()), format!("<strong>Das kann es bedeuten</strong><span>{}</span>", t(v, "deutung"))]),
            "eselsbruecke" => zeile("", &t(v, "was")) + &feld("gelb", "", &format!("<span class=\"m-rechnung gross\">{}</span>", t(v, "spruch"))) + &verdeckt("Erst selbst sagen, dann aufdecken", &punkte(liste(v, "aufloesung"))),
            "abrufkarten" => liste(v, "karten").iter().map(|k| verdeckt(&t(k, "frage"), &t(k, "antwort"))).collect(),
            _ => return String::new(),
        };
        let titel = if self.titel.is_empty() { String::new() } else { format!("<h3>{}</h3>", maskiere(&self.titel)) };
        // „Genaues Bild“ wäre bei einem gemalten gelogen.
        let art = match self.bild.as_ref().map(|b| b.herkunft) { Some(Bildherkunft::Gemalt) => "Gemaltes Bild", Some(Bildherkunft::Eigen) => "Eigenes Bild", _ => &self.name };
        format!("<div class=\"muster\"><p class=\"muster-art\">{}</p>{titel}{innen}</div>", maskiere(art))
    }

    fn foto(&self, adresse: impl Fn(i64) -> String) -> String {
        let Some(b) = &self.bild else { return String::new() };
        let link = |url: &str, text: &str| if url.starts_with("https://") { format!("<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a>", maskiere(url), maskiere(text)) } else { maskiere(text) };
        let herkunft = match b.herkunft {
            Bildherkunft::Wikipedia => format!("Bild: {}, {}, {}", link(&b.seite, &b.titel), maskiere(&b.urheber), link(&b.lizenz_url, &b.lizenz)),
            Bildherkunft::Eigen => maskiere(&b.titel),
            Bildherkunft::Gemalt => "<strong>Von einer KI gemalt.</strong> Es zeigt nur ungefähr, wie es aussieht.".into(),
        };
        // Gedruckte Namen bleiben beim Lesen sichtbar. Nur wo keine stehen, helfen Nummern.
        let punkte: Vec<(usize, &Bildpunkt)> = b.punkte.iter().filter(|p| p.b == 0.0).enumerate().map(|(i, p)| (i + 1, p)).collect();
        let namen = if punkte.is_empty() { String::new() } else { format!("<ol class=\"m-namen\">{}</ol>", punkte.iter().map(|(_, p)| format!("<li>{}</li>", maskiere(&p.name))).collect::<String>()) };
        let hinweis = if b.hinweis.is_empty() { String::new() } else { format!("<p class=\"leise\">{}</p>", maskiere(&b.hinweis)) };
        format!("<figure class=\"m-foto\">{}{namen}{hinweis}<figcaption>{herkunft}</figcaption></figure>", flaeche(&adresse(b.id), &self.titel, &punkte))
    }
}

/// Das Bild mit nummerierten Stellen darüber.
fn flaeche(adresse: &str, titel: &str, punkte: &[(usize, &Bildpunkt)]) -> String {
    let stellen = punkte.iter().map(|(n, p)| {
        let gross = if p.b > 0.0 { format!(";width:{:.2}%;height:{:.2}%", p.b, p.h) } else { String::new() };
        format!("<b class=\"{}\" style=\"left:{:.2}%;top:{:.2}%{gross}\">{n}</b>", if p.b > 0.0 { "m-deckel" } else { "m-stelle" }, p.x, p.y)
    }).collect::<String>();
    format!("<div class=\"m-flaeche\"><img src=\"{}\" alt=\"{}\" loading=\"lazy\"/>{stellen}</div>", maskiere(adresse), maskiere(titel))
}

/// Ein Bild zum Beschriften: alle Stellen nummeriert, gedruckte Namen verdeckt.
pub fn bild_mit_nummern(b: &Bildnachweis, adresse: &str) -> String {
    let punkte: Vec<(usize, &Bildpunkt)> = b.punkte.iter().enumerate().map(|(i, p)| (i + 1, p)).collect();
    // Der Dateiname steht nicht dabei, er kann die Lösung enthalten.
    let zusatz = match b.herkunft { Bildherkunft::Wikipedia => format!("<figcaption>Bild: {}, {}</figcaption>", maskiere(&b.urheber), maskiere(&b.lizenz)), Bildherkunft::Eigen => String::new(), Bildherkunft::Gemalt => "<figcaption>Von einer KI gemalt</figcaption>".into() };
    format!("<figure class=\"m-foto\">{}{zusatz}</figure>", flaeche(adresse, "Bild zum Beschriften", &punkte))
}

impl Inhalt {
    /// Alle Zeichnungen des Kapitels, auch die aus den Mustern.
    pub fn grafiken(&self) -> Vec<Grafik> {
        std::iter::once(self.grafik.clone()).chain(self.abbildungen.iter().map(|a| a.grafik.clone())).chain(self.muster.iter().filter_map(Darstellung::grafik)).filter(Grafik::brauchbar).collect()
    }

    /// Ganz am Ende fragt man sich selbst ab, mit bis zu drei geprüften Quizfragen, die auch ohne Auswahl Sinn ergeben. Ältere Lernzettel ohne Muster bleiben, wie sie sind.
    pub fn abruf(&self) -> Option<Darstellung> {
        if self.muster.is_empty() { return None; }
        let mut f: Vec<_> = self.fragen.iter().filter(|f| aus_dem_kopf(&aus_frage(f)).is_some()).collect();
        // Nach dem Grund gefragt zu werden hilft beim Verstehen am meisten.
        f.sort_by_key(|f| (!f.frage.starts_with("Warum"), f.stufe));
        let warum = f.iter().take_while(|f| f.frage.starts_with("Warum")).count();
        if warum > 1 { f.drain(1..warum); }
        f.truncate(3);
        (f.len() >= 2).then(|| Darstellung { muster: "abrufkarten".into(), name: "Frag dich selbst".into(), titel: "Erst überlegen, dann antippen".into(), daten: json!({"karten": f.iter().map(|f| json!({"frage": f.frage, "antwort": f.antwort})).collect::<Vec<_>>()}), ..Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zettel::Frage;

    fn katalog() -> Value { serde_json::from_str(include_str!("../../ki/muster.json")).unwrap() }
    fn aus(m: &Value) -> Darstellung { Darstellung { muster: klar(&m["id"]), name: klar(&m["name"]), titel: "Titel".into(), daten: m["beispiel"].clone(), ..Default::default() } }

    /// Jedes Wort aus dem Beispiel muss auch zu sehen sein, sonst hat die Darstellung ein Feld vergessen.
    #[test]
    fn jedes_muster_zeigt_alle_felder() {
        fn blaetter(v: &Value, aus: &mut Vec<String>) { match v { Value::Object(o) => o.values().for_each(|x| blaetter(x, aus)), Value::Array(a) => a.iter().for_each(|x| blaetter(x, aus)), x => aus.push(klar(x)) } }
        let k = katalog();
        for m in k["muster"].as_array().unwrap() {
            let d = aus(m);
            let h = d.html(|_| String::new());
            assert!(!h.is_empty(), "{} fehlt", d.muster);
            // Im SVG brechen lange Texte um, deshalb zählt der Anfang jedes Worts.
            let mut b = vec![];
            blaetter(&d.daten, &mut b);
            for x in b.iter().filter(|x| !["punkt", "spanne", "bis_jetzt", "mehr", "weniger", "Vergangenheit"].contains(&x.as_str())) {
                for w in x.split_whitespace() { let w: String = maskiere(w).chars().take(8).collect(); assert!(h.contains(&w), "{}: „{w}“ aus „{x}“ fehlt", d.muster); }
            }
        }
        // Zum Ansehen im Browser: MUSTER_ANSEHEN=datei.html cargo test -p gemeinsam jedes_muster
        if let Ok(pfad) = std::env::var("MUSTER_ANSEHEN") {
            let alle = k["muster"].as_array().unwrap().iter().map(|m| aus(m).html(|_| String::new())).collect::<String>();
            std::fs::write(pfad, format!("<!doctype html><html lang=\"de\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><style>{}</style><main><article class=\"zettel lesetext\">{alle}</article></main></html>", include_str!("../../frontend/stil.css"))).unwrap();
        }
    }

    #[test]
    fn text_der_ki_wird_nie_zu_html() {
        for m in katalog()["muster"].as_array().unwrap() {
            fn vergifte(v: &mut Value) { match v { Value::Object(o) => o.values_mut().for_each(vergifte), Value::Array(a) => a.iter_mut().for_each(vergifte), x => *x = json!("<img onerror=\"x\">") } }
            let mut d = aus(m);
            vergifte(&mut d.daten);
            d.bild = Some(Bildnachweis { id: 1, titel: "<img onerror".into(), urheber: "<img onerror".into(), lizenz: "\"<img onerror".into(), seite: "javascript:x".into(), ..Default::default() });
            let h = d.html(|n| format!("/api/bild/{n}"));
            assert!(!h.contains("<img onerror") && !h.contains("href=\"javascript"), "{}", d.muster);
        }
    }

    #[test]
    fn zeichnungen_aus_mustern() {
        let k = katalog();
        let alle: Vec<&str> = k["muster"].as_array().unwrap().iter().filter(|m| aus(m).grafik().is_some()).map(|m| m["id"].as_str().unwrap()).collect();
        assert_eq!(alle, ["darstellungswechsel", "ursachenkette", "wirkungsgefuege", "begriffsnetz", "ablauf", "kreislauf", "figurennetz"]);
    }

    #[test]
    fn selbst_abfragen_mit_geprueften_fragen() {
        let f = |id, frage: &str| Frage { id, stufe: 1, frage: frage.into(), antwort: format!("A{id}"), falsch: vec!["x".into(), "y".into()] };
        let mut i = Inhalt { fragen: vec![f(0, "Was ist ein Vorhof?"), f(1, "Welche Aussage stimmt?"), f(2, "Warum gibt es Klappen?"), f(3, "Warum schlägt es?"), f(4, "Wo liegt es?"), f(5, "Wie heißt es?")], ..Default::default() };
        assert!(i.abruf().is_none(), "ältere Lernzettel bleiben gleich");
        i.muster.push(Darstellung::default());
        let k: Vec<String> = liste(&i.abruf().unwrap().daten, "karten").iter().map(|k| klar(&k["antwort"])).collect();
        assert_eq!(k, ["A2", "A0", "A4"]);
    }
}
