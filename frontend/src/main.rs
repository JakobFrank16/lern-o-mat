//! Lern-O-Mat im Browser.
mod abend;
mod abfrage;
mod admin;
mod anfragen;
mod arbeiten;
mod aufgabe;
mod bearbeiten;
mod bild;
mod bilder;
mod chat;
mod diagramme;
mod durchgang;
mod erinnern;
mod erstellen;
mod faecher;
mod figur;
mod freigabe;
mod gestaltung;
mod glas;
mod heute;
mod konto;
mod lernen;
mod lesen;
mod melden;
mod netz;
mod pfad;
mod plan;
mod probe;
mod quiz;
mod schreiben;
mod stand;
mod training;
mod vorschau;
mod zettel;

use gemeinsam::Ich;
use leptos::prelude::*;
use leptos::task::spawn_local;
use glas::{Einstellungen, Stil, Symbol, TabLeiste};
use netz::*;
use wasm_bindgen::{JsCast, closure::Closure};

#[derive(Clone, Copy)]
pub struct Wer(pub RwSignal<Option<Ich>>);

fn weg() -> Vec<String> {
    let h = window().location().hash().unwrap_or_default();
    h.trim_start_matches('#').split('/').filter(|t| !t.is_empty()).map(String::from).collect()
}

#[component]
fn App() -> impl IntoView {
    let ich = RwSignal::new(None::<Ich>);
    let bereit = RwSignal::new(false);
    provide_context(Wer(ich));
    let post = anfragen::Post::leer(Wer(ich));
    provide_context(post);
    let in_vorschau = vorschau().is_some();
    let stil = Stil::neu();
    gestaltung::beginne();
    faecher::beginne();
    provide_context(stil);
    let pfad = RwSignal::new(weg());
    let zuhoeren = Closure::<dyn FnMut()>::new(move || { pfad.set(weg()); window().scroll_to_with_x_and_y(0.0, 0.0); });
    window().set_onhashchange(Some(zuhoeren.as_ref().unchecked_ref()));
    zuhoeren.forget();
    let ohne_netz = RwSignal::new(false);
    let wer_bin_ich = move || spawn_local(async move {
        let r = hole::<Ich>("/api/ich").await;
        ohne_netz.set(r.as_ref().is_err_and(|e| e == KEIN_NETZ));
        ich.set(r.ok());
        bereit.set(true);
    });
    wer_bin_ich();
    // Erst mit der Gestaltung zeigen, sonst springt die Seite beim Laden um.
    let person = Memo::new(move |_| ich.with(|i| i.as_ref().map(|i| (i.id, i.admin))));
    let gestaltet = RwSignal::new(None::<(i64, bool)>);
    Effect::new(move |_| { let p = person.get(); faecher::vergiss(); spawn_local(async move {
        gestaltung::lade_fuer(p.is_none_or(|p| p.1)).await;
        if person.try_get_untracked() != Some(p) { return; }
        gestaltet.set(p);
        if p.is_some() { faecher::vergiss(); faecher::auffrischen(); }
        if in_vorschau && p.is_some() { vorschau::hoere_zu(); }
    }); });

    // Neues zu Lernzettel-Anfragen: beim Anmelden, bei jedem Seitenwechsel und jede halbe Minute.
    Effect::new(move |_| { person.track(); pfad.track(); post.neu(); });
    let frage_nach = Closure::<dyn FnMut()>::new(move || if !document().hidden() { post.neu() });
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(frage_nach.as_ref().unchecked_ref(), 30_000);
    frage_nach.forget();

    let admin = Memo::new(move |_| ich.with(|i| i.as_ref().map(|i| i.admin)));
    let start = Memo::new(move |_| gestaltung::gestalt().with(gemeinsam::Gestaltung::start));
    let neu = Memo::new(move |_| gestaltung::nach_faechern());
    // Wer aus einer Runde oder einem Lernzettel zurückkommt, sieht gleich den neuen Stand.
    Effect::new(move |davor: Option<()>| { let still = pfad.with(|p| p.first().is_some_and(|p| matches!(p.as_str(), "quizrunde" | "probe" | "vokabel-ueben" | "lesen" | "link"))); if davor.is_some() && !still && gestaltet.with_untracked(Option::is_some) { faecher::auffrischen(); } });
    let seite = move || {
        let p = pfad.get();
        let t = |n: usize| p.get(n).cloned().unwrap_or_default();
        let id = t(1).parse::<i64>().unwrap_or(0);
        if t(0) == "link" { return view! { <konto::Link token=t(1)/> }.into_any(); }
        if !bereit.get() { return view! { <p class="leise">"Lädt …"</p> }.into_any(); }
        if ohne_netz.get() { return view! { <div class="zettel"><h1>"Keine Verbindung"</h1><p>"Zum Lernen braucht die App Internet."</p><button on:click=move |_| wer_bin_ich()>"Noch einmal versuchen"</button></div> }.into_any(); }
        if in_vorschau && admin.get().is_none() { return view! { <div class="zettel"><h1>"Vorschau beendet"</h1><p>"Öffne sie im Admin-Bereich neu."</p></div> }.into_any(); }
        let Some(admin) = admin.get() else { if t(0) == "registrieren" { return view! { <konto::Registrieren/> }.into_any(); } return view! { <konto::Anmelden/> }.into_any() };
        if gestaltet.get() != person.get() { return view! { <p class="leise">"Lädt …"</p> }.into_any(); }
        let seite = if p.is_empty() { if neu.get() { "faecher".into() } else { start.get().weg().to_string() } } else { t(0) };
        if neu.get() { match seite.as_str() {
            "fach" if !t(1).is_empty() => return view! { <faecher::Fach name=js_sys::decode_uri_component(&t(1)).map_or_else(|_| t(1), String::from) reiter=t(2) pfad=t(3).parse().unwrap_or(0)/> }.into_any(),
            "termine" => return view! { <heute::Arbeiten/> }.into_any(),
            // Adressen der früheren Ansicht.
            "pfad" if id > 0 => return view! { <faecher::ZuPfad id/> }.into_any(),
            "lernen" | "karten" if id > 0 => return view! { <faecher::ZuZettel id/> }.into_any(),
            "faecher" | "fach" | "zettel" | "lernen" | "karten" | "heute" | "neuer-pfad" if id == 0 => return view! { <faecher::Start/> }.into_any(),
            _ => {}
        } }
        match (seite.as_str(), admin) {
            ("zettel", _) if id > 0 => view! { <zettel::Eins id/> }.into_any(),
            ("quiz", _) => view! { <quiz::Neu zettel=id thema=t(2).parse().unwrap_or(0)/> }.into_any(),
            ("quizrunde", _) => view! { <quiz::Seite id/> }.into_any(),
            ("arbeiten", _) => view! { <arbeiten::Liste/> }.into_any(),
            ("neue-arbeit", _) => view! { <arbeiten::Neu zettel=id/> }.into_any(),
            ("neuer-pfad", _) if id > 0 => view! { <plan::Neu zettel=id/> }.into_any(),
            ("lernen" | "karten", _) if id > 0 => view! { <lernen::Eins id/> }.into_any(),
            // Geplant wird immer von einem Lernzettel aus.
            ("lernen" | "karten" | "neuer-pfad", _) => view! { <lernen::Uebersicht/> }.into_any(),
            ("abend", _) if id > 0 => view! { <abend::Seite id/> }.into_any(),
            ("lesen", _) => view! { <lesen::Seite id/> }.into_any(),
            ("heute", _) => view! { <heute::Seite/> }.into_any(),
            ("fehler", _) => view! { <heute::Fehlerheft fach=js_sys::decode_uri_component(&t(1)).map_or_else(|_| t(1), String::from)/> }.into_any(),
            ("vokabeln", _) if t(1) == "neu" => view! { <training::VokabelNeu fach=js_sys::decode_uri_component(&t(2)).map_or_else(|_| t(2), String::from)/> }.into_any(),
            ("vokabeln", _) if id > 0 => view! { <training::VokabelSeite id/> }.into_any(),
            ("vokabeln", _) => view! { <training::Vokabeln/> }.into_any(),
            ("vokabel-ueben", _) => view! { <training::VokabelUeben id hoeren=t(2) == "hoeren"/> }.into_any(),
            ("schreiben", _) if !t(1).is_empty() => view! { <schreiben::Ueben kuerzel=t(1) id=t(2).parse().unwrap_or(0)/> }.into_any(),
            ("schreiben", _) => view! { <schreiben::Uebersicht/> }.into_any(),
            ("diagramme", _) if !t(1).is_empty() => view! { <diagramme::Lesen kuerzel=t(1)/> }.into_any(),
            ("diagramme", _) => view! { <diagramme::Uebersicht/> }.into_any(),
            ("rechnen", _) if !t(1).is_empty() => view! { <training::Rechnen kuerzel=t(1)/> }.into_any(),
            ("rechnen", _) => view! { <training::Rechenthemen/> }.into_any(),
            ("fortschritt", _) => view! { <stand::Fortschritt/> }.into_any(),
            ("probe", _) => view! { <probe::Seite id/> }.into_any(),
            ("chat", _) if id > 0 => view! { <chat::Seite id/> }.into_any(),
            ("chat", _) => view! { <chat::Liste/> }.into_any(),
            ("pfad", _) => view! { <pfad::Seite id/> }.into_any(),
            ("neu", true) => view! { <erstellen::Neu von=id/> }.into_any(),
            ("anfragen", true) => view! { <admin::Seite bereich="wuensche".to_string()/> }.into_any(),
            ("anfragen", false) => view! { <anfragen::Meine/> }.into_any(),
            ("anfrage", _) if id > 0 => view! { <anfragen::Seite id/> }.into_any(),
            ("anfrage", false) => view! { <anfragen::Neu/> }.into_any(),
            ("neues", _) => view! { <anfragen::Hinweise/> }.into_any(),
            ("vorhaben", true) => view! { <erstellen::Seite id/> }.into_any(),
            ("aufschriebe", true) => view! { <erstellen::Aufschriebe/> }.into_any(),
            ("admin", true) => view! { <admin::Seite bereich=t(1)/> }.into_any(),
            ("bearbeiten", true) => view! { <bearbeiten::Seite id/> }.into_any(),
            ("probe-bearbeiten", true) => view! { <bearbeiten::Probe id/> }.into_any(),
            ("konto" | "profil", _) => view! { <konto::Verwaltung admin/> }.into_any(),
            _ => view! { <zettel::Liste/> }.into_any(),
        }
    };
    let da = move || admin.get().is_some() && pfad.with(|p| p.first().is_none_or(|t| t != "link"));
    // Beim Lesen, Üben und Chatten macht die Tab-Leiste Platz für das Werkzeug.
    let vertieft = Memo::new(move |_| pfad.with(|p| matches!(p.first().map_or("", String::as_str), "lesen" | "quiz" | "quizrunde" | "neue-arbeit" | "probe" | "vokabel-ueben") || (p.len() > 1 && matches!(p[0].as_str(), "rechnen" | "diagramme")) || (p.len() > 1 && p[0] == "chat") || (p.len() > 1 && p[0] == "anfrage" && p[1] != "neu")));
    let wurzel = Memo::new(move |_| pfad.with(|p| p.is_empty() || (p.len() == 1 && matches!(p[0].as_str(), "zettel" | "lernen" | "karten" | "chat" | "fortschritt" | "profil" | "termine" | "faecher"))));
    let zurueck = move |_| { let h = window().history().ok(); if h.as_ref().and_then(|h| h.length().ok()).unwrap_or(0) > 1 { let _ = h.map(|h| h.back()); } else { gehe("/") } };
    view! {
        <main>
            <Show when=da>
                <div class="oben">
                    {move || if wurzel.get() { view! { <span class="marke glas">"Lern-O-Mat"</span> }.into_any() } else { view! { <button type="button" class="glas rund" aria-label="Zurück" on:click=zurueck><Symbol name="zurueck"/></button> }.into_any() }}
                    <div class="glas gruppe">
                        <Show when=move || admin.get() == Some(true) && wurzel.get()><a class="rund" href="#/neu" aria-label="Lernzettel erstellen"><Symbol name="plus"/></a></Show>
                        <a class="rund" href="#/neues" aria-label=move || match post.zahl() { 0 => "Benachrichtigungen".to_string(), n => format!("Benachrichtigungen, {n} neu") }><Symbol name="glocke"/>{move || anfragen::zahl(post.zahl())}</a>
                        {move || if neu.get() { view! { <a class="rund" href="#/profil" aria-label="Profil und Einstellungen"><faecher::Avatar/></a> }.into_any() } else { view! { <button type="button" class="rund" aria-label="Einstellungen" on:click=move |_| stil.blatt.set(true)><Symbol name="regler"/></button> }.into_any() }}
                    </div>
                </div>
            </Show>
            <Show when=move || da() && pfad.with(Vec::is_empty) && gestaltet.get() == person.get()><gestaltung::Willkommen/></Show>
            {seite}
        </main>
        <Show when=move || da() && !vertieft.get()><TabLeiste pfad/></Show>
        <Show when=move || da() && !vertieft.get() && neu.get() && gestaltet.get() == person.get()><faecher::Seitenleiste pfad neues=Signal::derive(move || post.zahl())/></Show>
        <Einstellungen/>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    // Nie ohne die Leiste, die sie als Vorschau kennzeichnet.
    if vorschau().is_some() && !vorschau::im_rahmen() { let _ = window().location().replace("/#/admin/vorschau"); return; }
    mount_to_body(App);
}
