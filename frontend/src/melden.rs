//! „Aufgabe stimmt nicht?“ zum Melden, dazu die Liste für den Admin.
use crate::{anfragen::Post, konto::Sicher, netz::*, probe::Fenster};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Kleiner Knopf unter einer beantworteten Aufgabe.
#[component]
pub fn Melden(ort: MeldeOrt) -> impl IntoView {
    let (auf, grund, text) = (RwSignal::new(false), RwSignal::new(None::<u8>), RwSignal::new(String::new()));
    let (fertig, fehler) = (RwSignal::new(false), RwSignal::new(String::new()));
    let sende_ab = move |_| if let Some(g) = grund.get_untracked() {
        let x = NeueMeldung { ort, grund: g, text: text.get_untracked().trim().chars().take(MELDUNG_LAENGE).collect() };
        spawn_local(async move { match sende::<()>("POST", "/api/meldungen", &x).await { Ok(()) => { let _ = fertig.try_set(true); let _ = auf.try_set(false); } Err(e) => { let _ = fehler.try_set(e); } } });
    };
    view! { <div class="melden">
        {move || if fertig.get() { view! { <p class="leise" role="status">"Danke! Der Admin schaut sich die Aufgabe an."</p> }.into_any() } else { view! { <button type="button" class="verweis" on:click=move |_| { fehler.set(String::new()); auf.set(true) }>"Aufgabe stimmt nicht?"</button> }.into_any() }}
        <Fenster auf titel="Was stimmt nicht?">
            <div class="zeilen-wahl" role="radiogroup" aria-label="Grund">{MELDEGRUENDE.into_iter().enumerate().map(|(i, t)| { let an = move || grund.get() == Some(i as u8); view! { <button type="button" class="zeile-wahl" role="radio" class:an=an aria-checked=move || an().to_string() on:click=move |_| grund.set(Some(i as u8))><strong>{t}</strong></button> } }).collect_view()}</div>
            <label class="feld"><span>"Möchtest du etwas dazu schreiben?"</span><textarea rows="2" maxlength=MELDUNG_LAENGE prop:value=text on:input=move |ev| text.set(event_target_value(&ev))></textarea></label>
            <p class="leise">"Der Admin sieht die Aufgabe, den Grund und deinen Text. Dein Name und deine Antwort stehen nicht dabei."</p>
            <p class="fehler" role="alert">{fehler}</p>
            <button type="button" class="haupt" disabled=move || grund.get().is_none() on:click=sende_ab>"Melden"</button>
        </Fenster>
    </div> }
}

/// Für den Admin: gemeldete Aufgaben prüfen, verbessern oder löschen.
#[component]
pub fn Meldungen() -> impl IntoView {
    let liste = lade::<Vec<Meldung>>("/api/meldungen");
    let (fehler, post) = (RwSignal::new(String::new()), expect_context::<Post>());
    let weg = move |pfad: String| spawn_local(async move { match sende::<()>("DELETE", &pfad, &()).await { Ok(()) => { liste.neu(); post.neu(); } Err(e) => { let _ = fehler.try_set(e); } } });
    view! {
        <p class="fehler" role="alert">{fehler}</p>
        {liste.zeige(move |l| view! {
            {l.is_empty().then(|| view! { <div class="zettel"><h2>"Meldungen"</h2><p class="leise">"Gerade ist keine Aufgabe gemeldet. Wer beim Üben einen Fehler findet, kann ihn unter der Aufgabe melden."</p></div> })}
            {l.into_iter().map(|x| { let (id, a) = (x.id, x.aufgabe.clone()); view! { <div class="zettel meldung">
                <p class="leise">{format!("{} · {}{}", x.titel, if x.thema.is_empty() { "Probearbeit" } else { &x.thema }, if x.mal > 1 { format!(" · {} Meldungen", x.mal) } else { String::new() })}</p>
                <h2>{a.text.clone()}</h2>
                {(!a.material.is_empty()).then(|| view! { <details><summary>"Material"</summary><p class="material abschrift">{a.material.clone()}</p></details> })}
                <ul>{x.gruende.iter().map(|g| view! { <li>{g.clone()}</li> }).collect_view()}</ul>
                <div class="box"><strong>"So steht es in der App"</strong><p class="abschrift">{a.loesungstext()}</p>{(!a.loesung.is_empty() && a.loesung != a.loesungstext()).then(|| view! { <p class="abschrift leise">{a.loesung.clone()}</p> })}</div>
                <div class="leiste">
                    <button type="button" class="klein" on:click=move |_| weg(format!("/api/meldungen/{id}"))>"Erledigt"</button>
                    <a class="knopf alt klein" href=match x.probe { Some(p) => format!("#/probe-bearbeiten/{p}"), None => format!("#/bearbeiten/{}", x.zettel) }>"Verbessern"</a>
                    {x.loeschbar.then(|| view! { <Sicher text="Aufgabe löschen" tu=move |()| weg(format!("/api/meldungen/{id}/aufgabe"))/> })}
                </div></div> } }).collect_view()}
        })}
    }
}
