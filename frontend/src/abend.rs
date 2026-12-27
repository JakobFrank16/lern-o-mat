//! Der letzte Abend vor der Arbeit: je Thema das Wichtigste und das beste Bild, dazu die eigenen Fehler. Zum Lesen und zum Drucken, ohne KI.
use crate::{glas::Symbol, netz::*, zettel::{GrafikBild, MusterBild}};
use gemeinsam::*;
use leptos::prelude::*;

/// Mehr eigene Fehler wären am letzten Abend zu viel.
const FEHLER: usize = 8;

/// Ein Bild sagt am letzten Abend mehr als drei. Ein echtes geht vor, dann eine Zeichnung.
fn bestes(i: &Inhalt) -> Option<AnyView> {
    let d = i.muster.iter().find(|d| d.bild.is_some()).or_else(|| i.muster.iter().find(|d| d.grafik().is_some()));
    if let Some(d) = d { return Some(view! { <MusterBild d=d.clone()/> }.into_any()); }
    i.grafiken().into_iter().next().map(|g| view! { <GrafikBild g/> }.into_any())
}

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let heft = lade::<Vec<HeftEintrag>>("/api/fehlerheft");
    lade::<Zettel>(format!("/api/zettel/{id}")).zeige(move |z| {
        if !z.kurz.lesen { return view! { <div class="zettel"><p>"Dieser Lernzettel ist für dich nicht zum Lesen freigegeben."</p></div> }.into_any(); }
        let ueben = StoredValue::new(format!("#/fehler/{}", js_sys::encode_uri_component(&z.kurz.fach)));
        let einzeln = z.kapitel.len() == 1;
        view! { <article class=format!("zettel lesetext abend {}", stichpunkte::farbe(&z.kurz.fach))>
            <p class="leise">{format!("{} · Kurz vor der Arbeit", z.kurz.fach)}</p>
            <h1>{z.kurz.titel.clone()}</h1>
            {z.kapitel.iter().map(|k| { let i = &k.inhalt; let punkte = stichpunkte::kurz(&i.kernpunkte, if einzeln { 10 } else { 6 }); view! { <section>
                {(!einzeln).then(|| view! { <h2>{k.thema.clone()}</h2> })}
                <p class="merksatz">{i.ueberblick.clone()}</p>
                // Das HTML baut `gemeinsam`; aller Text darin ist maskiert.
                <div class="stichpunkte" inner_html=stichpunkte::html(&punkte)></div>
                {bestes(i)}
            </section> } }).collect_view()}
            {move || heft.wert.get().and_then(Result::ok).map(|l| l.into_iter().filter(|e| e.zettel == id).collect::<Vec<_>>()).map(|l| if l.is_empty() { view! { <section><h2>"Deine Fehler"</h2><p>"Du hast gerade keinen offenen Fehler ✓"</p></section> }.into_any() } else { view! { <section><h2>"Das war bei dir schon falsch"</h2>
                <ul class="abend-fehler">{l.into_iter().take(FEHLER).map(|e| { let a = e.aufgabe; view! { <li><span class="abschrift">{a.text.clone()}</span><strong class="abschrift">{if a.form == Form::Frei { a.loesung.clone() } else { a.loesungstext() }}</strong></li> } }).collect_view()}</ul>
                <a class="knopf alt" href=ueben.get_value()>"Fehler noch einmal üben"</a></section> }.into_any() })}
        </article>
        <button type="button" on:click=move |_| { let _ = window().print(); }>"Drucken oder als PDF speichern"</button>
        <a class="knopf alt" href=format!("#/zettel/{id}")>"Zum ganzen Lernzettel"</a>
        <p class="leise schlaf"><Symbol name="uhr"/>"Lies es einmal durch, sag es laut mit eigenen Worten, und dann schlaf. Im Schlaf merkt sich dein Kopf, was du gelernt hast."</p> }.into_any()
    })
}
