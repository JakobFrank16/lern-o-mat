//! Bilder im Lernzettel verwalten: ein anderes suchen lassen, ein eigenes oder eine Zeichnung aus dem Heft ausschneiden, Stellen zum Beschriften antippen, gemalte ansehen. Nur für den Admin.
//! Ausgeschnitten wird auf dem Gerät. Was außerhalb des Ausschnitts liegt, verlässt es nicht, und keine KI bekommt es zu sehen.
use crate::{bild, glas::Symbol, netz::*, zettel::MusterBild};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::time::Duration;
use wasm_bindgen::JsCast;
use web_sys::{Blob, PointerEvent};

/// Längste Seite im Lernzettel.
const KANTE: f64 = 1400.0;

/// Was die Bilder eines Lernzettels zum Ändern brauchen.
#[derive(Clone, Copy)]
pub struct Verwalter { pub an: RwSignal<bool>, stand: Geladen<BilderStand>, neu: Callback<()>, fehler: RwSignal<String> }

impl Verwalter {
    pub fn neu(zettel: i64, an: RwSignal<bool>, neu: Callback<()>, fehler: RwSignal<String>) -> Self {
        let stand = lade::<BilderStand>(format!("/api/zettel/{zettel}/bilder"));
        // Solange die App sucht, ab und zu nachsehen. Danach den Lernzettel neu laden.
        Effect::new(move |davor: Option<bool>| {
            let laeuft = stand.wert.with(|s| matches!(s, Some(Ok(s)) if s.suche.iter().any(|b| b.laeuft)));
            if laeuft { set_timeout(move || stand.neu(), Duration::from_secs(4)); }
            if davor == Some(true) && !laeuft { neu.run(()); }
            laeuft
        });
        Self { an, stand, neu, fehler }
    }
    fn tu(self, art: &'static str, pfad: String) {
        spawn_local(async move { match sende::<()>(art, &pfad, &()).await { Ok(()) => { let _ = self.fehler.try_set(String::new()); self.stand.neu(); self.neu.run(()) } Err(e) => { let _ = self.fehler.try_set(e); } } });
    }
}

/// Unter jedem Bild. Erst wenn der Admin ändern will, stehen dort alle Knöpfe.
#[component]
pub fn Knoepfe(v: Verwalter, kapitel: i64, d: Darstellung) -> impl IntoView {
    let id = d.bild.as_ref().map_or(0, |b| b.id);
    let tippt = RwSignal::new(false);
    let (titel, d) = (d.titel.clone(), StoredValue::new(d));
    let stellen = d.with_value(|d| d.bild.as_ref().map_or(0, |b| b.punkte.len()));
    let suche = Memo::new(move |_| v.stand.wert.with(|s| match s { Some(Ok(s)) => s.suche.iter().find(|b| b.bild == id).cloned(), _ => None }));
    view! {
        {move || suche.get().map(|s| if s.laeuft { view! { <p class="leise" role="status">{if s.text.is_empty() { "Ein anderes Bild ist gleich dran …".to_string() } else { format!("{} …", s.text) }}</p> }.into_any() } else { view! { <p class="leise" role="status">{s.text}</p> }.into_any() })}
        {move || if !v.an.get() { view! { <button type="button" class="verweis" on:click=move |_| v.an.set(true)>"Bild ändern"</button> }.into_any() } else { view! { <div class="bildknoepfe">
            <button type="button" class="alt klein" disabled=move || suche.with(|s| s.as_ref().is_some_and(|s| s.laeuft)) on:click=move |_| v.tu("POST", format!("/api/bild/{id}/anderes"))>"Anderes Bild suchen"</button>
            <Hochladen v kapitel ersetzt=Some((id, titel.clone())) text="Eigenes Bild nehmen"/>
            <button type="button" class="alt klein" on:click=move |_| tippt.set(true)>{if stellen == 0 { "Stellen zum Beschriften antippen" } else { "Stellen ändern" }}</button>
        </div> }.into_any() }}
        {move || tippt.get().then(|| view! { <Stellen v d=d.get_value() auf=tippt/> })}
    }
}

/// Am Ende eines Themas: ein weiteres Bild dazu.
#[component]
pub fn Dazu(v: Verwalter, kapitel: i64) -> impl IntoView {
    view! { <Show when=move || v.an.get()><div class="bildknoepfe"><Hochladen v kapitel ersetzt=None text="Bild oder Zeichnung aus dem Heft hinzufügen"/></div></Show> }
}

/// Von der KI gemalt und mehrfach geprüft. Zu sehen bekommt es sonst erst jemand, wenn der Admin Ja sagt.
#[component]
pub fn Vorschlaege(v: Verwalter) -> impl IntoView {
    move || v.stand.wert.with(|s| match s { Some(Ok(s)) => s.vorschlaege.clone(), _ => vec![] }).into_iter().map(|x| { let id = x.id; view! { <div class="zettel">
        <h2>"Die KI hat ein Bild gemalt"</h2>
        <p>{format!("Zu „{}“ gab es kein fertiges Bild, das passt. Der KI-Rechner hat dieses fünfmal geprüft und keinen Fehler gefunden. Trotzdem kann etwas falsch sein. Vergleiche es mit deinem Buch, vor allem rechts und links: Vertauschte Seiten bemerkt die KI nicht.", x.darstellung.titel)}</p>
        <MusterBild d=x.darstellung/>
        <p class="leise">"Noch siehst nur du es."</p>
        <div class="zwei-knoepfe"><button type="button" class="alt" on:click=move |_| v.tu("DELETE", format!("/api/bildvorschlaege/{id}"))>"Nicht nehmen"</button><button type="button" on:click=move |_| v.tu("POST", format!("/api/bildvorschlaege/{id}"))>"Es stimmt, nehmen"</button></div>
    </div> } }).collect_view()
}

// ── Auf dem Bild zeigen ───────────────────────────────────────────────────

/// Links, oben, Breite und Höhe in Prozent.
type Stelle = [f32; 4];

fn als_stil(s: Stelle) -> String { format!("left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%", s[0], s[1], s[2], s[3]) }

/// Ein Bild, auf dem man tippt oder ein Rechteck zieht. Beim Tippen sind Breite und Höhe 0.
#[component]
fn Zeigen(src: String, fertig: Callback<Stelle>, children: Children) -> impl IntoView {
    let feld = NodeRef::<leptos::html::Div>::new();
    let (start, zug) = (StoredValue::new(None::<(f32, f32)>), RwSignal::new(None::<Stelle>));
    let ort = move |ev: &PointerEvent| feld.get_untracked().map_or((0.0, 0.0), |f| {
        let r = f.get_bounding_client_rect();
        let anteil = |x: f64, von: f64, laenge: f64| ((x - von) / laenge.max(1.0) * 100.0).clamp(0.0, 100.0) as f32;
        (anteil(ev.client_x().into(), r.left(), r.width()), anteil(ev.client_y().into(), r.top(), r.height()))
    });
    let rechteck = |a: (f32, f32), b: (f32, f32)| [a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()];
    view! { <div class="zeigen" node_ref=feld
        on:pointerdown=move |ev| if ev.button() == 0 { ev.prevent_default(); start.set_value(Some(ort(&ev))); if let Some(f) = feld.get_untracked() { let _ = f.set_pointer_capture(ev.pointer_id()); } }
        on:pointermove=move |ev| if let Some(a) = start.get_value() { zug.set(Some(rechteck(a, ort(&ev)))) }
        on:pointerup=move |ev| if let Some(a) = start.get_value() {
            start.set_value(None);
            zug.set(None);
            let s = rechteck(a, ort(&ev));
            // Ein Finger wackelt. Erst ab dieser Größe war es gezogen.
            fertig.run(if s[2] < 2.0 || s[3] < 1.0 { [a.0, a.1, 0.0, 0.0] } else { s })
        }
        on:pointercancel=move |_| { start.set_value(None); zug.set(None) }>
        <img src=src alt="Dein Bild" draggable="false"/>{children()}
        {move || zug.get().map(|z| view! { <i class="rahmen" style=als_stil(z)></i> })}
    </div> }
}

/// Fenster über der Seite. Es geht auf, sobald es da ist.
#[component]
fn Fenster(titel: &'static str, zu: Callback<()>, children: Children) -> impl IntoView {
    let blatt = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| if let Some(b) = blatt.get() && !b.open() { let _ = b.show_modal(); });
    view! { <dialog class="blatt glas bildfenster" node_ref=blatt aria-label=titel on:close=move |_| zu.run(())><div class="blatt-innen">
        <div class="blatt-kopf"><h2>{titel}</h2><button type="button" class="rund" aria-label="Schließen" on:click=move |_| zu.run(())><Symbol name="zu"/></button></div>
        {children()}
    </div></dialog> }
}

// ── Hochladen und ausschneiden ────────────────────────────────────────────

#[component]
fn Hochladen(v: Verwalter, kapitel: i64, /// Nummer und Titel des Bilds, an dessen Stelle es kommt.
    ersetzt: Option<(i64, String)>, text: &'static str) -> impl IntoView {
    let (foto, bild_da) = (StoredValue::new_local(None::<Blob>), RwSignal::new(None::<String>));
    let (teil, laeuft, fehler) = (RwSignal::new(None::<Stelle>), RwSignal::new(false), RwSignal::new(String::new()));
    let (alt, titel) = match ersetzt { Some((id, t)) => (Some(id), RwSignal::new(t)), None => (None, RwSignal::new(String::new())) };
    let zu = move || { if let Some(a) = bild_da.get_untracked() { let _ = web_sys::Url::revoke_object_url(&a); } foto.set_value(None); bild_da.set(None); teil.set(None); fehler.set(String::new()); };
    let gewaehlt = move |ev: web_sys::Event| {
        let Some(f) = bild::dateien(&ev).into_iter().next() else { return };
        v.fehler.set(String::new());
        spawn_local(async move { match bild::verkleinere(&f, bild::HEFT).await {
            Ok(b) => { let a = web_sys::Url::create_object_url_with_blob(&b).ok(); let _ = foto.try_set_value(Some(b)); let _ = bild_da.try_set(a); }
            Err(e) => { let _ = v.fehler.try_set(e); }
        } });
    };
    let schicke = move |_| {
        let Some(b) = foto.get_value() else { return };
        if titel.with_untracked(|t| t.trim().is_empty()) { fehler.set("Schreib dazu, was das Bild zeigt.".into()); return; }
        laeuft.set(true);
        let pfad = format!("/api/kapitel/{kapitel}/bild?titel={}{}", js_sys::encode_uri_component(titel.get_untracked().trim()), alt.map(|a| format!("&ersetzt={a}")).unwrap_or_default());
        spawn_local(async move {
            let r = match bild::ausschnitt(&b, teil.get_untracked().unwrap_or([0.0, 0.0, 100.0, 100.0]).map(|x| f64::from(x) / 100.0), KANTE).await { Ok(b) => sende_bild::<i64>(&pfad, &b).await, Err(e) => Err(e) };
            let _ = laeuft.try_set(false);
            match r { Ok(_) => { zu(); v.stand.neu(); v.neu.run(()) } Err(e) => { let _ = fehler.try_set(e); } }
        });
    };
    let markiert = Callback::new(move |s: Stelle| teil.set((s[2] > 0.0).then_some(s)));
    view! { <label class="knopf alt klein">{text}<input type="file" accept="image/*" on:change=gewaehlt/></label>
        {move || bild_da.get().map(|src| view! { <Fenster titel="Bild ausschneiden" zu=Callback::new(move |()| zu())>
            <p>"Zieh mit dem Finger ein Rechteck um die Zeichnung. Ohne Rechteck kommt das ganze Bild hinein."</p>
            <Zeigen src fertig=markiert>{move || teil.get().map(|t| view! { <i class="rahmen fest" style=als_stil(t)></i> })}</Zeigen>
            <label>"Was zeigt das Bild?"<input maxlength="80" placeholder="Aufbau des Herzens" bind:value=titel/></label>
            <p class="leise">"Alle, die den Lernzettel lesen dürfen, sehen das Bild. Nimm nur eigene Bilder oder solche, die du zeigen darfst, und keine Namen oder Gesichter. Keine KI sieht es."</p>
            <p class="fehler" role="alert">{fehler}</p>
            <button type="button" disabled=laeuft on:click=schicke>{move || if laeuft.get() { "Einen Moment …" } else if teil.with(Option::is_some) { "Ausschnitt nehmen" } else { "Ganzes Bild nehmen" }}</button>
        </Fenster> })} }
}

// ── Stellen zum Beschriften ───────────────────────────────────────────────

#[component]
fn Stellen(v: Verwalter, d: Darstellung, auf: RwSignal<bool>) -> impl IntoView {
    let Some(b) = d.bild.clone() else { return ().into_any() };
    let (id, laeuft, fehler) = (b.id, RwSignal::new(false), RwSignal::new(String::new()));
    let p = RwSignal::new(b.punkte);
    // Teile, die schon am Bild stehen, lassen sich auswählen statt tippen.
    let teile: Vec<String> = d.daten["teile"].as_array().into_iter().flatten().filter_map(|t| Some(t["teil"].as_str()?.to_string())).collect();
    let liste = StoredValue::new(format!("teile-{id}"));
    let dazu = Callback::new(move |s: Stelle| {
        if p.with_untracked(Vec::len) >= BILDPUNKTE { fehler.set(format!("Mehr als {BILDPUNKTE} Stellen gehen nicht.")); return; }
        fehler.set(String::new());
        p.update(|p| p.push(Bildpunkt { name: String::new(), x: s[0], y: s[1], b: s[2], h: s[3] }));
        let feld = format!("stelle-{id}-{}", p.with_untracked(Vec::len) - 1);
        request_animation_frame(move || if let Some(f) = document().get_element_by_id(&feld).and_then(|f| f.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = f.focus(); });
    });
    let sichere = move |_| {
        laeuft.set(true);
        spawn_local(async move {
            let r = sende::<()>("PUT", &format!("/api/bild/{id}/punkte"), &p.get_untracked()).await;
            let _ = laeuft.try_set(false);
            match r { Ok(()) => { auf.set(false); v.neu.run(()) } Err(e) => { let _ = fehler.try_set(e); } }
        });
    };
    view! { <Fenster titel="Stellen zum Beschriften" zu=Callback::new(move |()| auf.set(false))>
        <p>"Tippe auf einen Teil und schreib seinen Namen dazu. Daraus wird eine Aufgabe zum Beschriften."</p>
        <p class="leise">"Steht der Name schon gedruckt im Bild, zieh ein Rechteck darüber. In der Aufgabe ist er dann verdeckt."</p>
        <Zeigen src=adresse(&format!("/api/bild/{id}")) fertig=dazu>{move || p.get().into_iter().enumerate().map(|(i, x)| if x.b > 0.0 { view! { <b class="m-deckel durchsichtig" style=als_stil([x.x, x.y, x.b, x.h])>{i + 1}</b> }.into_any() } else { view! { <b class="m-stelle" style=format!("left:{:.2}%;top:{:.2}%", x.x, x.y)>{i + 1}</b> }.into_any() }).collect_view()}</Zeigen>
        <datalist id=liste.get_value()>{teile.into_iter().map(|t| view! { <option value=t></option> }).collect_view()}</datalist>
        <For each=move || 0..p.with(Vec::len) key=|i| *i children=move |i| view! { <div class="stellenzeile"><b class="nummer">{i + 1}</b>
            <input id=format!("stelle-{id}-{i}") list=liste.get_value() maxlength="60" placeholder="Name" aria-label=format!("Name der Stelle {}", i + 1) prop:value=move || p.with(|p| p.get(i).map(|x| x.name.clone()).unwrap_or_default()) on:input=move |ev| { let n = event_target_value(&ev); p.update(|p| if let Some(x) = p.get_mut(i) { x.name = n }) }/>
            <button type="button" class="rund" aria-label=format!("Stelle {} löschen", i + 1) on:click=move |_| p.update(|p| if i < p.len() { p.remove(i); })><Symbol name="tonne"/></button></div> }/>
        <p class="fehler" role="alert">{fehler}</p>
        {move || p.with(|p| p.len() == 1).then(|| view! { <p class="leise">"Eine Aufgabe gibt es ab 2 Stellen."</p> })}
        <button type="button" disabled=laeuft on:click=sichere>"Speichern"</button>
    </Fenster> }.into_any()
}
