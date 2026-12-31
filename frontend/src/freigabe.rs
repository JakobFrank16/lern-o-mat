//! Einen Lernzettel freigeben: Aktionsmenü nach langem Drücken, Auswahl von Personen und Gruppen, Übersicht zum Prüfen. Nur für den Admin.
//! An den Server gehen immer die geprüften Personen, nie nur eine Gruppe. So gilt genau das, was in der Übersicht stand.
use crate::{glas::Symbol, konto::Sicher, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeSet;
use std::time::Duration;
use wasm_bindgen::JsCast;

const DRUCK: Duration = Duration::from_millis(450);
/// So lange hebt sich der Zettel ab, bevor das Menü kommt.
const HEBEN: Duration = Duration::from_millis(230);

// ── Langes Drücken ────────────────────────────────────────────────────────

/// Wo der Finger ist, wenn sich das Menü öffnet.
pub type Ort = (i32, i32);

#[derive(Clone, Copy, PartialEq)]
enum Lage { Gedrueckt, Gehoben }

/// Langes Drücken auf einen Zettel: Er gibt erst nach, hebt sich dann ab, und das Menü springt aus ihm heraus. Auch der Rechtsklick und die Menütaste öffnen.
#[derive(Clone, Copy)]
pub struct LangDruck { start: StoredValue<Option<(Ort, TimeoutHandle)>>, gerade: StoredValue<bool>, wer: RwSignal<Option<(i64, Lage)>>, pub offen: RwSignal<Option<(i64, Ort)>> }

impl LangDruck {
    pub fn neu() -> Self { Self { start: StoredValue::new(None), gerade: StoredValue::new(false), wer: RwSignal::new(None), offen: RwSignal::new(None) } }
    pub fn gedrueckt(self, id: i64) -> bool { self.wer.get() == Some((id, Lage::Gedrueckt)) }
    pub fn gehoben(self, id: i64) -> bool { self.wer.get() == Some((id, Lage::Gehoben)) }
    pub fn runter(self, ev: &web_sys::PointerEvent, id: i64) {
        self.weg();
        self.gerade.set_value(false);
        if ev.button() != 0 { return; }
        let ort = (ev.client_x(), ev.client_y());
        self.wer.set(Some((id, Lage::Gedrueckt)));
        if let Ok(t) = set_timeout_with_handle(move || self.hebe(id, ort), DRUCK) { self.start.set_value(Some((ort, t))); }
    }
    fn hebe(self, id: i64, ort: Ort) {
        // Ist die Seite inzwischen weg, gibt es nichts zu heben.
        if self.wer.try_set(Some((id, Lage::Gehoben))).is_some() { return; }
        self.start.set_value(None);
        self.gerade.set_value(true);
        crate::glas::tick();
        set_timeout(move || { let _ = self.offen.try_set(Some((id, ort))); }, HEBEN);
    }
    /// Wer scrollt oder zieht, drückt nicht lange. Ein bisschen wackelt jeder Finger.
    pub fn bewegt(self, ev: &web_sys::PointerEvent) { if self.start.get_value().is_some_and(|((x, y), _)| f64::from(ev.client_x() - x).hypot(f64::from(ev.client_y() - y)) > 15.0) { self.weg() } }
    pub fn weg(self) {
        if let Some((_, t)) = self.start.get_value() { t.clear(); self.start.set_value(None); self.wer.set(None); }
    }
    pub fn menue(self, ev: &web_sys::MouseEvent, id: i64) {
        ev.prevent_default();
        // Android meldet das lange Drücken selbst, manchmal etwas früher.
        if !self.gerade.get_value() { self.weg(); self.hebe(id, (ev.client_x(), ev.client_y())); }
    }
    /// Das Loslassen nach langem Drücken soll den Zettel nicht öffnen.
    pub fn klick(self, ev: &web_sys::MouseEvent) { if self.gerade.get_value() { ev.prevent_default(); self.gerade.set_value(false); } }
    pub fn zu(self) { self.offen.set(None); self.wer.set(None); self.gerade.set_value(false); }
}

// ── Auswahl ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Schritt { Menue, Auswahl, Pruefen }

/// Wer angekreuzt ist: einzeln oder über eine Gruppe, außer man hat die Person wieder abgewählt. Jede Person kommt höchstens einmal vor.
#[derive(Clone, Default, PartialEq)]
struct Wahl { einzeln: BTreeSet<i64>, gruppen: BTreeSet<i64>, ohne: BTreeSet<i64> }

impl Wahl {
    fn ueber<'a>(&self, gruppen: &'a [Gruppe], p: i64) -> Vec<&'a str> { gruppen.iter().filter(|g| self.gruppen.contains(&g.id) && g.nutzer.contains(&p)).map(|g| g.name.as_str()).collect() }
    fn dabei(&self, gruppen: &[Gruppe], p: i64) -> bool { self.einzeln.contains(&p) || (!self.ohne.contains(&p) && !self.ueber(gruppen, p).is_empty()) }
    fn person(&mut self, gruppen: &[Gruppe], p: i64, an: bool) { if an { self.ohne.remove(&p); if self.ueber(gruppen, p).is_empty() { self.einzeln.insert(p); } } else { self.einzeln.remove(&p); self.ohne.insert(p); } }
    fn gruppe(&mut self, g: &Gruppe, an: bool) { for p in &g.nutzer { self.ohne.remove(p); } if an { self.gruppen.insert(g.id); } else { self.gruppen.remove(&g.id); } }
}

fn personen(n: usize) -> String { if n == 1 { "1 Person".into() } else { format!("{n} Personen") } }

/// Warum jemand Zugriff hat.
fn grund(e: &Empfaenger) -> String {
    let mut t: Vec<String> = e.gruppen.iter().map(|g| format!("über {g}")).collect();
    if e.einzeln { t.push("einzeln ausgewählt".into()); }
    if let Some(l) = e.link { t.push(format!("über Link {l}")); }
    if t.is_empty() { t.push("weil er für alle gilt".into()); }
    let nur: Vec<_> = e.teile.iter().map(|t| match t { Teil::Lesen => "Lernzettel", Teil::Quiz => "Quiz", Teil::Probe => "Probearbeit" }).collect();
    format!("{}{}{}", t.join(", "), e.seit.map(|s| format!(" · seit {}", datum(s))).unwrap_or_default(), if nur.is_empty() { String::new() } else { format!(" · Teile: {}", nur.join(", ")) })
}

/// Freigeben von einem ganzen Fach aus: Bei mehreren Lernzetteln wählt man erst einen. `zu` bekommt, ob sich etwas geändert hat.
#[component]
pub fn FachBlatt(fach: String, von: Ort, zettel: Vec<ZettelKurz>, #[prop(into)] zu: Callback<bool>) -> impl IntoView {
    if let [z] = &zettel[..] { return view! { <FreigabeBlatt id=z.id von loeschen=true zu/> }.into_any(); }
    let wahl = RwSignal::new(None::<i64>);
    let blatt = NodeRef::<leptos::html::Dialog>::new();
    // Wie unten: Das Loslassen nach dem langen Drücken schließt nicht.
    let unten = StoredValue::new(false);
    Effect::new(move |_| if let Some(b) = blatt.get() && !b.open() {
        let _ = b.show_modal();
        let _ = web_sys::HtmlElement::style(&b).set_property("transform-origin", &format!("{}px {}px", von.0 - b.offset_left(), von.1 - b.offset_top()));
    });
    let zettel = StoredValue::new(zettel);
    (move || match wahl.get() {
        Some(id) => view! { <FreigabeBlatt id loeschen=true zu/> }.into_any(),
        None => view! { <dialog class="blatt glas freigabe springt" node_ref=blatt aria-labelledby="fachblatt-titel"
            on:close=move |_| if wahl.with_untracked(Option::is_none) { zu.run(false) }
            on:pointerdown=move |_| unten.set_value(true)
            on:click=move |ev| if unten.get_value() && ev.target() == blatt.get_untracked().map(|b| b.unchecked_into()) { zu.run(false) }>
            <div class="blatt-innen">
                <div class="blatt-kopf"><h2 id="fachblatt-titel">{fach.clone()}</h2><button type="button" class="rund" aria-label="Schließen" on:click=move |_| zu.run(false)><Symbol name="zu"/></button></div>
                <p>"Welchen Lernzettel möchtest du freigeben?"</p>
                {zettel.get_value().into_iter().map(|z| { let id = z.id; view! { <button type="button" class="zeile-wahl" on:click=move |_| wahl.set(Some(id))><strong>{z.titel}{crate::zettel::wann(z.erstellt)}</strong>{z.freigabe.map(|s| view! { <span class="schild" class:gut=s.frei()>{s.text()}</span> })}</button> } }).collect_view()}
            </div>
        </dialog> }.into_any(),
    }).into_any()
}

/// Blatt mit Menü, Auswahl und Prüfung für einen Lernzettel. `zu` bekommt, ob sich etwas geändert hat. `loeschen` bietet an, den Zettel ganz zu löschen.
#[component]
pub fn FreigabeBlatt(id: i64, #[prop(optional)] von: Option<Ort>, #[prop(optional)] loeschen: bool, #[prop(into)] zu: Callback<bool>) -> impl IntoView {
    let blatt = NodeRef::<leptos::html::Dialog>::new();
    let (frei, konten, gruppen) = (lade::<ZettelFreigabe>(format!("/api/zettel/{id}/freigabe")), lade::<Vec<Konto>>("/api/konten"), lade::<Vec<Gruppe>>("/api/gruppen"));
    let (schritt, wahl, suche) = (RwSignal::new(Schritt::Menue), RwSignal::new(Wahl::default()), RwSignal::new(String::new()));
    let (fehler, meldung, laeuft, neu) = (RwSignal::new(String::new()), RwSignal::new(""), RwSignal::new(false), StoredValue::new(false));
    // Erst schließen, wenn der Finger auch hier aufgesetzt hat: Sonst zählt das Loslassen nach dem langen Drücken.
    let unten = StoredValue::new(false);
    let schliesse = move || zu.run(neu.get_value());
    Effect::new(move |_| if let Some(b) = blatt.get() && !b.open() {
        let _ = b.show_modal();
        if let Some((x, y)) = von { let _ = web_sys::HtmlElement::style(&b).set_property("transform-origin", &format!("{}px {}px", x - b.offset_left(), y - b.offset_top())); }
    });
    Effect::new(move |_| { schritt.track(); if let Some(b) = blatt.get() { b.set_scroll_top(0); } });

    let leute = Memo::new(move |_| konten.wert.with(|k| match k { Some(Ok(k)) => k.iter().filter(|k| !k.admin && k.stand != KontoStand::Wartet).map(|k| (k.id, if k.stand == KontoStand::Gesperrt { format!("{} (gesperrt)", k.name) } else { k.name.clone() })).collect::<Vec<_>>(), _ => vec![] }));
    let alle_gruppen = Memo::new(move |_| gruppen.wert.with(|g| match g { Some(Ok(g)) => g.clone(), _ => vec![] }));
    let bisher = Memo::new(move |_| frei.wert.with(|f| match f { Some(Ok(f)) => f.empfaenger.clone(), _ => vec![] }));
    let gewaehlt = Memo::new(move |_| wahl.with(|w| alle_gruppen.with(|g| leute.with(|l| l.iter().filter(|(p, _)| w.dabei(g, *p)).cloned().collect::<Vec<_>>()))));

    let waehlen = move |_| {
        // Zum Bearbeiten ist angekreuzt, wer den Lernzettel jetzt lesen kann. Wer nur ein Quiz hat, bekommt nicht unbemerkt mehr.
        wahl.set(Wahl { einzeln: bisher.with_untracked(|b| b.iter().filter(|e| e.teile.is_empty() || e.teile.contains(&Teil::Lesen)).map(|e| e.id).collect()), ..Default::default() });
        suche.set(String::new());
        meldung.set("");
        fehler.set(String::new());
        schritt.set(Schritt::Auswahl);
    };
    let schicke = move |art: &'static str, daten: FreigabeWahl, text: &'static str| {
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<()>(art, &format!("/api/zettel/{id}/freigabe"), &daten).await {
                Ok(()) => { let _ = neu.try_set_value(true); frei.neu(); let _ = meldung.try_set(text); let _ = schritt.try_set(Schritt::Menue); }
                Err(e) => { let _ = fehler.try_set(e); }
            }
            let _ = laeuft.try_set(false);
        });
    };
    let bestaetige = move |_| {
        let alt: BTreeSet<i64> = bisher.with_untracked(|b| b.iter().map(|e| e.id).collect());
        let w = wahl.get_untracked();
        schicke("POST", FreigabeWahl { personen: gewaehlt.with_untracked(|g| g.iter().map(|p| p.0).collect()), einzeln: w.einzeln.difference(&alt).copied().collect(), gruppen: w.gruppen.into_iter().collect() }, "Gespeichert ✓");
    };

    let loesche = move |()| {
        if laeuft.get_untracked() { return; }
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<()>("DELETE", &format!("/api/zettel/{id}"), &()).await { Ok(()) => { let _ = zu.try_run(true); } Err(e) => { let _ = fehler.try_set(e); let _ = laeuft.try_set(false); } }
        });
    };

    let menue = move || frei.zeige(move |f| {
        let da = f.stand.frei();
        let n = f.empfaenger.len();
        view! {
            <p><span class="schild" class:gut=da>{f.stand.text()}</span></p>
            <p role="status">{meldung}</p>
            {if da { view! {
                <button type="button" on:click=waehlen>"Freigabe bearbeiten"</button>
                <Sicher text="Freigabe zurücknehmen" frage="Wirklich? Dann sieht ihn niemand mehr." klasse="alt weg" tu=move |()| schicke("DELETE", FreigabeWahl::default(), "Zurückgenommen ✓ Der Zettel selbst bleibt gespeichert. Gibst du ihn wieder frei, fangen alle bei null an.")/>
                <h3>"Wer hat Zugriff?"</h3>
                <p class="leise">{f.erstellt.map(|e| format!("Freigegeben am {}. ", datum(e)))}{f.bearbeitet.map(|b| format!("Zuletzt bearbeitet am {}. ", datum(b)))}
                    {(!f.links.is_empty()).then(|| format!("Auch wer {} benutzt, bekommt ihn. ", f.links.iter().map(|l| format!("Link {l}")).collect::<Vec<_>>().join(" oder ")))}
                    {f.alle.then_some("Gilt für alle Konten, auch für neue.")}</p>
                {(n == 0).then(|| view! { <p>"Bisher niemand."</p> })}
                <ul class="empfaenger">{f.empfaenger.iter().map(|e| view! { <li><strong>{e.name.clone()}</strong><span class="leise">{grund(e)}</span></li> }).collect_view()}</ul>
            }.into_any() } else { view! {
                <p>"Gerade siehst nur du diesen Zettel."</p>
                <button type="button" on:click=waehlen>"Zettel freigeben"</button>
            }.into_any() }}
            {loeschen.then(|| view! {
                <h3>"Zettel löschen"</h3>
                <p class="leise">{match n { 0 => "Quiz, Probearbeiten und Ergebnisse verschwinden mit.".to_string(), 1 => format!("Quiz, Probearbeiten und Ergebnisse verschwinden mit, auch bei {}.", f.empfaenger[0].name), n => format!("Quiz, Karten, Probearbeiten und Ergebnisse verschwinden mit, auch bei den {n} Personen mit Zugriff.") }}" Das lässt sich nicht zurückholen."</p>
                <Sicher text="Zettel löschen" frage="Wirklich endgültig löschen?" klasse="alt weg" tu=loesche/>
            })}
        }
    });

    let auswahl = move || view! {
        <p>"Wähle Gruppen, einzelne Personen oder beides. Sie sehen dann Lernzettel, Quiz und Probearbeiten."</p>
        <h3>"Personengruppen"</h3>
        {move || { let l = alle_gruppen.get(); if l.is_empty() { view! { <p class="leise">"Noch keine. Du kannst sie in der Verwaltung unter „Personengruppen“ anlegen."</p> }.into_any() } else { l.into_iter().map(|g| {
            let (gid, zahl, name) = (g.id, g.nutzer.len(), g.name.clone());
            view! { <label class="wahl"><input type="checkbox" disabled=zahl == 0 prop:checked=move || wahl.with(|w| w.gruppen.contains(&gid)) on:change=move |ev| { let an = event_target_checked(&ev); wahl.update(|w| w.gruppe(&g, an)) }/>
                <span>{name}<br/><span class="leise">{if zahl == 0 { "Noch niemand darin".into() } else { personen(zahl) }}</span></span></label> }
        }).collect_view().into_any() } }}
        <h3>"Personen"</h3>
        {move || (leute.with(Vec::len) > 8).then(|| view! { <input type="search" placeholder="Name suchen" aria-label="Person suchen" bind:value=suche/> })}
        {move || konten.wert.with(|k| match k { None => Some("Lädt …".to_string()), Some(Err(e)) => Some(e.clone()), Some(Ok(_)) => leute.with(Vec::is_empty).then(|| "Es gibt noch keine anderen Konten.".into()) }).map(|t| view! { <p class="leise">{t}</p> })}
        {move || { let s = suche.get().trim().to_lowercase(); leute.get().into_iter().filter(|(_, n)| n.to_lowercase().contains(&s)).map(|(p, name)| {
            let nur = bisher.with_untracked(|b| b.iter().find(|e| e.id == p && !e.teile.is_empty()).map(|e| format!("bisher {}", grund(e).rsplit(" · ").next().unwrap_or_default())));
            let ueber = move || wahl.with(|w| alle_gruppen.with(|g| if w.ohne.contains(&p) { String::new() } else { w.ueber(g, p).iter().map(|g| format!("über {g}")).collect::<Vec<_>>().join(", ") }));
            view! { <label class="wahl"><input type="checkbox" prop:checked=move || wahl.with(|w| alle_gruppen.with(|g| w.dabei(g, p))) on:change=move |ev| { let an = event_target_checked(&ev); wahl.update(|w| alle_gruppen.with_untracked(|g| w.person(g, p, an))) }/>
                <span>{name}{move || { let t: Vec<String> = [Some(ueber()).filter(|u| !u.is_empty()), nur.clone()].into_iter().flatten().collect(); (!t.is_empty()).then(|| view! { <br/><span class="leise">{t.join(" · ")}</span> }) }}</span></label> }
        }).collect_view() }}
        <div class="abschluss"><p role="status">{move || match gewaehlt.with(Vec::len) { 0 => "Niemand ausgewählt".into(), n => format!("{} ausgewählt", personen(n)) }}</p>
            <button type="button" disabled=move || gewaehlt.with(Vec::is_empty) on:click=move |_| schritt.set(Schritt::Pruefen)>"Weiter"</button></div>
    };

    let pruefen = move || {
        let (jetzt, alt) = (gewaehlt.get(), bisher.get());
        let (w, g) = (wahl.get(), alle_gruppen.get());
        let namen: BTreeSet<i64> = jetzt.iter().map(|p| p.0).collect();
        let weg: Vec<_> = alt.iter().filter(|e| !namen.contains(&e.id)).map(|e| e.name.clone()).collect();
        let n = jetzt.len();
        let breit = frei.wert.with_untracked(|f| match f { Some(Ok(f)) => { let mut l: Vec<String> = f.links.iter().map(|l| format!("Link {l}")).collect(); if f.alle { l.insert(0, "„Für alle“".into()); } l.join(" und ") } _ => String::new() });
        let war_frei = !alt.is_empty() || !breit.is_empty();
        view! {
            <p>"Stimmt das so? Danach sehen nur diese Personen den Zettel."</p>
            {(!w.gruppen.is_empty()).then(|| view! { <p class="leise">"Gruppen: "{g.iter().filter(|g| w.gruppen.contains(&g.id)).map(|g| g.name.clone()).collect::<Vec<_>>().join(", ")}". Es gilt für die Mitglieder von jetzt. Wer später dazukommt, sieht den Zettel nicht von selbst."</p> })}
            <h3>{format!("Zugriff ({n})")}</h3>
            <ul class="empfaenger">{jetzt.iter().map(|(p, name)| {
                let ueber: Vec<_> = if w.ohne.contains(p) { vec![] } else { w.ueber(&g, *p).iter().map(|g| format!("über {g}")).collect() };
                let alt = alt.iter().find(|e| e.id == *p);
                view! { <li><strong>{name.clone()}</strong><span class="leise">{match alt { Some(e) if e.teile.is_empty() => "hat schon Zugriff".into(), Some(_) => "sieht jetzt alles statt nur Teile".into(), None if ueber.is_empty() => "einzeln ausgewählt".to_string(), None => ueber.join(", ") }}</span></li> }
            }).collect_view()}</ul>
            {jetzt.iter().any(|(p, _)| !alt.iter().any(|e| e.id == *p)).then(|| view! { <p class="leise">"Wer den Zettel neu bekommt, fängt bei null an. Hatte die Person ihn früher schon, werden ihr alter Fortschritt und ihre Noten dazu gelöscht."</p> })}
            {(!weg.is_empty()).then(|| view! { <div class="warnung"><strong>{format!("Verlieren den Zugriff ({})", weg.len())}</strong><p>{weg.join(", ")}</p></div> })}
            {(!breit.is_empty()).then(|| view! { <p class="warnung">{format!("Für diesen Zettel gilt bisher auch: {breit}. Das endet mit dem Speichern.")}</p> })}
            <div class="abschluss"><button type="button" class="alt" on:click=move |_| schritt.set(Schritt::Auswahl)>"Zurück"</button>
                <button type="button" class="breit" disabled=laeuft on:click=bestaetige>{if war_frei { "Änderung speichern".to_string() } else { format!("Für {} freigeben", personen(n)) }}</button></div>
        }
    };

    view! { <dialog class="blatt glas freigabe" class:springt=von.is_some() node_ref=blatt aria-labelledby="freigabe-titel"
        on:close=move |_| schliesse()
        on:pointerdown=move |_| unten.set_value(true)
        on:click=move |ev| if unten.get_value() && ev.target() == blatt.get_untracked().map(|b| b.unchecked_into()) { schliesse() }>
        <div class="blatt-innen">
            <div class="blatt-kopf"><h2 id="freigabe-titel">{move || match schritt.get() { Schritt::Menue => frei.wert.with(|f| match f { Some(Ok(f)) => f.titel.clone(), _ => "Freigabe".into() }), Schritt::Auswahl => "Wer soll ihn sehen?".into(), Schritt::Pruefen => "Bitte prüfen".into() }}</h2>
                <button type="button" class="rund" aria-label="Schließen" on:click=move |_| schliesse()><Symbol name="zu"/></button></div>
            <p class="fehler" role="alert">{fehler}</p>
            {move || match schritt.get() { Schritt::Menue => menue().into_any(), Schritt::Auswahl => auswahl().into_any(), Schritt::Pruefen => pruefen().into_any() }}
        </div>
    </dialog> }
}
