//! Wie die App für Mitschüler aussieht: laden, anwenden und Beschriftungen nachschlagen. Für den Admin bleibt alles beim Üblichen.
use crate::netz::*;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::cell::Cell;
use wasm_bindgen::JsCast;

thread_local! { static GESTALT: Cell<Option<RwSignal<Gestaltung>>> = const { Cell::new(None) }; }

/// Die geltende Gestaltung, überall lesbar.
pub fn gestalt() -> RwSignal<Gestaltung> { GESTALT.get().expect("beginne() läuft zuerst") }
/// Beschriftung nach ihrem Kürzel aus `TEXTE`.
pub fn wort(kuerzel: &'static str) -> String { gestalt().with(|g| g.wort(kuerzel)) }

/// Ob die Ansicht nach Fächern gilt oder die frühere. Beobachtbar.
pub fn nach_faechern() -> bool { gestalt().with(Gestaltung::nach_faechern) }

/// Einmal beim Start. Hält danach Farben, Abstände und Größen der Seite auf dem Stand.
pub fn beginne() {
    let g = RwSignal::new(Gestaltung::default());
    GESTALT.set(Some(g));
    Effect::new(move |_| {
        let g = g.get();
        let Some(h) = document().document_element().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
        let stil = h.style();
        let (_, hell, dunkel) = FARBEN[g.farbe.min(FARBEN.len() - 1)];
        // Bei der üblichen Farbe gelten die Werte aus stil.css.
        for (n, w) in [("--akzent", hell), ("--akzent-d", dunkel), ("--akzent-bg", "color-mix(in srgb,var(--blue) 17%,transparent)")] {
            let _ = if g.farbe == 0 { stil.remove_property(n).map(|_| ()) } else { stil.set_property(n, w) };
        }
        for (n, w) in [("data-hinter", ["bunt", "zart", "ruhig"][g.hintergrund.min(2)]), ("data-abstand", ["eng", "normal", "weit"][g.abstand.min(2)]), ("data-ecken", ["wenig", "mittel", "rund"][g.ecken.min(2)]), ("data-groesse", ["klein", "normal", "gross"][g.groesse.min(2)])] { let _ = h.set_attribute(n, w); }
        let _ = h.set_attribute("data-ansicht", if g.nach_faechern() { "faecher" } else { "frueher" });
        // Vom Gerät ausgehend, damit die Textgröße aus den Einstellungen des iPhones weiter gilt.
        let _ = stil.remove_property("font-size");
        if g.groesse != 1 && let Some(px) = window().get_computed_style(&h).ok().flatten().and_then(|c| c.get_property_value("font-size").ok()).and_then(|p| p.trim_end_matches("px").parse::<f64>().ok()) {
            let _ = stil.set_property("font-size", &format!("{}px", px * [0.92, 1.0, 1.12][g.groesse.min(2)]));
        }
    });
}

/// Lädt die Gestaltung für diese Person. Klappt es nicht, sieht sie die übliche. Beim Admin gilt davon nur die Ansicht.
pub async fn lade_fuer(admin: bool) {
    let g = match hole::<Gestaltung>("/api/gestaltung").await {
        Ok(g) => { let g = g.geprueft(); merke("ansicht", &g.ansicht.to_string()); g }
        // Ohne Antwort soll wenigstens nicht der ganze Aufbau wechseln.
        Err(_) => Gestaltung { ansicht: gemerkt("ansicht").and_then(|a| a.parse().ok()).unwrap_or(0), ..Default::default() }.geprueft(),
    };
    let _ = gestalt().try_set(if admin { Gestaltung { ansicht: g.ansicht, ..Default::default() } } else { g });
}

/// Für den Admin: zwischen den Fächern und der früheren Ansicht wechseln. Gilt sofort und für alle.
#[component]
pub fn AnsichtWahl() -> impl IntoView {
    let (wahl, meldung) = (RwSignal::new(gestalt().with_untracked(|g| g.ansicht)), RwSignal::new(String::new()));
    let gilt = Memo::new(move |_| gestalt().with(|g| g.ansicht));
    Effect::new(move |_| {
        let neu = wahl.get();
        if neu == gilt.get_untracked() { return; }
        spawn_local(async move {
            // Alles andere an der Gestaltung bleibt, wie es für die Mitschüler eingestellt ist.
            let r = async { let g = hole::<Gestaltung>("/api/gestaltung").await?; sende::<Gestaltung>("PUT", "/api/gestaltung", &Gestaltung { ansicht: neu, ..g }).await }.await;
            match r {
                Ok(g) => { merke("ansicht", &g.ansicht.to_string()); let _ = gestalt().try_update(|x| x.ansicht = g.ansicht); let _ = meldung.try_set("Gespeichert ✓".into()); crate::faecher::auffrischen(); }
                Err(e) => { let _ = meldung.try_set(e); let _ = wahl.try_set(gilt.get_untracked()); }
            }
        });
    });
    view! { <div class="zettel"><h2>"Aufbau der App"</h2>
        <p>"„Fächer“ ist die neue Ansicht. Mit „Früher“ sieht alles wieder aus wie vorher: mit den Tabs Zettel, Lernen, Chat, Fortschritt und Profil."</p>
        <crate::erstellen::Regler stellung=wahl stufen=ANSICHT name="Aufbau der App"/>
        <p class="leise">"Gilt sofort für dich und beim nächsten Öffnen für alle. Lernpfade, Noten und Fortschritt bleiben gleich, egal wie oft du wechselst."</p>
        <p class="leise" role="status">{meldung}</p>
    </div> }
}

/// Begrüßung auf der Startseite, wenn der Admin eine geschrieben hat.
#[component]
pub fn Willkommen() -> impl IntoView {
    let wer = expect_context::<crate::Wer>().0;
    move || {
        let t = gestalt().with(|g| g.willkommen.clone());
        (!t.is_empty()).then(|| view! { <p class="zettel willkommen">{t.replace("{Name}", &wer.with(|w| w.as_ref().map(|i| i.name.clone()).unwrap_or_default()))}</p> })
    }
}
