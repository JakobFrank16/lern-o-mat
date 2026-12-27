//! Lernzettel als einzelne HTML-Datei zum Weitergeben.
use gemeinsam::grafik::maskiere as e;
use gemeinsam::zettel::stichwort;
use gemeinsam::*;

/// Das Stichwort vor dem Doppelpunkt fett.
fn hervor(s: &str) -> String { match stichwort(s) { (Some(w), t) => format!("<strong>{}:</strong> {}", e(w), e(t)), _ => e(s) } }

fn begriffe(a: &[String]) -> String {
    if a.is_empty() { return String::new(); }
    format!("<h3>Begriffe</h3><dl class=\"begriffe\">{}</dl>", a.iter().map(|x| match stichwort(x) { (Some(w), t) => format!("<div><dt>{}</dt><dd>{}</dd></div>", e(w), e(t)), _ => format!("<div><dt>{}</dt></div>", e(x)) }).collect::<String>())
}

/// Nebensächliches ist eingeklappt wie in der App.
fn aufdecken(titel: &str, innen: &str) -> String { if innen.is_empty() { String::new() } else { format!("<details class=\"mehr\"><summary>{titel}</summary><div>{innen}</div></details>") } }

fn liste(titel: &str, a: &[String]) -> String {
    if a.is_empty() { return String::new(); }
    format!("<h3>{titel}</h3><ul>{}</ul>", a.iter().map(|x| format!("<li>{}</li>", hervor(x))).collect::<String>())
}

fn grafik(g: &Grafik) -> String {
    if !g.brauchbar() { return String::new(); }
    let innen = g.svg().unwrap_or_else(|| {
        let z = |a: &[String], t: &str| format!("<tr>{}</tr>", a.iter().map(|c| format!("<{t}>{}</{t}>", e(c))).collect::<String>());
        format!("<div class=\"scroll\"><table>{}{}</table></div>", z(&g.kopf(), "th"), g.zeilen.iter().map(|r| z(r, "td")).collect::<String>())
    });
    format!("<figure>{innen}<figcaption>{}</figcaption></figure>", e(&g.titel))
}

fn kapitel(k: &Kapitel, bild: &impl Fn(i64) -> String) -> String {
    let i = &k.inhalt;
    let warnung = if k.aus_aufschrieben { "" } else if !i.quellen.is_empty() { "<p class=\"warnung\">Aus dem Internet: Dieses Kapitel beruht nicht auf dem Unterricht.</p>" } else { "<p class=\"warnung\">Nicht aus dem Unterricht: Dieses Kapitel beruht auf allgemeinem Wissen der KI.</p>" };
    let hinweis = if i.hinweis.is_empty() { String::new() } else { format!("<p class=\"leise\">Hinweis: {}</p>", e(&i.hinweis)) };
    let schritte = i.erklaerschritte.iter().enumerate().map(|(n, s)| {
        let beispiel = i.beispiele.iter().filter(|b| b.schritt == n).map(|b| format!("<p class=\"beispiel\"><strong>Beispiel:</strong> {}</p>", e(&b.text))).collect::<String>();
        format!("<li>{}{beispiel}</li>", e(s))
    }).collect::<String>();
    let fragen = i.fragen.iter().map(|f| format!("<details><summary>{}</summary><p>{}</p></details>", e(&f.frage), e(&f.antwort))).collect::<String>();
    let mehr = if i.empfehlungen.is_empty() { String::new() } else { format!("{}<p class=\"leise\">Steht nicht in den Aufschrieben. Frag nach, ob es drankommt.</p>", liste("Laut Bildungsplan auch wichtig", &i.empfehlungen)) };
    let quellen = if i.quellen.is_empty() { String::new() } else { format!("<h3>Quellen</h3><ul>{}</ul>", i.quellen.iter().map(|q| format!("<li><a href=\"{}\">{}</a><br><small>{}</small></li>", e(&q.url), e(&q.titel), e(&q.angaben()))).collect::<String>()) };
    let mut bilder = i.uebersicht(&k.thema).map(|g| grafik(&g)).unwrap_or_default();
    if i.abbildungen.is_empty() { bilder += &grafik(&i.grafik); }
    for a in &i.abbildungen { bilder += &grafik(&a.grafik); }
    let (fotos, muster): (Vec<_>, Vec<_>) = i.muster.iter().cloned().chain(i.abruf()).partition(|d| d.bild.is_some());
    let zeige = |l: Vec<Darstellung>| l.iter().map(|d| d.html(bild)).collect::<String>();
    let wichtig = if i.kernpunkte.is_empty() || stichpunkte::gegliedert(&i.kernpunkte) { "" } else { "<h3>Das Wichtigste</h3>" }.to_string() + &stichpunkte::html(&i.kernpunkte);
    let schritte = if schritte.is_empty() { schritte } else { format!("<ol>{schritte}</ol>") };
    format!("<section class=\"zettel\"><h2>{}</h2><p class=\"merksatz\">{}</p>{}<div class=\"bildreihe\">{bilder}</div>{}{}{}<div class=\"mehrere\">{}{}{}</div></section>",
        e(&k.thema), e(&i.ueberblick), zeige(fotos), wichtig, zeige(muster), begriffe(&i.begriffe), aufdecken("Schritt für Schritt erklärt", &schritte), aufdecken("Abfrage: erst überlegen, dann antippen", &fragen),
        aufdecken("Quellen und Hinweise", &format!("{warnung}{hinweis}{}{mehr}{quellen}", liste("Geprüft", &i.pruefung))))
}

/// `bild`: ein gespeichertes Bild als Adresse, die es schon enthält. So braucht die Datei kein Internet.
pub fn html(z: &ZettelKurz, alle: &[Kapitel], bild: impl Fn(i64) -> String) -> String {
    format!("<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title><style>{css}</style></head>\
        <body><main class=\"{farbe}\"><p class=\"leise\">{f}, Klasse {k}</p><h1>{t}</h1>{kapitel}</main></body></html>",
        t = e(&z.titel), f = e(&z.fach), k = z.klasse, farbe = stichpunkte::farbe(&z.fach), css = include_str!("../../frontend/stil.css"), kapitel = alle.iter().map(|k| kapitel(k, &bild)).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maskiert_html() {
        let z = ZettelKurz { id: 1, titel: "<script>x</script>".into(), fach: "A&B".into(), klasse: 10, freigegeben: false, kapitel: vec![], fragen: 0, erstellt: 0, freigabe: None, lesen: true, quiz: true };
        let g = Grafik { typ: GrafikTyp::Ablauf, punkte: vec!["<svg onload=x>".into(), "b".into()], ..Default::default() };
        let i = Inhalt { ueberblick: "<img src=x>".into(), erklaerschritte: vec!["s".into()], abbildungen: vec![Abbildung { schritt: 0, grafik: g }], beispiele: vec![Beispiel { schritt: 0, text: "<b>".into() }], ..Default::default() };
        let h = html(&z, &[Kapitel { id: 1, thema: "T".into(), aus_aufschrieben: false, inhalt: i.clone() }], |_| String::new());
        let q = html(&z, &[Kapitel { id: 1, thema: "T".into(), aus_aufschrieben: false, inhalt: Inhalt { quellen: vec![Quelle { titel: "<i>".into(), url: "https://de.wikipedia.org/wiki/X".into(), ..Default::default() }], ..i } }], |_| String::new());
        assert!(!q.contains("<i>") && q.contains("Aus dem Internet") && q.contains("href=\"https://de.wikipedia.org/wiki/X\""));
        assert!(!h.contains("<script>") && !h.contains("<img") && !h.contains("<svg onload") && !h.contains("<b>") && h.contains("A&amp;B") && h.contains("Nicht aus dem Unterricht") && h.contains("<figure><svg"));
    }
}
