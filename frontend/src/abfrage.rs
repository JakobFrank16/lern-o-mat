//! Tipps und Erklärungen zu Fragen, dazu das Konfetti.
use crate::netz::*;
use gemeinsam::lernpfad::FrageRef;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Buntes Konfetti, das einmal herunterfällt.
#[component]
pub fn Konfetti() -> impl IntoView {
    let farben = ["#1f7ae8", "#ffcc00", "#34c759", "#ff5e57", "#bf5af2"];
    view! { <div class="konfetti" aria-hidden="true">{(0..36).map(|i| view! {
        <i style=format!("left:{}%;background:{};animation-delay:{}ms;--dreh:{}deg", i * 37 % 100, farben[i % farben.len()], i * 53 % 500, 360 + i * 97 % 500)></i>
    }).collect_view()}</div> }
}

/// Tipps vor der Antwort, einer nach dem anderen; danach die Erklärung. Geladen wird erst, wenn jemand sie braucht.
#[component]
pub fn FrageHilfe(frage: FrageRef, gewaehlt: Signal<Option<bool>>) -> impl IntoView {
    let hilfe = RwSignal::new(None::<Hilfe>);
    let (tipps, laedt) = (RwSignal::new(0usize), StoredValue::new(false));
    let hole_sie = move || {
        if laedt.get_value() { return; }
        laedt.set_value(true);
        spawn_local(async move { let h = hole::<Hilfe>(&format!("/api/hilfe/{}/{}", frage.zettel, frage.frage)).await.unwrap_or_default(); let _ = hilfe.try_set(Some(h)); });
    };
    Effect::new(move |_| if gewaehlt.get().is_some() { hole_sie() });
    move || match (gewaehlt.get(), hilfe.get()) {
        (Some(ok), Some(h)) if !h.erklaerung.is_empty() => if ok { view! { <details><summary>"Warum ist das richtig?"</summary><p>{h.erklaerung}</p></details> }.into_any() } else { view! { <p class="box">{h.erklaerung}</p> }.into_any() },
        (Some(_), _) => ().into_any(),
        (None, h) => {
            let (n, h) = (tipps.get(), h.map(|h| h.tipps));
            let mehr = h.as_ref().is_none_or(|t| n < t.len());
            view! {
                {h.as_ref().map(|t| t.iter().take(n).enumerate().map(|(i, t)| view! { <p class="box">{format!("Tipp {}: {t}", i + 1)}</p> }).collect_view())}
                {(n > 0 && h.as_ref().is_some_and(Vec::is_empty)).then(|| view! { <p class="leise" role="status">"Zu dieser Frage gibt es noch keinen Tipp."</p> })}
                {mehr.then(|| view! { <button type="button" class="alt klein" on:click=move |_| { hole_sie(); tipps.update(|t| *t += 1) }>{if n == 0 { "Tipp zeigen" } else { "Noch ein Tipp" }}</button> })}
            }.into_any()
        }
    }
}
