//! Steuerungsebene: Symbole, Tab-Leiste, Lesewerkzeug und Einstellungen. Nur hier gibt es Liquid Glass.
use crate::{gestaltung::{gestalt, nach_faechern}, netz::*};
use gemeinsam::{Gestaltung, Tab};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, prelude::wasm_bindgen};

#[wasm_bindgen]
extern "C" {
    /// Liest den Lesetext vor, nur mit Stimmen auf dem Gerät. Falsch, wenn es keine gibt. Siehe start.js.
    #[wasm_bindgen(js_name = lomLies)]
    fn lies_vor() -> bool;
    #[wasm_bindgen(js_name = lomStill)]
    pub fn still();
    /// Ob das Gerät diese Sprache selbst sprechen kann, zum Beispiel „en“. Siehe start.js.
    #[wasm_bindgen(js_name = lomStimme)]
    fn hat_stimme(sprache: &str) -> bool;
    #[wasm_bindgen(js_name = lomSag)]
    pub fn sag(text: &str, sprache: &str);
    #[wasm_bindgen(js_name = lomSpricht)]
    fn spricht() -> bool;
    /// Ein kurzes Ticken unter dem Finger, wenn das Gerät es kann. Siehe haptik.js.
    #[wasm_bindgen(js_name = lomTick)]
    fn tick_js();
}

/// Ob das Gerät eine eigene Stimme für diese Sprache hat.
pub fn kann_sprechen(sprache: &str) -> bool { !sprache.is_empty() && js_sys::Reflect::has(&window(), &"lomStimme".into()).unwrap_or(false) && hat_stimme(sprache) }
/// Fehlt das Skript, geht alles andere weiter.
pub fn tick() { if js_sys::Reflect::has(&window(), &"lomTick".into()).unwrap_or(false) { tick_js() } }

/// Eigene Linien-Symbole; SF Symbols darf man im Web nicht verwenden.
#[component]
pub fn Symbol(name: &'static str) -> impl IntoView {
    let d = match name {
        "lernen" => "M12 6.5C10 5 7 4.5 4 5v13c3-.5 6 0 8 1.5 2-1.5 5-2 8-1.5V5c-3-.5-6 0-8 1.5zM12 6.5v13",
        "karten" => "M7.5 4.5h9M5.5 8h13M5.5 11.5h13A1.5 1.5 0 0 1 20 13v5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18v-5a1.5 1.5 0 0 1 1.5-1.5z",
        "chat" => "M12 4.5c-4.7 0-8.5 3-8.5 6.8 0 2.2 1.3 4.1 3.2 5.3L6 20l4-2c.7.1 1.3.2 2 .2 4.7 0 8.5-3 8.5-6.9S16.7 4.5 12 4.5z",
        "fortschritt" => "M5 19v-6M12 19V5M19 19v-9",
        "profil" => "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20c.8-3.6 3.8-5.5 7.5-5.5s6.7 1.9 7.5 5.5",
        "zurueck" => "M15 5l-7 7 7 7",
        "vor" => "M9 5l7 7-7 7",
        "hoch" => "M5 15l7-7 7 7",
        "runter" => "M5 9l7 7 7-7",
        "zeichen" => "M7 4h10v16l-5-4-5 4z",
        "ton" => "M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11",
        "stopp" => "M7 7h10v10H7z",
        "zu" => "M6 6l12 12M18 6L6 18",
        "plus" => "M12 5v14M5 12h14",
        "auge" => "M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
        "auge-zu" => "M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM4.5 4l15 16",
        "info" => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5.5M12 7.6v.1",
        "mehr" => "M5.5 12h.01M12 12h.01M18.5 12h.01",
        "nadel" => "M9 4h6M10 4v6l-3 4h10l-3-4V4M12 14v6",
        "stift" => "M5 19l1-4L16.5 4.5l3 3L9 18zM14.5 6.5l3 3",
        "tonne" => "M5 7h14M9.5 7V4.5h5V7M7 7l.8 12.5h8.4L17 7M10.5 10.5v5.5M13.5 10.5v5.5",
        "glocke" => "M5.5 17h13L17 14.5V11a5 5 0 0 0-10 0v3.5zM10.3 19.5a1.8 1.8 0 0 0 3.4 0M12 6V4.5",
        "minus" => "M5 12h14",
        "idee" => "M9.5 18h5M10.3 21h3.4M8.8 15.2A6.3 6.3 0 1 1 15.2 15.2c-.6.5-.9 1-.9 1.6V18H9.7v-1.2c0-.6-.3-1.1-.9-1.6z",
        "blitz" => "M13.2 3L5.5 13.4h5.6L10.4 21l8-10.8h-5.8z",
        "ziel" => "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 16.3a4.3 4.3 0 1 0 0-8.6 4.3 4.3 0 0 0 0 8.6zM12 12h.01",
        "haken" => "M5 12.5l4.5 4.5L19 7.5",
        "schloss" => "M7 10.5V8a5 5 0 0 1 10 0v2.5M6 10.5h12v9H6zM12 14v2.5",
        "uhr" => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3.5 2",
        "kalender" => "M5 6h14v13.5H5zM5 10h14M8.5 3.5V7M15.5 3.5V7",
        "pokal" => "M8 4h8v6a4 4 0 0 1-8 0zM8 5.5H4.5c0 3.2 1.2 5 3.7 5.2M16 5.5h3.5c0 3.2-1.2 5-3.7 5.2M12 14v3.5M8.5 20h7M10 17.5h4v2.5h-4z",
        "stapel" => "M8.5 7.5l9-2.4 2.8 10.4-9 2.4zM8 9.2L4 10.6l3.4 9.9 6-2",
        "quiz" => "M5 4h14v16H5zM9.8 9.3a2.3 2.3 0 1 1 3.4 2c-.8.5-1.2.9-1.2 1.8M12 16.2v.1",
        "aufgaben" => "M6 4h9l3 3v5M6 4v16h5M9 9h5M9 12.5h3M13.5 19.5l.7-2.8 5-5 2 2-5 5z",
        "kreislauf" => "M19 12a7 7 0 0 1-12.4 4.4M5 12a7 7 0 0 1 12.4-4.4M17.8 4v4h-4M6.2 20v-4h4",
        "pruefen" => "M4 17a8 8 0 1 1 16 0M12 17l4-5.5M7.5 13.5l-.1-.1M12 10.6v-.1M4 17h1.5M18.5 17H20",
        // Fächer
        "blatt" => "M6 18C4.5 10 9 5 19.5 4.5 20 15 14.5 19.5 8 18M5 20.5C7.5 15.5 10.5 12.5 14.5 10",
        "kolben" => "M9.5 4h5M10.5 4v6L5.5 18.5a1.2 1.2 0 0 0 1 1.5h11a1.2 1.2 0 0 0 1-1.5L13.5 10V4M8 15h8",
        "atom" => "M12 12h.01M12 7c5 0 9 2.2 9 5s-4 5-9 5-9-2.2-9-5 4-5 9-5zM7.7 9.5c2.5-4.3 6.4-6.7 8.8-5.3s2.3 6-.2 10.3-6.4 6.7-8.8 5.3-2.3-6 .2-10.3zM16.3 9.5c-2.5-4.3-6.4-6.7-8.8-5.3s-2.3 6 .2 10.3 6.4 6.7 8.8 5.3 2.3-6-.2-10.3z",
        "zahnrad" => "M10.3 5.2L10.7 2.5L13.3 2.5L13.7 5.2L15.6 6.0L17.8 4.3L19.7 6.2L18.0 8.4L18.8 10.3L21.5 10.7L21.5 13.3L18.8 13.7L18.0 15.6L19.7 17.8L17.8 19.7L15.6 18.0L13.7 18.8L13.3 21.5L10.7 21.5L10.3 18.8L8.4 18.0L6.2 19.7L4.3 17.8L6.0 15.6L5.2 13.7L2.5 13.3L2.5 10.7L5.2 10.3L6.0 8.4L4.3 6.2L6.2 4.3L8.4 6.0zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
        "klammern" => "M8.5 7L3.5 12l5 5M15.5 7l5 5-5 5M13.5 5l-3 14",
        "globus" => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c3 2.5 4 5.5 4 9s-1 6.5-4 9c-3-2.5-4-5.5-4-9s1-6.5 4-9z",
        "saeulen" => "M4 9l8-5 8 5zM6 9v8M10 9v8M14 9v8M18 9v8M4 20h16M5 17h14",
        "leute" => "M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3.5 19c.4-3.3 2.6-5 5.5-5s5.1 1.7 5.5 5M16 11a2.5 2.5 0 1 0 0-5M17 14c2 .4 3.3 2 3.5 5",
        "kurve" => "M4 4v16h16M7.5 15.5l4-4.5 3 2.5L19.5 8M16 8h3.5v3.5",
        "sonne" => "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6L7 7M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4",
        "waage" => "M12 4v16M8 20h8M5 7h14M5 7l-2.5 6a2.7 2.7 0 0 0 5 0zM19 7l-2.5 6a2.7 2.7 0 0 0 5 0z",
        "note" => "M9 17.5V6l10-2v11.5M9 17.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 15.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
        "palette" => "M12 3.5a8.5 8.5 0 1 0 0 17c1.5 0 2-1 1.7-2.2-.4-1.5.3-2.6 1.9-2.6h2c1.8 0 2.9-1.2 2.9-3.2 0-5-3.8-9-8.5-9zM8 10h.01M12 7.5h.01M16 10h.01M7.5 14h.01",
        "ball" => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 8l3.8 2.8-1.5 4.4H9.7l-1.5-4.4zM12 8V3.2M15.8 10.8l4.6-1.5M14.3 15.2l2.8 3.9M9.7 15.2l-2.8 3.9M8.2 10.8L3.6 9.3",
        "sprechen" => "M4 5h11v8.5H9.5L6 16.5v-3H4zM18 9h2v8.5h-2v2.5l-3-2.5h-4",
        "rechnen" => "M6 3.5h12v17H6zM9 7h6M9 11h.01M12 11h.01M15 11h.01M9 14h.01M12 14h.01M15 14h.01M9 17h3M15 17h.01",
        "suche" => "M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5L20 20",
        _ => "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM9 15a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
    };
    view! { <svg class="symbol" viewBox="0 0 24 24" aria-hidden="true"><path d=d/></svg> }
}

// ── Aussehen ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct Stil {
    /// 0 automatisch, 1 hell, 2 dunkel
    modus: RwSignal<usize>,
    /// 0 klar, 1 normal, 2 getönt
    glas: RwSignal<usize>,
    /// Größe des Lesetexts, 1 = normal
    lese: RwSignal<f64>,
    gross: RwSignal<bool>,
    /// Tippen spüren
    haptik: RwSignal<bool>,
    pub blatt: RwSignal<bool>,
}

const KLEINSTE: f64 = 0.8;
const GROESSTE: f64 = 2.0;

impl Stil {
    /// Liest die Einstellungen dieses Geräts und hält die Seite danach auf dem Stand.
    pub fn neu() -> Self {
        let zahl = |n: &str, sonst: f64| gemerkt(n).and_then(|w| w.parse().ok()).unwrap_or(sonst);
        let s = Self {
            modus: RwSignal::new((zahl("modus", 0.0) as usize).min(2)), glas: RwSignal::new((zahl("glas", 1.0) as usize).min(2)),
            lese: RwSignal::new(zahl("lese", 1.0).clamp(KLEINSTE, GROESSTE)), gross: RwSignal::new(zahl("gross", 0.0) > 0.0), haptik: RwSignal::new(zahl("haptik", 1.0) > 0.0), blatt: RwSignal::new(false),
        };
        Effect::new(move |_| {
            let (modus, glas, lese, gross, haptik) = (s.modus.get(), s.glas.get(), s.lese.get(), s.gross.get(), s.haptik.get());
            for (n, w) in [("modus", modus.to_string()), ("glas", glas.to_string()), ("lese", lese.to_string()), ("gross", u8::from(gross).to_string()), ("haptik", u8::from(haptik).to_string())] { merke(n, &w); }
            let Some(h) = document().document_element().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
            for (n, w) in [("data-modus", ["auto", "hell", "dunkel"][modus]), ("data-glas", ["klar", "normal", "getoent"][glas]), ("data-gross", if gross { "ja" } else { "nein" }), ("data-haptik", if haptik { "ja" } else { "nein" })] { let _ = h.set_attribute(n, w); }
            let _ = h.style().set_property("--lese", &lese.to_string());
            for (wahl, farbe) in [("light", ["#f2f2f7", "#f2f2f7", "#000000"]), ("dark", ["#000000", "#f2f2f7", "#000000"])] {
                if let Ok(Some(m)) = document().query_selector(&format!("meta[name=theme-color][media*={wahl}]")) { let _ = m.set_attribute("content", farbe[modus]); }
            }
        });
        s
    }
    fn groesser(self, um: f64) { self.lese.update(|l| *l = ((*l + um) * 100.0).round().clamp(KLEINSTE * 100.0, GROESSTE * 100.0) / 100.0); }
}

/// A−, Schieber und A+ für den Lesetext.
#[component]
pub fn SchriftRegler() -> impl IntoView {
    let s = expect_context::<Stil>();
    view! { <div class="schrift">
        <button type="button" class="rund" aria-label="Lesetext kleiner" disabled={move || s.lese.get() <= KLEINSTE} on:click=move |_| s.groesser(-0.1)><span class="a-klein">"A−"</span></button>
        <span class="schieber" style=("--w", move || ((s.lese.get() - KLEINSTE) / (GROESSTE - KLEINSTE)).to_string())><input type="range" aria-label="Größe des Lesetexts" min=KLEINSTE max=GROESSTE step="0.05" prop:value=move || s.lese.get().to_string()
            aria-valuetext=move || format!("{:.0} Prozent", s.lese.get() * 100.0)
            on:input=move |ev| if let Ok(w) = event_target_value(&ev).parse() { s.lese.set(w) }/><i class="tropfen" aria-hidden="true"></i></span>
        <button type="button" class="rund" aria-label="Lesetext größer" disabled={move || s.lese.get() >= GROESSTE} on:click=move |_| s.groesser(0.1)><span class="a-gross">"A+"</span></button>
    </div> }
}

/// Einstellungen als Blatt von unten: hochziehen für ganz, herunterziehen zum Schließen.
#[component]
pub fn Einstellungen() -> impl IntoView {
    use crate::erstellen::Regler;
    let s = expect_context::<Stil>();
    let blatt = NodeRef::<leptos::html::Dialog>::new();
    let (voll, zug, start) = (RwSignal::new(false), RwSignal::new(None::<f64>), StoredValue::new(None::<i32>));
    Effect::new(move |_| {
        let (Some(b), auf) = (blatt.get(), s.blatt.get()) else { return };
        if auf && !b.open() { voll.set(false); let _ = b.show_modal(); } else if !auf && b.open() { b.close(); }
    });
    let ende = move |y: i32| {
        let Some(von) = start.get_value() else { return };
        start.set_value(None);
        zug.set(None);
        match (y - von, voll.get_untracked()) { (d, false) if d < -50 => voll.set(true), (d, true) if d > 60 => voll.set(false), (d, false) if d > 80 => s.blatt.set(false), _ => {} }
    };
    view! { <dialog class="blatt glas" class:voll=voll class:zieht=move || zug.get().is_some() node_ref=blatt aria-labelledby="einst" style=move || zug.get().map(|z| format!("translate:0 {z}px"))
        on:close=move |_| s.blatt.set(false)
        on:click=move |ev| if ev.target() == blatt.get_untracked().map(|b| b.unchecked_into()) { s.blatt.set(false) }>
        <div class="blatt-innen">
            <div class="griff" on:pointerdown=move |ev| { start.set_value(Some(ev.client_y())); if let Some(e) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) { let _ = e.set_pointer_capture(ev.pointer_id()); } }
                on:pointermove=move |ev| if let Some(v) = start.get_value() { let d = f64::from(ev.client_y() - v); zug.set(Some(if d < 0.0 { d / 4.0 } else { d })) }
                on:pointerup=move |ev| ende(ev.client_y()) on:pointercancel=move |_| { start.set_value(None); zug.set(None) }><i></i></div>
            <div class="blatt-kopf"><h2 id="einst">"Einstellungen"</h2><button type="button" class="rund" aria-label="Schließen" on:click=move |_| s.blatt.set(false)><Symbol name="zu"/></button></div>
            <p><strong>"Aussehen"</strong></p>
            <Regler stellung=s.modus stufen=&["Auto", "Hell", "Dunkel"] name="Aussehen"/>
            <p><strong>"Glas"</strong></p>
            <Regler stellung=s.glas stufen=&["Klar", "Normal", "Getönt"] name="Durchsichtigkeit der Bedienelemente"/>
            <p><strong>"Größe des Lesetexts"</strong></p>
            <SchriftRegler/>
            <p class="probe-text lesetext">"So groß ist dein Lerntext."</p>
            <label class="wahl"><input type="checkbox" class="schalter" role="switch" bind:checked=s.gross/><span>"Extra große Knöpfe"</span></label>
            <label class="wahl nur-fuehlbar"><input type="checkbox" class="schalter" role="switch" bind:checked=s.haptik/><span>"Tippen spüren"</span></label>
            <p class="leise">"Gilt nur auf diesem Gerät. Weniger Bewegung, weniger Durchsichtigkeit und mehr Kontrast übernimmt die App aus den Einstellungen deines Geräts."</p>
        </div>
    </dialog> }
}

// ── Leisten ───────────────────────────────────────────────────────────────

/// Symbol eines Tabs und die Seiten, die dazugehören.
fn tab_info(t: Tab) -> (&'static str, &'static [&'static str]) {
    match t {
        Tab::Zettel => ("lernen", &["zettel", "lesen", "abend", "neu", "vorhaben", "aufschriebe", "bearbeiten", "probe-bearbeiten"]),
        Tab::Lernen => ("karten", &["lernen", "karten", "pfad", "neuer-pfad", "quiz", "quizrunde", "arbeiten", "neue-arbeit", "heute", "fehler", "vokabeln", "rechnen", "schreiben", "diagramme"]),
        Tab::Chat => ("chat", &["chat"]),
        Tab::Fortschritt => ("fortschritt", &["fortschritt", "probe"]),
        Tab::Profil => ("profil", &["profil", "konto", "admin", "anfragen", "anfrage", "neues"]),
    }
}

/// Das Menü in der Ansicht nach Fächern: Ziel, Symbol, Name und die Seiten, die dazu gehören. Profil und Verwaltung stehen oben rechts.
const FAECHER_TABS: [(&str, &str, &str, &[&str]); 3] = [
    ("#/", "stapel", "Fächer", &["faecher", "fach", "zettel", "abend", "lernen", "karten", "pfad", "neuer-pfad", "heute", "fehler", "vokabeln", "rechnen", "schreiben", "diagramme", "quiz"]),
    ("#/termine", "kalender", "Arbeiten", &["termine", "arbeiten", "neue-arbeit"]),
    ("#/chat", "chat", "Chat", &["chat"]),
];

/// Der erste Tab ist die Startseite. In der früheren Ansicht kommen Reihenfolge und Namen aus der Gestaltung.
#[component]
pub fn TabLeiste(pfad: RwSignal<Vec<String>>) -> impl IntoView {
    let tabs = Memo::new(move |_| gestalt().with(Gestaltung::sichtbare_tabs));
    let hier = Memo::new(move |_| pfad.with(|p| tabs.with(|l| {
        let Some(t) = p.first() else { return Some(0) };
        if nach_faechern() { return FAECHER_TABS.iter().position(|x| x.3.contains(&t.as_str())); }
        // Gehört die Seite zu einem ausgeblendeten Tab, gilt der Zettel.
        l.iter().position(|x| tab_info(x.tab).1.contains(&t.as_str())).or_else(|| l.iter().position(|x| x.tab == Tab::Zettel)).or(Some(0))
    })));
    view! { <nav class="tabs glas" aria-label="Hauptmenü" class:ohne-wahl=move || hier.get().is_none() style=("--n", move || if nach_faechern() { FAECHER_TABS.len() } else { tabs.with(Vec::len) }.to_string()) style=("--i", move || hier.get().unwrap_or(0).to_string())>
        <i class="tropfen" aria-hidden="true"></i>
        {move || nach_faechern().then(|| FAECHER_TABS.iter().enumerate().map(|(i, (ziel, bild, name, _))| view! { <a href=*ziel draggable="false" aria-current=move || (hier.get() == Some(i)).then_some("page")><Symbol name=bild/><span>{*name}</span></a> }).collect_view())}
        {move || (!nach_faechern()).then(|| tabs.get().into_iter().enumerate().map(|(i, t)| view! { <a href=if i == 0 { "#/".to_string() } else { format!("#/{}", t.tab.weg()) } draggable="false" aria-current=move || (hier.get() == Some(i)).then_some("page")><Symbol name=tab_info(t.tab).0/><span>{t.name}</span></a> }).collect_view())}
    </nav> }
}

/// Schwebendes Werkzeug beim Lesen. Der Schriftregler wächst aus derselben Glasfläche heraus.
/// `blaettern`: (zurück, vor); `zeichen`: Lesezeichen der gezeigten Seite.
#[component]
pub fn Lesewerkzeug(
    #[prop(optional)] blaettern: Option<Callback<bool>>,
    #[prop(optional, into)] erste: Signal<bool>,
    #[prop(optional)] zeichen: Option<(Signal<bool>, Callback<()>)>,
) -> impl IntoView {
    let (auf, laut, info) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(""));
    on_cleanup(still);
    let vorlesen = move |_| {
        if laut.get_untracked() { still(); laut.set(false); return; }
        if !lies_vor() { info.set("Auf diesem Gerät fehlt eine deutsche Stimme, die ohne Internet vorliest."); return; }
        info.set("");
        laut.set(true);
        leptos::task::spawn_local(async move { loop {
            gloo_timers::future::TimeoutFuture::new(400).await;
            if !spricht() { let _ = laut.try_set(false); return; }
        } });
    };
    view! { <div class="werkzeug glas" class:auf=auf role="toolbar" aria-label="Lesen">
        <div class="ausklapp" inert=move || !auf.get()><div><SchriftRegler/></div></div>
        {move || (!info.get().is_empty()).then(|| view! { <p class="leise" role="status">{info}</p> })}
        <div class="reihe">
            {blaettern.map(|b| view! { <button type="button" class="rund" aria-label="Zurück" disabled=erste on:click=move |_| b.run(false)><Symbol name="zurueck"/></button> })}
            {zeichen.map(|(an, tu)| view! { <button type="button" class="rund" class:an=an aria-label="Lesezeichen" aria-pressed=move || an.get().to_string() on:click=move |_| tu.run(())><Symbol name="zeichen"/></button> })}
            <button type="button" class="rund" class:an=laut aria-label=move || if laut.get() { "Vorlesen beenden" } else { "Vorlesen" } on:click=vorlesen>{move || if laut.get() { view! { <Symbol name="stopp"/> } } else { view! { <Symbol name="ton"/> } }}</button>
            <button type="button" class="rund" class:an=auf aria-label="Schriftgröße" aria-expanded=move || auf.get().to_string() on:click=move |_| auf.update(|a| *a = !*a)><span class="a-gross">"Aa"</span></button>
            {blaettern.map(|b| view! { <button type="button" class="rund haupt" aria-label="Weiter" on:click=move |_| b.run(true)><Symbol name="vor"/></button> })}
        </div>
    </div> }
}
