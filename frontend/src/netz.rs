//! Anfragen an den Server, Laden und Anzeigen.
use gloo_net::http::{Method, RequestBuilder};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Serialize, de::DeserializeOwned};

pub type E<T> = Result<T, String>;

pub const KEIN_NETZ: &str = "Keine Verbindung. Prüfe dein Internet und versuche es noch einmal.";

/// Nummer der Vorschau, wenn die App im Rahmen des Admins läuft (`/?vorschau=…`).
pub fn vorschau() -> Option<String> {
    let s = window().location().search().ok()?;
    s.trim_start_matches('?').split('&').find_map(|t| t.strip_prefix("vorschau=")).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric())).map(String::from)
}

/// Adresse auf dem Server. In der Vorschau führt sie immer zur getrennten Kopie, nie zu echten Konten.
pub fn adresse(pfad: &str) -> String { vorschau().map_or_else(|| pfad.into(), |n| format!("/vorschau/{n}{pfad}")) }

async fn lies<T: DeserializeOwned>(r: Result<gloo_net::http::Response, gloo_net::Error>) -> E<T> {
    let r = r.map_err(|_| KEIN_NETZ.to_string())?;
    if !r.ok() {
        let f = r.json::<serde_json::Value>().await.ok().and_then(|v| v["fehler"].as_str().map(String::from));
        return Err(f.unwrap_or_else(|| "Das hat nicht geklappt. Versuche es noch einmal.".into()));
    }
    let text = r.text().await.map_err(|_| "Die Verbindung wurde unterbrochen.".to_string())?;
    serde_json::from_str(if text.is_empty() { "null" } else { &text }).map_err(|_| "Unerwartete Antwort. Lade die Seite neu.".into())
}

pub async fn hole<T: DeserializeOwned>(pfad: &str) -> E<T> {
    lies(gloo_net::http::Request::get(&adresse(pfad)).send().await).await
}

pub async fn sende<T: DeserializeOwned>(art: &str, pfad: &str, daten: &impl Serialize) -> E<T> {
    let m = match art { "PUT" => Method::PUT, "DELETE" => Method::DELETE, _ => Method::POST };
    let r = RequestBuilder::new(&adresse(pfad)).method(m).json(daten).map_err(|_| "Eingabe ungültig.".to_string())?;
    lies(r.send().await).await
}

pub async fn sende_bild<T: DeserializeOwned>(pfad: &str, bild: &web_sys::Blob) -> E<T> {
    let r = RequestBuilder::new(&adresse(pfad)).method(Method::POST).header("Content-Type", "image/jpeg").body(bild.clone()).map_err(|_| "Foto ungültig.".to_string())?;
    lies(r.send().await).await
}

/// Geladener Wert; `neu` lädt noch einmal, ohne den alten vorher wegzunehmen.
pub struct Geladen<T: Send + Sync + 'static> {
    pub wert: RwSignal<Option<E<T>>>,
    pfad: StoredValue<String>,
}
impl<T: Send + Sync + 'static> Clone for Geladen<T> { fn clone(&self) -> Self { *self } }
impl<T: Send + Sync + 'static> Copy for Geladen<T> {}

impl<T: DeserializeOwned + Clone + Send + Sync + 'static> Geladen<T> {
    pub fn neu(self) {
        let Some(pfad) = self.pfad.try_get_value() else { return };
        spawn_local(async move {
            let r = hole::<T>(&pfad).await;
            // Kurze Funklöcher beim Nachladen sollen Gezeigtes nicht verdrängen.
            if r.is_err() && self.wert.try_with_untracked(|w| matches!(w, Some(Ok(_)))) == Some(true) { return; }
            let _ = self.wert.try_set(Some(r));
        });
    }
    pub fn zeige<V: IntoView + 'static>(self, f: impl Fn(T) -> V + Send + 'static) -> impl IntoView {
        move || match self.wert.get() {
            None => view! { <p class="leise" role="status">"Lädt …"</p> }.into_any(),
            Some(Err(e)) => view! { <div class="zettel"><p class="fehler">{e}</p><button class="alt" on:click=move |_| self.neu()>"Noch einmal versuchen"</button></div> }.into_any(),
            Some(Ok(t)) => f(t).into_any(),
        }
    }
}

/// Wie `lade`, holt aber erst etwas, wenn jemand `neu` aufruft.
pub fn spaeter<T: Send + Sync + 'static>(pfad: impl Into<String>) -> Geladen<T> { Geladen { wert: RwSignal::new(None), pfad: StoredValue::new(pfad.into()) } }

pub fn lade<T: DeserializeOwned + Clone + Send + Sync + 'static>(pfad: impl Into<String>) -> Geladen<T> {
    let g = spaeter(pfad);
    g.neu();
    g
}

/// Ein Schritt innerhalb einer Seite bekommt einen Platz im Verlauf. So führt „Zurück“, auch die Geste am Handy, einen Schritt zurück statt aus der Seite.
pub fn merke_schritt(n: usize) { if let Ok(h) = window().history() { let _ = h.push_state(&wasm_bindgen::JsValue::from_f64(n as f64), ""); } }
/// Meldet, zu welchem gemerkten Schritt der Verlauf gegangen ist; 0 ist der Anfang der Seite.
pub fn bei_zurueck(tu: impl Fn(usize) + 'static) {
    let h = window_event_listener_untyped("popstate", move |ev| {
        let n = js_sys::Reflect::get(&ev, &"state".into()).ok().and_then(|s| s.as_f64()).unwrap_or(0.0);
        tu(n as usize);
    });
    on_cleanup(move || h.remove());
}
pub fn zurueck_um(n: i32) { if let Ok(h) = window().history() { let _ = h.go_with_delta(n); } }

/// Wie `gehe`, aber „Zurück“ führt nicht mehr zur jetzigen Seite.
pub fn ersetze(ziel: &str) { let _ = window().location().replace(&format!("{}#{ziel}", window().location().search().unwrap_or_default())); }
pub fn gehe(ziel: &str) { let _ = window().location().set_hash(ziel); }

pub fn datum(sekunden: i64) -> String {
    let d = js_sys::Date::new(&((sekunden as f64) * 1000.0).into());
    format!("{}.{}.{}", d.get_date(), d.get_month() + 1, d.get_full_year())
}

/// „30.12.2026, 14:05“
pub fn zeitpunkt(sekunden: i64) -> String {
    let d = js_sys::Date::new(&((sekunden as f64) * 1000.0).into());
    format!("{}, {}:{:02}", datum(sekunden), d.get_hours(), d.get_minutes())
}

pub fn heute() -> chrono::NaiveDate {
    let d = js_sys::Date::new_0();
    chrono::NaiveDate::from_ymd_opt(d.get_full_year() as i32, d.get_month() + 1, d.get_date()).unwrap_or_default()
}

const WOCHENTAGE: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
/// „Mi 30.12.“
pub fn tag_text(d: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    format!("{} {}.{}.", WOCHENTAGE[d.weekday().num_days_from_monday() as usize], d.day(), d.month())
}
/// „Heute“, „Morgen“, „Übermorgen“ oder das Datum.
pub fn tag_name(d: chrono::NaiveDate) -> String {
    match (d - heute()).num_days() { 0 => "Heute".into(), 1 => "Morgen".into(), 2 => "Übermorgen".into(), _ => tag_text(d) }
}

/// Die Vorschau merkt sich ihre Einstellungen getrennt von denen des Admins.
fn schluessel(name: &str) -> String { if vorschau().is_some() { format!("vorschau-{name}") } else { name.into() } }
pub fn merke(name: &str, wert: &str) { if let Ok(Some(s)) = window().local_storage() { let _ = s.set_item(&schluessel(name), wert); } }
pub fn vergiss(name: &str) { if let Ok(Some(s)) = window().local_storage() { let _ = s.remove_item(&schluessel(name)); } }
pub fn gemerkt(name: &str) -> Option<String> { window().local_storage().ok()??.get_item(&schluessel(name)).ok()? }
