//! Liste der Lernzettel und die Ansicht eines Zettels.
use crate::{Wer, glas::Symbol, konto::Sicher, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn Liste() -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let admin = move || wer.with(|w| w.as_ref().is_some_and(|i| i.admin));
    let suche = RwSignal::new(String::new());
    view! { <h1>"Lernzettel"</h1><label class="suche glas"><Symbol name="suche"/><input type="search" placeholder="Suchen" aria-label="Lernzettel suchen" bind:value=suche/></label>
    {lade::<Vec<ZettelKurz>>("/api/zettel").zeige(move |mut alle| {
        if alle.is_empty() {
            return view! { <div class="zettel"><p>{if admin() { "Noch keine Zettel. Erstelle deinen ersten mit dem Plus auf der Seite „Lernen“." } else { "Noch keine Zettel für dich freigegeben. Öffne den Link, den du bekommen hast, oder schau später wieder vorbei." }}</p></div> }.into_any();
        }
        let wort = suche.get().trim().to_lowercase();
        alle.retain(|z| [&z.fach, &z.titel].into_iter().chain(&z.kapitel).any(|t| t.to_lowercase().contains(&wort)));
        if alle.is_empty() { return view! { <p class="leise">"Nichts gefunden."</p> }.into_any(); }
        let mut faecher: Vec<String> = alle.iter().map(|z| z.fach.clone()).collect();
        faecher.dedup();
        faecher.into_iter().map(|f| {
            let zeilen = alle.iter().filter(|z| z.fach == f).map(|z| view! {
                <a class="zeile" href=format!("#/zettel/{}", z.id)>
                    <span><strong>{z.titel.clone()}</strong><br/><span class="leise">{format!("Klasse {} · {} · {}", z.klasse, if z.kapitel.len() == 1 { "1 Thema".into() } else { format!("{} Themen", z.kapitel.len()) }, if !z.quiz { "ohne Quiz".into() } else if z.fragen == 1 { "1 Frage".into() } else { format!("{} Fragen", z.fragen) })}</span></span>
                    {admin().then(|| if z.freigegeben { view! { <span class="schild gut">"für alle"</span> }.into_any() } else { ().into_any() })}
                </a>
            }).collect_view();
            view! { <div class="zettel"><h2>{f}</h2>{zeilen}</div> }
        }).collect_view().into_any()
    })} }
}

pub fn punkte(titel: &'static str, a: Vec<String>) -> impl IntoView {
    (!a.is_empty()).then(|| view! { <h3>{titel}</h3><ul>{a.into_iter().map(|x| view! { <li>{x}</li> }).collect_view()}</ul> })
}

#[component]
pub fn GrafikBild(g: Grafik) -> impl IntoView {
    // Das SVG zeichnet `gemeinsam`; aller Text darin ist maskiert.
    let titel = g.titel.clone();
    let innen = g.brauchbar().then(|| match g.svg() {
        Some(s) => view! { <div inner_html=s></div> }.into_any(),
        None => view! { <div class="scroll"><table>
            <thead><tr>{g.kopf().into_iter().map(|c| view! { <th>{c}</th> }).collect_view()}</tr></thead>
            <tbody>{g.zeilen.into_iter().map(|z| view! { <tr>{z.into_iter().map(|c| view! { <td>{c}</td> }).collect_view()}</tr> }).collect_view()}</tbody>
        </table></div> }.into_any(),
    });
    innen.map(|i| view! { <figure>{i}<figcaption>{titel}</figcaption></figure> })
}

/// Ein Erklärschritt mit Grafik und Beispiel. `weg`: Knopf zum Entfernen, nur für den Admin.
pub fn schritt(i: &Inhalt, n: usize, weg: Option<Callback<(&'static str, usize)>>) -> impl IntoView + use<> {
    let knopf = move |art, text| weg.map(|w| view! { <Sicher text tu=move |()| w.run((art, n))/> });
    view! {
        {i.erklaerschritte.get(n).cloned().unwrap_or_else(|| i.ueberblick.clone())}
        {i.abbildungen.iter().filter(|a| a.schritt == n).map(|a| view! { <GrafikBild g=a.grafik.clone()/>{knopf("grafik", "Grafik entfernen")} }).collect_view()}
        {i.beispiele.iter().filter(|b| b.schritt == n).map(|b| view! { <p class="beispiel"><strong>"Beispiel: "</strong>{b.text.clone()}</p>{knopf("beispiel", "Beispiel entfernen")} }).collect_view()}
    }
}

fn kapitel(k: Kapitel, mehrere: bool, weg: Option<Callback<(i64, &'static str, usize)>>) -> impl IntoView {
    let i = k.inhalt;
    let kid = k.id;
    let weg = weg.map(|w| Callback::new(move |(art, n)| w.run((kid, art, n))));
    let schritte = (0..i.erklaerschritte.len()).map(|n| view! { <li>{schritt(&i, n, weg)}</li> }).collect_view();
    view! { <section id=format!("k{}", k.id)>
        {mehrere.then(|| view! { <h2>{k.thema}</h2> })}
        {(!i.quellen.is_empty()).then(|| view! { <p class="warnung">{if k.aus_aufschrieben { "Aus Aufschrieben, mit Quellen aus dem Internet verglichen oder ergänzt." } else { "Aus dem Internet, nicht aus deinem Unterricht." }}</p> })}
        {(!k.aus_aufschrieben && i.quellen.is_empty()).then(|| view! { <p class="warnung">"Nicht aus deinem Unterricht: Zu diesem Thema gab es keine Aufschriebe. Der Abschnitt beruht auf allgemeinem Wissen der KI."</p> })}
        <p>{i.ueberblick}</p>
        {punkte("Das Wichtigste", i.kernpunkte)}
        {punkte("Begriffe", i.begriffe)}
        {i.abbildungen.is_empty().then(|| {
            let da = i.grafik.brauchbar();
            view! { <GrafikBild g=i.grafik/>{weg.filter(|_| da).map(|w| view! { <Sicher text="Grafik entfernen" tu=move |()| w.run(("uebersicht", 0))/> })} }
        })}
        <h3>"Schritt für Schritt erklärt"</h3>
        <ol>{schritte}</ol>
        {(!i.hinweis.is_empty()).then(|| view! { <p class="leise">"Hinweis: "{i.hinweis}</p> })}
        {(!i.pruefung.is_empty()).then(|| view! { <div class="box"><strong>"Geprüft"</strong><ul>{i.pruefung.into_iter().map(|x| view! { <li>{x}</li> }).collect_view()}</ul></div> })}
        {(!i.empfehlungen.is_empty()).then(|| view! { <div class="box"><strong>"Empfehlung: Laut Bildungsplan auch wichtig"</strong><p class="leise">"Das steht nicht in diesem Lernzettel. Frag nach, ob es drankommt."</p><ul>{i.empfehlungen.into_iter().map(|x| view! { <li>{x}</li> }).collect_view()}</ul></div> })}
        {(!i.quellen.is_empty()).then(|| view! { <h3>"Quellen"</h3><ol class="quellen">{i.quellen.into_iter().map(|q| { let angaben = q.angaben(); view! { <li><a href=q.url target="_blank" rel="noreferrer">{q.titel}</a><br/><span class="leise">{angaben}</span></li> } }).collect_view()}</ol> })}
    </section> }
}

pub fn note_schild(n: Option<f64>) -> String { n.map_or("Punkte fehlen noch".into(), |n| format!("Note etwa {}", note_text(n))) }

#[component]
pub fn Eins(id: i64) -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let g = lade::<Zettel>(format!("/api/zettel/{id}"));
    let fehler = RwSignal::new(String::new());
    // Solange die KI noch Grafiken oder Probearbeiten erstellt, ab und zu nachsehen.
    Effect::new(move |_| {
        if g.wert.with(|w| matches!(w, Some(Ok(z)) if z.in_arbeit > 0)) {
            set_timeout(move || g.neu(), std::time::Duration::from_secs(10));
        }
    });
    let probe = move |pid: i64| spawn_local(async move {
        match sende::<Bearbeitung>("POST", &format!("/api/probearbeiten/{pid}/start"), &()).await { Ok(b) => gehe(&format!("/probe/{}", b.id)), Err(e) => fehler.set(e) }
    });
    g.zeige(move |z| {
        let admin = wer.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin));
        let frei = z.kurz.freigegeben;
        let k = z.kurz;
        let mehrere = z.kapitel.len() > 1;
        let titel = RwSignal::new(k.titel.clone());
        let weg = admin.then(|| Callback::new(move |(k, art, n): (i64, &'static str, usize)| spawn_local(async move {
            match sende::<()>("DELETE", &format!("/api/kapitel/{k}/{art}/{n}"), &()).await { Ok(()) => g.neu(), Err(e) => fehler.set(e) }
        })));
        let hat_arbeit = z.probearbeiten.iter().any(|p| !p.alt);
        let nummern: Vec<usize> = z.probearbeiten.iter().enumerate().map(|(i, p)| z.probearbeiten[i..].iter().filter(|x| !x.alt && x.schwer == p.schwer).count()).collect();
        let schwer_da = z.probearbeiten.iter().any(|p| !p.alt && p.schwer);
        let arbeiten = z.probearbeiten.into_iter().zip(nummern).map(|(p, nr)| {
            let pid = p.id;
            let offen = p.bearbeitungen.iter().any(|b| !b.abgegeben);
            let name = if p.alt { format!("Frühere Probearbeit „{}“", p.titel) } else { format!("{}{}", if p.schwer { "Schwere Probearbeit" } else { "Probearbeit" }, if nr > 1 { format!(" {nr}") } else { String::new() }) };
            view! {
                <button class="alt" on:click=move |_| probe(pid)>{format!("{name}{}", if offen { " fortsetzen" } else { "" })}</button>
                {p.bearbeitungen.into_iter().filter(|b| b.abgegeben).map(|b| view! { <a class="zeile" href=format!("#/probe/{}", b.id)><span>{format!("Abgegeben am {}", datum(b.am))}</span><span class="schild">{note_schild(b.note)}</span></a> }).collect_view()}
            }
        }).collect_view();
        view! {
            <article class="zettel lesetext">
                <p class="leise">{format!("{}, Klasse {}", k.fach, k.klasse)}</p>
                <h1>{k.titel}</h1>
                {k.lesen.then(|| view! { <a class="knopf" href=format!("#/lesen/{id}")>"Seite für Seite lesen"</a> })}
                {(!k.lesen).then(|| view! { <p>"Für dich ist hier nur das Üben freigegeben."</p> })}
                {(mehrere && k.lesen).then(|| view! { <div class="inhalt"><strong>"Inhalt"</strong><ol>{z.kapitel.iter().map(|k| {
                    let ziel = format!("k{}", k.id);
                    view! { <li><button class="verweis" on:click=move |_| if let Some(e) = document().get_element_by_id(&ziel) { e.scroll_into_view() }>{k.thema.clone()}</button></li> }
                }).collect_view()}</ol></div> })}
                {k.lesen.then(|| z.kapitel.into_iter().map(|k| kapitel(k, mehrere, weg)).collect_view())}
                <p class="leise">"Von einer KI erstellt. Vergleiche Wichtiges mit deinem Heft."</p>
            </article>
            <div class="zettel">
                <h2>"Üben"</h2>
                <p class="fehler" role="alert">{fehler}</p>
                {(!z.schwierig.is_empty()).then(|| view! { <p>{format!("{} schwierige Fragen kommen zuerst dran.", z.schwierig.len())}</p> })}
                {(k.fragen > 0).then(|| view! { <a class="knopf alt" href=format!("#/karten/{id}")>"Karteikarten"</a><a class="knopf alt" href=format!("#/quiz/{id}")>"Quiz starten"</a> })}
                <button class="alt" on:click=move |_| crate::chat::beginne(Some(id), None, fehler)>"Frag die KI dazu"</button>
                {z.quiz.into_iter().map(|q| view! { <p class="leise">{format!("Quiz am {}: {} von {} richtig", datum(q.am), q.richtig, q.gesamt)}</p> }).collect_view()}
                {arbeiten}
                {hat_arbeit.then(|| view! { <p class="leise">{if schwer_da { "Die Probearbeiten gehen über alle Themen. Die normale hat leichte, mittlere und schwere Aufgaben, die schwere nur mittlere und schwere." } else { "Die Probearbeit geht über alle Themen und hat leichte, mittlere und schwere Aufgaben." }}</p> })}
                {(z.in_arbeit > 0).then(|| view! { <p class="leise" role="status">{"Die KI erstellt noch Grafiken, Beispiele oder Probearbeiten …"}</p> })}
            </div>
            {(k.lesen || admin).then(|| view! { <div class="zettel">
                {k.lesen.then(|| view! { <a class="knopf alt" href=format!("/api/zettel/{id}/export") download="">"Als HTML-Datei speichern"</a> })}
                {admin.then(|| view! {
                    <button class="alt" on:click=move |_| spawn_local(async move {
                        if let Err(e) = sende::<()>("PUT", &format!("/api/zettel/{id}/freigabe"), &serde_json::json!({"freigegeben": !frei})).await { fehler.set(e) }
                        g.neu();
                    })>{if frei { "Nicht mehr für alle freigeben" } else { "Für alle Konten freigeben" }}</button>
                    <a class="knopf alt" href="#/admin/freigaben">"Einzeln für Gruppen freigeben"</a>
                    <a class="knopf alt" href=format!("#/bearbeiten/{id}")>"Inhalt bearbeiten"</a>
                    <details><summary>"Titel ändern"</summary>
                        <input aria-label="Titel" maxlength="120" bind:value=titel/>
                        <button class="alt klein" on:click=move |_| spawn_local(async move {
                            match sende::<()>("PUT", &format!("/api/zettel/{id}/titel"), &serde_json::json!({"titel": titel.get_untracked()})).await { Ok(()) => g.neu(), Err(e) => fehler.set(e) }
                        })>"Speichern"</button>
                    </details>
                    {[(false, "Neue Probearbeit schreiben lassen"), (true, "Neue schwere Probearbeit schreiben lassen")].map(|(schwer, text)| view! { <button class="alt" on:click=move |_| spawn_local(async move {
                        if let Err(e) = sende::<()>("POST", &format!("/api/zettel/{id}/probearbeit?schwer={schwer}"), &()).await { fehler.set(e) }
                        g.neu();
                    })>{text}</button> }).collect_view()}
                    <Sicher text="Zettel löschen" frage="Wirklich löschen? Auch Ergebnisse gehen verloren." klasse="alt weg" tu=move |()| spawn_local(async move {
                        match sende::<()>("DELETE", &format!("/api/zettel/{id}"), &()).await { Ok(()) => gehe("/zettel"), Err(e) => fehler.set(e) }
                    })/>
                })}
            </div> })}
        }
    })
}

