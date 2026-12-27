//! Liste der Lernzettel und die Ansicht eines Zettels.
use crate::{Wer, bilder::{self, Verwalter}, freigabe::{FreigabeBlatt, LangDruck}, gestaltung::{gestalt, nach_faechern, wort}, glas::{SchriftRegler, Symbol}, konto::Sicher, netz::*};
use gemeinsam::zettel::stichwort;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Ein Lernzettel in einer Liste. Der Admin hält ihn länger gedrückt, um ihn freizugeben oder zu löschen.
fn zeile(z: &ZettelKurz, lang: LangDruck, mit_fach: bool) -> impl IntoView + use<> {
    let (id, stand) = (z.id, z.freigabe); let an = stand.is_some(); view! {
                <a class="zeile" class:druck=an class:gedrueckt=move || lang.gedrueckt(id) class:gehoben=move || lang.gehoben(id) draggable="false" href=format!("#/zettel/{id}") aria-haspopup=an.then_some("dialog")
                    on:pointerdown=move |ev| if an { lang.runter(&ev, id) } on:pointermove=move |ev| lang.bewegt(&ev) on:pointerup=move |_| lang.weg() on:pointercancel=move |_| lang.weg() on:pointerleave=move |_| lang.weg()
                    on:contextmenu=move |ev| if an { lang.menue(&ev, id) } on:click=move |ev| lang.klick(&ev)>
                    <span><strong>{z.titel.clone()}</strong><br/><span class="leise">{mit_fach.then(|| format!("{} · ", z.fach))}{format!("Klasse {} · {} · {}", z.klasse, if z.kapitel.len() == 1 { "1 Thema".into() } else { format!("{} Themen", z.kapitel.len()) }, if !z.quiz { "ohne Quiz".into() } else if z.fragen == 1 { "1 Frage".into() } else { format!("{} Fragen", z.fragen) })}</span>{stand.map(|s| view! { <br/><span class="schild" class:gut=s.frei()>{s.text()}</span> })}</span>
                </a>
}
}

/// Lernzettel als Zeilen. `neu`: Eine Freigabe hat sich geändert oder ein Zettel ist gelöscht.
#[component]
pub fn Zeilen(l: Vec<ZettelKurz>, #[prop(optional)] mit_fach: bool, neu: Callback<()>) -> impl IntoView {
    let lang = LangDruck::neu();
    view! { {l.iter().map(|z| zeile(z, lang, mit_fach)).collect_view()}
        {move || lang.offen.get().map(|(id, von)| view! { <FreigabeBlatt id von loeschen=true zu=move |geaendert: bool| { lang.zu(); if geaendert { neu.run(()) } }/> })} }
}

#[component]
pub fn Liste() -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let admin = move || wer.with(|w| w.as_ref().is_some_and(|i| i.admin));
    let suche = RwSignal::new(String::new());
    let liste = lade::<Vec<ZettelKurz>>("/api/zettel");
    let lang = LangDruck::neu();
    view! { <h1>{move || wort("seite-zettel")}</h1><label class="suche glas"><Symbol name="suche"/><input type="search" placeholder="Suchen" aria-label="Lernzettel suchen" bind:value=suche/></label>
    {move || (admin() && liste.wert.with(|l| matches!(l, Some(Ok(l)) if !l.is_empty()))).then(|| view! { <p class="leise">"Halte einen Zettel länger gedrückt, um ihn freizugeben oder zu löschen. Am PC geht auch ein Rechtsklick."</p> })}
    {move || lang.offen.get().map(|(id, von)| view! { <FreigabeBlatt id von loeschen=true zu=move |neu: bool| { lang.zu(); if neu { liste.neu() } }/> })}
    {liste.zeige(move |mut alle| {
        if alle.is_empty() {
            return view! { <div class="zettel"><p>{if admin() { "Noch keine Zettel. Erstelle deinen ersten mit dem Plus oben rechts." } else { "Noch keine Zettel für dich freigegeben. Öffne den Link, den du bekommen hast, oder schau später wieder vorbei." }}</p></div> }.into_any();
        }
        let wort = suche.get().trim().to_lowercase();
        alle.retain(|z| [&z.fach, &z.titel].into_iter().chain(&z.kapitel).any(|t| t.to_lowercase().contains(&wort)));
        if alle.is_empty() { return view! { <p class="leise">"Nichts gefunden."</p> }.into_any(); }
        let mut faecher: Vec<String> = alle.iter().map(|z| z.fach.clone()).collect();
        faecher.dedup();
        if gestalt().with(|g| g.liste == 1) {
            return faecher.into_iter().map(|f| view! { <h2 class="fach">{f.clone()}</h2><div class="raster">{alle.iter().filter(|z| z.fach == f).map(|z| view! {
                <a class="zettel" href=format!("#/zettel/{}", z.id)><h3>{z.titel.clone()}</h3><p class="leise">{if z.kapitel.len() > 1 { format!("Klasse {} · {}", z.klasse, z.kapitel.join(", ")) } else { format!("Klasse {}", z.klasse) }}</p></a>
            }).collect_view()}</div> }).collect_view().into_any();
        }
        faecher.into_iter().map(|f| {
            let zeilen = alle.iter().filter(|z| z.fach == f).map(|z| zeile(z, lang, false)).collect_view();
            view! { <div class="zettel"><h2>{f}</h2>{zeilen}</div> }
        }).collect_view().into_any()
    })}
    {move || (!admin()).then(|| view! { <crate::anfragen::Einstieg/> })} }
}

pub fn punkte(titel: String, a: Vec<String>) -> impl IntoView {
    (!a.is_empty()).then(|| view! { <h3>{titel}</h3><ul class="punkte">{a.into_iter().map(|x| view! { <li>{hervor(&x)}</li> }).collect_view()}</ul> })
}

/// „Das Wichtigste“ mit Abschnitten, Formeln und Merksätzen. Ältere Lernzettel ohne Abschnitte bekommen die Überschrift.
pub fn wichtigstes(a: &[String]) -> impl IntoView + use<> {
    // Das HTML baut `gemeinsam`; aller Text darin ist maskiert.
    let (titel, innen) = ((!stichpunkte::gegliedert(a)).then(|| view! { <h3>{wort("wichtigstes")}</h3> }), stichpunkte::html(a));
    (!a.is_empty()).then(|| view! { {titel}<div class="stichpunkte" inner_html=innen></div> })
}

/// Das Stichwort vor dem Doppelpunkt fett, damit man beim Überfliegen hängen bleibt.
fn hervor(s: &str) -> impl IntoView + use<> {
    let (w, t) = stichwort(s);
    let (w, t) = (w.map(|w| format!("{w}: ")), t.to_string());
    view! { {w.map(|w| view! { <strong>{w}</strong> })}{t} }
}

/// Begriff links, Bedeutung rechts.
fn begriffe(a: Vec<String>) -> impl IntoView {
    (!a.is_empty()).then(|| view! { <h3>{wort("begriffe")}</h3><dl class="begriffe">{a.into_iter().map(|x| { let (w, t) = stichwort(&x); match w {
        Some(w) => view! { <div><dt>{w.to_string()}</dt><dd>{t.to_string()}</dd></div> }.into_any(),
        None => view! { <div><dt>{t.to_string()}</dt></div> }.into_any(),
    } }).collect_view()}</dl> })
}

/// Was nicht zum Kern gehört, steckt hinter einem „i“ und öffnet sich erst beim Antippen.
fn aufdecken(titel: String, innen: impl IntoView + 'static) -> impl IntoView {
    view! { <details class="mehr"><summary><Symbol name="info"/><span>{titel}</span></summary><div>{innen}</div></details> }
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

/// Eine Darstellung nach einem Muster aus dem Katalog, auch genaue Bilder.
#[component]
pub fn MusterBild(d: Darstellung) -> impl IntoView {
    // Das HTML baut `gemeinsam`; aller Text darin ist maskiert.
    view! { <div inner_html=d.html(|id| adresse(&format!("/api/bild/{id}")))></div> }
}

/// Das Bild einer Aufgabe zum Beschriften: Stellen mit Nummern, ohne Namen.
#[component]
pub fn AufgabenBild(b: Bildnachweis) -> impl IntoView {
    view! { <div inner_html=muster::bild_mit_nummern(&b, &adresse(&format!("/api/bild/{}", b.id)))></div> }
}

/// Aus einer Darstellung werden gleich Aufgaben. Das macht die App selbst, auch wenn der KI-Rechner aus ist.
#[component]
fn Ueben(kapitel: i64, nr: usize, d: Darstellung) -> impl IntoView {
    let (fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(false));
    let beschriften = d.bild.as_ref().is_some_and(|b| b.punkte.len() > 1);
    (!musteruebung::aus_muster(&d).is_empty()).then(|| view! { <button type="button" class="alt klein" disabled=laeuft on:click=move |_| { laeuft.set(true); spawn_local(async move {
        match sende::<Runde>("POST", &format!("/api/kapitel/{kapitel}/ueben/{nr}"), &()).await { Ok(r) => gehe(&format!("/quizrunde/{}", r.id)), Err(e) => { let _ = fehler.try_set(e); let _ = laeuft.try_set(false); } }
    }) }>{if beschriften { "Beschriften üben" } else { "Damit üben" }}</button><p class="fehler" role="alert">{fehler}</p> })
}

/// Ein Erklärschritt mit Grafik und Beispiel. `weg`: Knopf zum Entfernen, nur für den Admin.
pub fn schritt(i: &Inhalt, n: usize, weg: Option<Callback<(&'static str, usize)>>) -> impl IntoView + use<> {
    let knopf = move |art, text| weg.map(|w| view! { <Sicher text tu=move |()| w.run((art, n))/> });
    view! {
        {i.erklaerschritte.get(n).cloned().unwrap_or_else(|| i.ueberblick.clone())}
        {i.abbildungen.iter().filter(|a| a.schritt == n).map(|a| view! { <GrafikBild g=a.grafik.clone()/>{knopf("grafik", "Grafik entfernen")} }).collect_view()}
        {i.muster.iter().filter(|d| d.schritt == n).map(|d| view! { <MusterBild d=d.clone()/> }).collect_view()}
        {i.beispiele.iter().filter(|b| b.schritt == n).map(|b| view! { <p class="beispiel"><strong>"Beispiel: "</strong>{b.text.clone()}</p>{knopf("beispiel", "Beispiel entfernen")} }).collect_view()}
    }
}

/// `weg`: entfernt eine Grafik oder ein Beispiel. Die Knöpfe dafür erscheinen erst, wenn `aendern` an ist.
fn kapitel(k: Kapitel, mehrere: bool, uebt: bool, aendern: RwSignal<bool>, bilder_von: Option<Verwalter>, weg: Callback<(i64, &'static str, usize)>) -> impl IntoView {
    let i = k.inhalt;
    let kid = k.id;
    let knopf = move |art: &'static str, n: usize, text: &'static str| view! { <Show when=move || aendern.get()><Sicher text tu=move |()| weg.run((kid, art, n))/></Show> };
    let herkunft = match (k.aus_aufschrieben, i.quellen.is_empty()) { (true, true) => "Aus Aufschrieben", (true, false) => "Aus Aufschrieben und Internet", (false, false) => "Aus dem Internet", _ => "Allgemeines Wissen der KI" };
    let warnung = match (k.aus_aufschrieben, i.quellen.is_empty()) {
        (true, true) => "",
        (true, false) => "Aus Aufschrieben, mit Quellen aus dem Internet verglichen oder ergänzt.",
        (false, false) => "Aus dem Internet, nicht aus deinem Unterricht. Vergleiche es mit dem, was ihr gemacht habt.",
        _ => "Zu diesem Thema gab es keine Aufschriebe. Der Abschnitt beruht auf allgemeinem Wissen der KI.",
    };
    let bilder = {
        let mut b: Vec<AnyView> = i.uebersicht(&k.thema).into_iter().map(|g| view! { <GrafikBild g/> }.into_any()).collect();
        if i.abbildungen.is_empty() && i.grafik.brauchbar() { b.push(view! { <div><GrafikBild g=i.grafik.clone()/>{knopf("uebersicht", 0, "Grafik entfernen")}</div> }.into_any()); }
        b.extend(i.abbildungen.iter().map(|a| view! { <div><GrafikBild g=a.grafik.clone()/>{knopf("grafik", a.schritt, "Grafik entfernen")}</div> }.into_any()));
        b
    };
    let muster = |foto: bool| i.muster.iter().enumerate().filter(|(_, d)| d.bild.is_some() == foto).map(|(n, d)| view! { <MusterBild d=d.clone()/>
        {uebt.then(|| view! { <Ueben kapitel=kid nr=n d=d.clone()/> })}{bilder_von.filter(|_| foto).map(|v| view! { <bilder::Knoepfe v kapitel=kid d=d.clone()/> })}{knopf("muster", n, if foto { "Bild entfernen" } else { "Darstellung entfernen" })} }).collect_view();
    let (mut fotos, mut muster, abruf) = (Some(muster(true)), Some(muster(false)), i.abruf().map(|d| view! { <MusterBild d/> }));
    let schritte = i.erklaerschritte.iter().enumerate().map(|(n, s)| view! { <li>{s.clone()}
        {i.beispiele.iter().filter(|b| b.schritt == n).map(|b| view! { <p class="beispiel"><strong>"Beispiel: "</strong>{b.text.clone()}</p>{knopf("beispiel", n, "Beispiel entfernen")} }).collect_view()}
    </li> }).collect_view();
    let hinweise = i.pruefung.len() + usize::from(!i.hinweis.is_empty()) + usize::from(!i.empfehlungen.is_empty());
    let quellen_titel = format!("{}{}", if i.quellen.is_empty() { "Hinweise" } else { "Quellen und Hinweise" }, if hinweise > 0 { format!(" ({hinweise})") } else { String::new() });
    let mehr = (!warnung.is_empty() || hinweise > 0).then(|| aufdecken(quellen_titel, view! {
        {(!warnung.is_empty()).then(|| view! { <p>{warnung}</p> })}
        {(!i.hinweis.is_empty()).then(|| view! { <p>"Hinweis: "{i.hinweis}</p> })}
        {(!i.pruefung.is_empty()).then(|| view! { <strong>"Geprüft"</strong><ul>{i.pruefung.into_iter().map(|x| view! { <li>{x}</li> }).collect_view()}</ul> })}
        {(!i.empfehlungen.is_empty()).then(|| view! { <strong>"Laut Bildungsplan auch wichtig"</strong><p class="leise">"Das steht nicht in diesem Lernzettel. Frag nach, ob es drankommt."</p><ul>{i.empfehlungen.into_iter().map(|x| view! { <li>{x}</li> }).collect_view()}</ul> })}
        {(!i.quellen.is_empty()).then(|| view! { <strong>"Quellen"</strong><ol class="quellen">{i.quellen.into_iter().map(|q| { let angaben = q.angaben(); view! { <li><a href=q.url target="_blank" rel="noreferrer">{q.titel}</a><br/><span class="leise">{angaben}</span></li> } }).collect_view()}</ol> })}
    }));
    let (mut bilder, mut kernpunkte, mut woerter) = (Some(bilder), Some(i.kernpunkte), Some(i.begriffe));
    let teile = gestalt().with(|g| g.zettelseite.clone()).into_iter().map(|t| match t {
        ZettelTeil::Grafiken => view! { {fotos.take()}{bilder.take().filter(|b| !b.is_empty()).map(|b| view! { <div class="bildreihe">{b}</div> })} }.into_any(),
        ZettelTeil::Wichtigstes => view! { {wichtigstes(&kernpunkte.take().unwrap_or_default())}{muster.take()} }.into_any(),
        ZettelTeil::Begriffe => begriffe(woerter.take().unwrap_or_default()).into_any(),
    }).collect_view();
    view! { <section id=format!("k{}", k.id)>
        {mehrere.then(|| view! { <h2>{k.thema}</h2> })}
        <p class="merksatz">{i.ueberblick}</p>
        {teile}
        {bilder_von.map(|v| view! { <bilder::Dazu v kapitel=kid/> })}
        {abruf}
        <div class="mehrere">
            {(!i.erklaerschritte.is_empty()).then(|| aufdecken(wort("schritte"), view! { <ol>{schritte}</ol> }))}
            {mehr}
        </div>
        <p class="leise">{herkunft}</p>
    </section> }
}

/// Für den Admin: Sind die Stichpunkte zu knapp oder zu lang, schreibt die KI sie um.
fn laenge(id: i64, z: &Zettel, mehrere: bool, tu: Callback<(i64, bool)>) -> impl IntoView + use<> {
    let zeilen = z.kapitel.iter().filter(|k| !k.inhalt.kernpunkte.is_empty()).map(|k| {
        let (nr, a) = (k.id, z.anpassungen.iter().find(|a| a.kapitel == k.id).cloned());
        let laeuft = a.as_ref().is_some_and(|a| a.laeuft);
        let stand = a.map(|a| match a {
            a if a.laeuft => view! { <p class="leise" role="status">{if a.fortschritt.is_empty() { "Die KI ist gleich dran …".to_string() } else { a.fortschritt }}</p> }.into_any(),
            a if !a.fehler.is_empty() => view! { <p class="fehler" role="status">{a.fehler}</p> }.into_any(),
            a => view! { <p class="leise" role="status">{if a.mehr { "Die Stichpunkte sind jetzt ausführlicher. " } else { "Die Stichpunkte sind jetzt kürzer. " }}<a href=format!("#/bearbeiten/{id}")>"Frühere Fassung zurückholen"</a></p> }.into_any(),
        });
        view! { <div class="laenge">
            {mehrere.then(|| view! { <strong>{k.thema.clone()}</strong> })}
            <div class="zwei"><button class="alt" disabled=laeuft on:click=move |_| tu.run((nr, true))>"Ausführlicher"</button><button class="alt" disabled=laeuft on:click=move |_| tu.run((nr, false))>"Kürzer"</button></div>
            {stand}
        </div> }
    }).collect_view();
    view! { <details class="zettel" open=!z.anpassungen.is_empty()><summary>"Länge anpassen"</summary>
        <p class="leise">"Sind die Stichpunkte zu knapp oder zu lang? Die KI schreibt sie um. Quiz und Fortschritt bleiben."</p>
        {zeilen}
    </details> }
}

/// Schweizer Noten und Punkte der Oberstufe stehen so da, wie sie im Notenschlüssel heißen.
pub fn note_schild(n: Option<String>) -> String { n.map_or("Punkte fehlen noch".into(), |n| if n.ends_with("Punkte") || n.ends_with("Punkt") { n } else { format!("Note {n}") }) }

/// Lädt in fünf Sekunden neu. Solange ein Fenster offen ist, wartet es, sonst wäre darin alles weg.
fn sieh_nach(g: Geladen<Zettel>) {
    set_timeout(move || if document().query_selector("dialog[open]").ok().flatten().is_some() { sieh_nach(g) } else { g.neu() }, std::time::Duration::from_secs(5));
}

#[component]
pub fn Eins(id: i64) -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let g = lade::<Zettel>(format!("/api/zettel/{id}"));
    let fehler = RwSignal::new(String::new());
    // Solange die KI noch Grafiken zeichnet, ab und zu nachsehen.
    Effect::new(move |_| {
        if g.wert.with(|w| matches!(w, Some(Ok(z)) if z.in_arbeit > 0 || z.anpassungen.iter().any(|a| a.laeuft))) {
            sieh_nach(g);
        }
    });
    let aendern = RwSignal::new(false);
    let freigabe = RwSignal::new(false);
    let tu = move |art: &'static str, pfad: String, daten: serde_json::Value| spawn_local(async move {
        match sende::<()>(art, &pfad, &daten).await { Ok(()) => { fehler.set(String::new()); g.neu() } Err(e) => fehler.set(e) }
    });
    let verwalter = wer.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin)).then(|| Verwalter::neu(id, aendern, Callback::new(move |()| g.neu()), fehler));
    // Am PC steht der Lernpfad neben dem Lernzettel. Beides liegt in einem Rahmen, damit eine Einheit den ganzen Platz bekommt.
    let daneben = Memo::new(move |_| if crate::faecher::breit() { crate::faecher::pfad_zu(id).map(|p| p.1) } else { None });
    view! { <div class="leseseite" class:mit-pfad=move || daneben.get().is_some()><div class="lese-mitte">{move || freigabe.get().then(|| view! { <FreigabeBlatt id zu=move |neu: bool| { freigabe.set(false); if neu { g.neu() } }/> })}
    {g.zeige(move |z| {
        let admin = wer.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin));
        let k = z.kurz.clone();
        let frei = k.freigegeben;
        let mehrere = z.kapitel.len() > 1;
        let uebt = k.quiz;
        let laenge = admin.then(|| laenge(id, &z, mehrere, Callback::new(move |(k, mehr): (i64, bool)| tu("POST", format!("/api/kapitel/{k}/laenge"), serde_json::json!({"mehr": mehr})))));
        let titel = RwSignal::new(k.titel.clone());
        let weg = Callback::new(move |(k, art, n): (i64, &'static str, usize)| tu("DELETE", format!("/api/kapitel/{k}/{art}/{n}"), serde_json::Value::Null));
        view! {
            {verwalter.map(|v| view! { <bilder::Vorschlaege v/> })}
            <article class=format!("zettel lesetext {}", stichpunkte::farbe(&k.fach))>
                <p class="leise">{format!("{}, Klasse {}", k.fach, k.klasse)}</p>
                <h1>{k.titel}</h1>
                {(!k.lesen).then(|| view! { <p>"Für dich ist hier nur das Üben freigegeben."</p> })}
                {(mehrere && k.lesen).then(|| view! { <div class="inhalt"><strong>"Inhalt"</strong><ol>{z.kapitel.iter().map(|k| {
                    let ziel = format!("k{}", k.id);
                    view! { <li><button class="verweis" on:click=move |_| if let Some(e) = document().get_element_by_id(&ziel) { e.scroll_into_view() }>{k.thema.clone()}</button></li> }
                }).collect_view()}</ol></div> })}
                {k.lesen.then(|| z.kapitel.into_iter().map(|k| kapitel(k, mehrere, uebt, aendern, verwalter, weg)).collect_view())}
                {(z.in_arbeit > 0).then(|| view! { <p class="leise" role="status">"Die KI arbeitet noch an Grafiken, Tipps oder Probearbeiten …"</p> })}
                <p class="leise">"Von einer KI erstellt. Vergleiche Wichtiges mit deinem Heft."</p>
            </article>
            {if nach_faechern() { view! { <Leseleiste id planbar=k.lesen && k.quiz lesbar=k.lesen fehler/> }.into_any() } else { view! { <a class="knopf" href=format!("#/lernen/{id}")>{move || wort("damit-lernen")}</a> }.into_any() }}
            {k.lesen.then(|| view! {
                <a class="knopf alt" href=format!("#/lesen/{id}")>{move || wort("seitenweise")}</a>
                <a class="knopf alt" href=format!("#/abend/{id}")>"Kurz vor der Arbeit: das Wichtigste"</a>
                <a class="knopf alt" href=adresse(&format!("/api/zettel/{id}/export")) download="">"Als HTML-Datei speichern"</a>
            })}
            <p class="fehler" role="alert">{fehler}</p>
            {laenge}
            {admin.then(|| view! { <details class="zettel"><summary>"Verwalten"</summary>
                <button class="alt" on:click=move |_| tu("PUT", format!("/api/zettel/{id}/freigabe"), serde_json::json!({"freigegeben": !frei}))>{if frei { "Nicht mehr für alle freigeben" } else { "Für alle Konten freigeben" }}</button>
                <button class="alt" on:click=move |_| freigabe.set(true)>"Für Personen oder Gruppen freigeben"</button>
                <a class="knopf alt" href="#/admin/freigaben">"Nur einzelne Teile freigeben"</a>
                <a class="knopf alt" href=format!("#/bearbeiten/{id}")>"Inhalt bearbeiten"</a>
                <Sicher text="Darstellungen neu erstellen lassen" frage="Wirklich? Das ersetzt Grafiken, genaue Bilder, andere Darstellungen und Beispiele." klasse="alt" tu=move |()| tu("POST", format!("/api/zettel/{id}/grafiken"), serde_json::Value::Null)/>
                <label class="wahl"><input type="checkbox" class="schalter" role="switch" bind:checked=aendern/><span>"Bilder ändern oder hinzufügen, Grafiken und Beispiele entfernen"</span></label>
                <details><summary>"Titel ändern"</summary>
                    <input aria-label="Titel" maxlength="120" bind:value=titel/>
                    <button class="alt klein" on:click=move |_| tu("PUT", format!("/api/zettel/{id}/titel"), serde_json::json!({"titel": titel.get_untracked()}))>"Speichern"</button>
                </details>
                <Sicher text="Zettel löschen" frage="Wirklich löschen? Auch Ergebnisse gehen verloren." klasse="alt weg" tu=move |()| spawn_local(async move {
                    match sende::<()>("DELETE", &format!("/api/zettel/{id}"), &()).await { Ok(()) => gehe("/"), Err(e) => fehler.set(e) }
                })/>
            </details> })}
        }
    })}</div>
    {move || daneben.get().map(|p| view! { <aside class="lese-rand"><crate::pfad::Seite id=p im_fach=true/></aside> })}</div> }
}

/// Unten beim Lesen: weiter im Lernpfad, eine Frage stellen, Schrift ändern.
#[component]
fn Leseleiste(id: i64, planbar: bool, lesbar: bool, fehler: RwSignal<String>) -> impl IntoView {
    let auf = RwSignal::new(false);
    let ziel = Memo::new(move |_| crate::faecher::pfad_zu(id));
    view! { <div class="fussleiste leseleiste glas" role="toolbar" aria-label="Lesen">
        <div class="ausklapp" class:auf=auf inert=move || !auf.get()><div><SchriftRegler/></div></div>
        <div class="reihe">
            {move || match ziel.get() {
                Some((fach, p)) => view! { <a class="knopf" href=crate::faecher::adresse(&fach, "pfad", p)>"Weiter im Lernpfad"</a> }.into_any(),
                None if planbar => view! { <a class="knopf" href=format!("#/neuer-pfad/{id}")>"Lernpfad planen"</a> }.into_any(),
                None => view! { <span class="breit"></span> }.into_any(),
            }}
            {lesbar.then(|| view! { <button type="button" class="rund" aria-label="Frag die KI dazu" on:click=move |_| crate::chat::beginne(Some(id), None, fehler)><Symbol name="chat"/></button> })}
            <button type="button" class="rund" class:an=auf aria-label="Schriftgröße" aria-expanded=move || auf.get().to_string() on:click=move |_| auf.update(|a| *a = !*a)><span class="a-gross">"Aa"</span></button>
        </div>
    </div> }
}
