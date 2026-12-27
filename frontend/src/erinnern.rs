//! Erinnerung ans Lernen, je Gerät und Person. Das Einschalten macht der Browser (oeffentlich/klopfen.js).
use crate::netz::*;
use gemeinsam::{ErinnerungNeu, ErinnerungStand};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

const VORSCHLAG: u32 = 17 * 60;

fn rufe(name: &str, wert: &JsValue) -> Option<JsValue> {
    js_sys::Reflect::get(&window(), &name.into()).ok()?.dyn_into::<js_sys::Function>().ok()?.call1(&JsValue::NULL, wert).ok()
}
async fn warte(name: &str, wert: &JsValue) -> Result<String, String> {
    let p: js_sys::Promise = rufe(name, wert).and_then(|p| p.dyn_into().ok()).ok_or("Lade die Seite neu und versuche es noch einmal.")?;
    match JsFuture::from(p).await { Ok(t) => Ok(t.as_string().unwrap_or_default()), Err(e) => Err(e.as_string().unwrap_or_else(|| "Das hat nicht geklappt.".into())) }
}

fn uhrzeit(m: u32) -> String { format!("{:02}:{:02}", m / 60, m % 60) }
fn minute(t: &str) -> Option<u32> { let (h, m) = t.split_once(':')?; Some(h.parse::<u32>().ok()? * 60 + m.get(..2)?.parse::<u32>().ok()?) }

#[component]
pub fn Erinnerung() -> impl IntoView {
    let kann = rufe("lomKlopfenStand", &JsValue::NULL).and_then(|t| t.as_string()).unwrap_or_else(|| "fehlt".into());
    let innen = match kann.as_str() {
        _ if vorschau().is_some() => view! { <p class="leise">"In der Vorschau ausgeschaltet."</p> }.into_any(),
        "startbildschirm" => view! { <p>"Auf dem iPhone geht das nur, wenn die App auf dem Startbildschirm liegt:"</p>
            <ol><li>"Tippe in Safari auf „Teilen“."</li><li>"Wähle „Zum Home-Bildschirm“."</li><li>"Öffne den Lern-O-Mat von dort und komm hierher zurück."</li></ol> }.into_any(),
        "verboten" => view! { <p>"Dein Gerät hat Mitteilungen vom Lern-O-Mat gesperrt. Erlaube sie in den Einstellungen deines Geräts oder Browsers, dann kannst du sie hier einschalten."</p> }.into_any(),
        "geht" => view! { <Schalter/> }.into_any(),
        _ => view! { <p class="leise">"Dieser Browser kann keine Erinnerungen empfangen."</p> }.into_any(),
    };
    view! { <div class="zettel"><h2>"Erinnerung ans Lernen"</h2>{innen}</div> }
}

#[component]
fn Schalter() -> impl IntoView {
    let g = lade::<ErinnerungStand>("/api/erinnerungen");
    let (zeit, fehler, stand, laeuft) = (RwSignal::new(uhrzeit(VORSCHLAG)), RwSignal::new(String::new()), RwSignal::new(""), RwSignal::new(false));
    // Der Browser kann das Abo von selbst verlieren. Dann steht es hier wieder auf aus.
    let da = RwSignal::new(None::<bool>);
    spawn_local(async move { let a = warte("lomKlopfenDa", &JsValue::NULL).await.unwrap_or_default(); let _ = da.try_set(Some(!a.is_empty())); });
    Effect::new(move |_| if let Some(m) = g.wert.with(|w| w.as_ref().and_then(|w| w.as_ref().ok()).and_then(|s| s.minute)) { zeit.set(uhrzeit(m)) });
    let fertig = move |r: Result<(), String>, text: &'static str| { let _ = laeuft.try_set(false); match r { Ok(()) => { let _ = stand.try_set(text); g.neu() } Err(e) => { let _ = fehler.try_set(e); } } };
    let beginne = move || { laeuft.set(true); fehler.set(String::new()); stand.set(""); };
    let an = move |schluessel: String| {
        let Some(minute) = minute(&zeit.get_untracked()) else { fehler.set("Wähle eine Uhrzeit.".into()); return };
        beginne();
        spawn_local(async move {
            let r = async { let adresse = warte("lomKlopfenAn", &schluessel.into()).await?; sende::<()>("PUT", "/api/erinnerungen", &ErinnerungNeu { adresse, minute }).await }.await;
            if r.is_ok() { let _ = da.try_set(Some(true)); }
            fertig(r, "Gespeichert ✓");
        });
    };
    let aus = move |_| { beginne(); spawn_local(async move { let _ = warte("lomKlopfenAus", &JsValue::NULL).await; let r = sende::<()>("DELETE", "/api/erinnerungen", &()).await; let _ = da.try_set(Some(false)); fertig(r, "Ausgeschaltet"); }) };
    let probe = move |_| { beginne(); spawn_local(async move { fertig(sende::<()>("POST", "/api/erinnerungen", &()).await, "Geschickt. Sie kommt gleich an."); }) };
    view! {
        <p>"Einmal am Tag sagt dir dieses Gerät, was dran ist, zum Beispiel: „Heute etwa 10 Minuten Bio. Die Arbeit ist in 3 Tagen.“ Hast du nichts zu tun, bleibt es still."</p>
        {g.zeige(move |s| {
            let (laeuft_schon, schluessel) = (move || s.minute.is_some() && da.get() != Some(false), StoredValue::new(s.schluessel));
            view! {
                <label>"Uhrzeit"<input type="time" min="06:00" max="21:59" step="300" bind:value=zeit/></label>
                <button type="button" disabled=laeuft on:click=move |_| an(schluessel.get_value())>{move || if laeuft_schon() { "Uhrzeit speichern" } else { "Einschalten" }}</button>
                {move || laeuft_schon().then(|| view! { <div class="zwei-knoepfe"><button type="button" class="alt" disabled=laeuft on:click=probe>"Probe schicken"</button><button type="button" class="alt" disabled=laeuft on:click=aus>"Ausschalten"</button></div> })}
            }
        })}
        <p class="fehler" role="alert">{fehler}</p><p class="leise" role="status">{stand}</p>
        <p class="leise">"Gilt nur für dieses Gerät und bis du dich abmeldest. Apple, Google oder Mozilla leiten nur ein leeres Signal weiter, nicht was du lernst."</p>
    }
}
