//! Eine Aufgabe zum Ausfüllen und danach mit Lösung. Quiz und Probearbeit benutzen dieselben Felder.
use crate::{glas::{Symbol, tick}, zettel::{AufgabenBild, GrafikBild}};
use gemeinsam::*;
use leptos::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};
use wasm_bindgen::JsCast;

/// Welche Stelle wo steht, aus der gespeicherten Antwort.
fn stellen(antwort: &str, n: usize) -> Vec<Option<usize>> { serde_json::from_str::<Vec<Option<usize>>>(antwort).ok().filter(|l| l.len() == n).unwrap_or_else(|| vec![None; n]) }
fn gewaehlt(antwort: &str) -> Vec<usize> { serde_json::from_str(antwort).unwrap_or_default() }
fn woerter_aus(antwort: &str, n: usize) -> Vec<String> { serde_json::from_str::<Vec<Option<String>>>(antwort).ok().filter(|l| l.len() == n).map_or_else(|| vec![String::new(); n], |l| l.into_iter().map(Option::unwrap_or_default).collect()) }
fn als_text(v: &impl serde::Serialize) -> String { serde_json::to_string(v).unwrap_or_default() }

/// Was abgeschickt wird. Wer die Reihenfolge lässt, wie sie ist, meint sie so.
pub fn abgabe(a: &Aufgabe, antwort: &str) -> String {
    match &a.form { Form::Ordnen { schritte, .. } if leer(antwort) => als_text(&(0..schritte.len()).collect::<Vec<_>>()), _ => antwort.to_string() }
}

// ── Ziehen ────────────────────────────────────────────────────────────────

#[derive(Clone)]
struct Griff { nr: usize, id: i32, x: f64, y: f64, roll: f64, el: web_sys::HtmlElement, an: bool }

/// Karten an ihren Platz ziehen. Mit dem Finger nur am Griff, damit sich die Seite überall sonst scrollen lässt; antippen geht immer.
#[derive(Clone, Copy)]
struct Ziehen { griff: StoredValue<Option<Griff>, LocalStorage>, ueber: RwSignal<Option<usize>>, aktiv: RwSignal<Option<usize>>, eben: StoredValue<bool>, feld: u32 }

impl Ziehen {
    fn neu() -> Self {
        static NR: AtomicU32 = AtomicU32::new(0);
        Self { griff: StoredValue::new_local(None), ueber: RwSignal::new(None), aktiv: RwSignal::new(None), eben: StoredValue::new(false), feld: NR.fetch_add(1, Ordering::Relaxed) }
    }
    /// Name eines Platzes, eindeutig auf der ganzen Seite.
    fn ziel(self, i: usize) -> String { format!("{}-{i}", self.feld) }
    fn runter(self, ev: &web_sys::PointerEvent, nr: usize) {
        self.eben.set_value(false);
        let am_griff = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|t| t.closest(".griff-punkte").ok().flatten().is_some());
        if ev.button() != 0 || ev.pointer_type() != "mouse" && !am_griff { return; }
        let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
        self.griff.set_value(Some(Griff { nr, id: ev.pointer_id(), x: ev.client_x().into(), y: ev.client_y().into(), roll: window().scroll_y().unwrap_or(0.0), el, an: false }));
    }
    fn bewegt(self, ev: &web_sys::PointerEvent) {
        let Some(mut g) = self.griff.get_value().filter(|g| g.id == ev.pointer_id()) else { return };
        let (x, y) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
        if !g.an {
            if (x - g.x).hypot(y - g.y) < 6.0 { return; }
            g.an = true;
            let _ = g.el.set_pointer_capture(g.id);
            self.aktiv.set(Some(g.nr));
            self.griff.set_value(Some(g.clone()));
        }
        // Am Rand rollt die Seite mit.
        let hoehe = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(700.0);
        // In der Probearbeit liegt oben noch die Leiste mit den Aufgaben.
        let oben = if document().query_selector(".aufgaben-leiste").ok().flatten().is_some() { 175.0 } else { 100.0 };
        if y < oben { window().scroll_by_with_x_and_y(0.0, -12.0); } else if y > hoehe - 120.0 { window().scroll_by_with_x_and_y(0.0, 12.0); }
        let rollt = window().scroll_y().unwrap_or(0.0) - g.roll;
        let _ = g.el.style().set_property("transform", &format!("translate({}px,{}px)", x - g.x, y - g.y + rollt));
        let feld = format!("{}-", self.feld);
        let ziel = document().element_from_point(x as f32, y as f32).and_then(|e| e.closest("[data-ziel]").ok().flatten()).and_then(|e| e.get_attribute("data-ziel")).and_then(|z| z.strip_prefix(&feld)?.parse().ok());
        if self.ueber.get_untracked() != ziel { self.ueber.set(ziel); }
    }
    /// Losgelassen: was und wohin, wenn wirklich gezogen wurde.
    fn los(self) -> Option<(usize, Option<usize>)> {
        let g = self.griff.try_update_value(Option::take).flatten()?;
        if !g.an { return None; }
        let _ = g.el.style().remove_property("transform");
        self.aktiv.set(None);
        self.eben.set_value(true);
        let ziel = self.ueber.get_untracked();
        self.ueber.set(None);
        if ziel.is_some() { tick(); }
        Some((g.nr, ziel))
    }
    /// Nach dem Ziehen kommt noch ein Klick, der nichts bedeutet.
    fn klick_gilt(self) -> bool { let e = self.eben.get_value(); self.eben.set_value(false); !e }
}

fn griff_punkte() -> impl IntoView { view! { <span class="griff-punkte" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i><i></i></span> } }

// ── Aufgabentext ──────────────────────────────────────────────────────────

/// Material, Abbildung und Arbeitsauftrag.
#[component]
pub fn Auftrag(a: Aufgabe) -> impl IntoView {
    view! {
        {(!a.material.is_empty()).then(|| view! { <div class="material abschrift">{a.material.clone()}</div> })}
        <p class="auftrag abschrift">{a.text.clone()}</p>
        {a.grafik.clone().map(|g| view! { <GrafikBild g/> })}
        {a.bild.clone().map(|b| view! { <AufgabenBild b/> })}
    }
}

// ── Ausfüllen ─────────────────────────────────────────────────────────────

/// `name`: für Vorlesehilfen, etwa „Aufgabe 2b“. `sofort`: Bei einer einzelnen Auswahl gilt das erste Tippen.
#[component]
pub fn Eingabe(a: Aufgabe, name: String, wert: RwSignal<String>, #[prop(optional, into)] sofort: Option<Callback<()>>) -> impl IntoView {
    // Von Hand Geschriebenes ist abgelesener Text, der nicht in die Felder passt.
    let geschlossen = !matches!(a.form, Form::Frei | Form::Rechnen { .. });
    let von_hand = Memo::new(move |_| geschlossen && wert.with(|w| !leer(w) && serde_json::from_str::<Vec<serde_json::Value>>(w).is_err()));
    let a = StoredValue::new(a);
    move || {
        let (a, name) = (a.get_value(), name.clone());
        if von_hand.get() { return view! { <div>
            <p class="leise">"Das hat die KI auf deinem Blatt gelesen. Verbessere es, wenn etwas nicht stimmt."</p>
            <textarea rows="4" aria-label=name prop:value=move || wert.get() on:input=move |ev| wert.set(event_target_value(&ev))></textarea>
            <button type="button" class="alt klein" on:click=move |_| wert.set(String::new())>"Lieber hier ausfüllen"</button></div> }.into_any(); }
        match a.form.clone() {
            Form::Frei => view! { <textarea class="freitext" rows=(a.punkte * 2).clamp(3, 12) aria-label=name placeholder="Deine Antwort in ganzen Sätzen …" prop:value=move || wert.get() on:input=move |ev| wert.set(event_target_value(&ev))></textarea> }.into_any(),
            Form::Rechnen { einheit, .. } => view! { <div class="rechenfeld"><input aria-label=format!("{name}: Ergebnis") placeholder="Ergebnis" autocomplete="off" prop:value=move || wert.get() on:input=move |ev| wert.set(event_target_value(&ev))/>{(!einheit.is_empty()).then(|| view! { <span>{einheit}</span> })}</div> }.into_any(),
            Form::Auswahl { optionen, mehrere, .. } => auswahl(a.art() == AufgabenArt::Wahr, optionen, mehrere, name, wert, sofort).into_any(),
            Form::Zuordnen { links, rechts, .. } => zuordnen(links, rechts, name, wert).into_any(),
            Form::Luecken { text, woerter, .. } => luecken(text, woerter, name, wert).into_any(),
            Form::Ordnen { schritte, .. } => ordnen(schritte, name, wert).into_any(),
        }
    }
}

fn auswahl(wahr: bool, optionen: Vec<String>, mehrere: bool, name: String, wert: RwSignal<String>, sofort: Option<Callback<()>>) -> impl IntoView {
    view! {
        {mehrere.then(|| view! { <p class="leise">"Mehrere Antworten sind richtig. Falsche Kreuze ziehen Punkte ab."</p> })}
        <div class="optionen" class:zwei=wahr role=if mehrere { "group" } else { "radiogroup" } aria-label=name>{optionen.into_iter().enumerate().map(|(i, o)| {
            let an = move || wert.with(|w| gewaehlt(w).contains(&i));
            view! { <button type="button" class="option" class:an=an role=if mehrere { "checkbox" } else { "radio" } aria-checked=move || an().to_string() style=format!("animation-delay:{}ms", i * 45) on:click=move |_| {
                let mut g = wert.with_untracked(|w| gewaehlt(w));
                if g.contains(&i) { g.retain(|x| *x != i) } else { if !mehrere { g.clear(); } g.push(i); g.sort_unstable(); }
                wert.set(if g.is_empty() { String::new() } else { als_text(&g) });
                if !mehrere && let Some(s) = sofort { wert.set(als_text(&[i])); s.run(()); }
            }><span class="buchstabe" class:kasten=mehrere aria-hidden="true">{if mehrere { view! { <Symbol name="haken"/> }.into_any() } else if wahr { view! { <Symbol name=if i == 0 { "haken" } else { "zu" }/> }.into_any() } else { char::from(b'A' + i as u8).to_string().into_any() }}</span><span>{o}</span></button> }
        }).collect_view()}</div>
    }
}

fn zuordnen(links: Vec<String>, rechts: Vec<String>, name: String, wert: RwSignal<String>) -> impl IntoView {
    let (n, z) = (links.len(), Ziehen::neu());
    // Beim Antippen gilt: erst die Karte, dann der Platz, oder umgekehrt.
    let (karte, platz) = (RwSignal::new(None::<usize>), RwSignal::new(None::<usize>));
    let lege = move |p: usize, k: Option<usize>| {
        let mut s = wert.with_untracked(|w| stellen(w, n));
        s[p] = k;
        wert.set(if s.iter().all(Option::is_none) { String::new() } else { als_text(&s) });
        karte.set(None);
        platz.set(None);
    };
    let texte = StoredValue::new(rechts.clone());
    view! {
        <p class="leise">"Zieh jede Karte an ihren Platz. Oder tippe erst die Karte an und dann den Platz."</p>
        <div class="paare">{links.into_iter().enumerate().map(|(i, l)| {
            let da = Memo::new(move |_| wert.with(|w| stellen(w, n)[i]));
            view! { <div class="paar"><span class="paar-links">{l.clone()}</span>
                <button type="button" class="platz" class:voll=move || da.get().is_some() class:an=move || platz.get() == Some(i) class:ueber=move || z.ueber.get() == Some(i) data-ziel=z.ziel(i)
                    aria-label=move || format!("{l}: {}", da.get().and_then(|k| texte.with_value(|t| t.get(k).cloned())).unwrap_or("noch leer".into()))
                    on:click=move |_| match (karte.get_untracked(), da.get_untracked()) { (Some(k), _) => { tick(); lege(i, Some(k)) } (None, Some(_)) => lege(i, None), _ => platz.update(|p| *p = if *p == Some(i) { None } else { Some(i) }) }>
                    {move || match da.get().and_then(|k| texte.with_value(|t| t.get(k).cloned())) { Some(t) => view! { <span>{t}</span><Symbol name="zu"/> }.into_any(), None => view! { <span class="leise">"Hierher"</span> }.into_any() }}</button></div> }
        }).collect_view()}</div>
        <div class="vorrat" role="group" aria-label=format!("{name}: Karten zum Zuordnen")>{rechts.into_iter().enumerate().map(|(k, t)| view! {
            <button type="button" class="stein" class:an=move || karte.get() == Some(k) class:zieht=move || z.aktiv.get() == Some(k) class:benutzt=move || wert.with(|w| stellen(w, n).contains(&Some(k))) aria-pressed=move || (karte.get() == Some(k)).to_string()
                on:pointerdown=move |ev| z.runter(&ev, k) on:pointermove=move |ev| z.bewegt(&ev) on:pointercancel=move |_| { z.los(); } on:pointerup=move |_| if let Some((k, Some(p))) = z.los() { lege(p, Some(k)) }
                on:click=move |_| if z.klick_gilt() { match platz.get_untracked() { Some(p) => { tick(); lege(p, Some(k)) } None => karte.update(|x| *x = if *x == Some(k) { None } else { Some(k) }) } }>
                {griff_punkte()}<span>{t}</span></button>
        }).collect_view()}</div>
    }
}

fn luecken(text: String, woerter: Vec<String>, name: String, wert: RwSignal<String>) -> impl IntoView {
    let teile: Vec<String> = text.split("[[]]").map(String::from).collect();
    let n = teile.len() - 1;
    let hier = RwSignal::new(None::<usize>);
    let setze = move |i: usize, t: String| {
        let mut l = wert.with_untracked(|w| woerter_aus(w, n));
        l[i] = t;
        wert.set(if l.iter().all(|x| x.trim().is_empty()) { String::new() } else { als_text(&l) });
    };
    let feld = move |i: usize| wert.with(|w| woerter_aus(w, n)[i].clone());
    view! {
        <p class="lueckentext abschrift">{teile.into_iter().enumerate().map(|(i, t)| view! { {t}{(i < n).then(|| view! {
            <input class="luecke" class:voll=move || !feld(i).trim().is_empty() aria-label=format!("{name}: Lücke {}", i + 1) autocomplete="off" autocapitalize="none" spellcheck="false" style=move || format!("width:{}ch", feld(i).chars().count().clamp(9, 24) + 3)
                prop:value=move || feld(i) on:focus=move |_| hier.set(Some(i)) on:input=move |ev| setze(i, event_target_value(&ev))/>
        })} }).collect_view()}</p>
        {(!woerter.is_empty()).then(|| view! { <div class="vorrat" role="group" aria-label="Wörter zum Einsetzen">{woerter.into_iter().map(|w| { let (a, b, c) = (w.clone(), w.clone(), w.clone()); view! {
            <button type="button" class="stein wort" class:benutzt=move || wert.with(|x| woerter_aus(x, n).contains(&a)) on:click=move |_| {
                let l = wert.with_untracked(|x| woerter_aus(x, n));
                // Noch einmal antippen nimmt das Wort wieder heraus.
                if let Some(i) = l.iter().position(|x| *x == b) { setze(i, String::new()); return; }
                if let Some(i) = hier.get_untracked().filter(|i| l[*i].is_empty()).or_else(|| l.iter().position(String::is_empty)) { setze(i, b.clone()); hier.set(None); }
            }>{c}</button> } }).collect_view()}</div> })}
    }
}

fn ordnen(schritte: Vec<String>, name: String, wert: RwSignal<String>) -> impl IntoView {
    let (n, z) = (schritte.len(), Ziehen::neu());
    let reihe = Memo::new(move |_| { let r: Vec<usize> = wert.with(|w| gewaehlt(w)); if r.len() == n { r } else { (0..n).collect() } });
    let schiebe = move |schritt: usize, hin: usize| {
        let mut r = reihe.get_untracked();
        let Some(von) = r.iter().position(|x| *x == schritt) else { return };
        r.remove(von);
        r.insert(hin.min(n - 1), schritt);
        wert.set(als_text(&r));
    };
    let schritte = StoredValue::new(schritte);
    view! {
        <p class="leise">"Zieh die Schritte am Griff in die richtige Reihenfolge, oder benutze die Pfeile."</p>
        <ol class="ordnen-liste" aria-label=name><For each=move || reihe.get() key=|s| *s children=move |s| {
            let hier = Memo::new(move |_| reihe.with(|r| r.iter().position(|x| *x == s).unwrap_or(0)));
            let von = move || z.aktiv.get().and_then(|a| reihe.with(|r| r.iter().position(|x| *x == a)));
            view! { <li class="schritt-zeile" class:zieht=move || z.aktiv.get() == Some(s) class:davor=move || z.ueber.get() == Some(hier.get()) && von().is_some_and(|v| v > hier.get()) class:danach=move || z.ueber.get() == Some(hier.get()) && von().is_some_and(|v| v < hier.get()) data-ziel=move || z.ziel(hier.get())
                on:pointerdown=move |ev| z.runter(&ev, s) on:pointermove=move |ev| z.bewegt(&ev) on:pointercancel=move |_| { z.los(); } on:pointerup=move |_| if let Some((s, Some(p))) = z.los() { schiebe(s, p) }>
                {griff_punkte()}<b>{move || hier.get() + 1}</b><span>{schritte.with_value(|x| x[s].clone())}</span>
                <span class="pfeile"><button type="button" class="rund" aria-label="Nach oben" disabled=move || hier.get() == 0 on:click=move |_| schiebe(s, hier.get_untracked().saturating_sub(1))><Symbol name="hoch"/></button>
                <button type="button" class="rund" aria-label="Nach unten" disabled=move || hier.get() + 1 == n on:click=move |_| schiebe(s, hier.get_untracked() + 1)><Symbol name="runter"/></button></span></li> }
        }/></ol>
    }
}

// ── Mit Lösung ────────────────────────────────────────────────────────────

fn marke(ok: bool) -> impl IntoView { view! { <span class=if ok { "marke-ok" } else { "marke-nein" } role="img" aria-label=if ok { "richtig" } else { "falsch" }><Symbol name=if ok { "haken" } else { "zu" }/></span> } }

/// Die eigene Antwort mit dem, was stimmt, und der richtigen Lösung.
#[component]
pub fn Aufgeloest(a: Aufgabe, antwort: String, teile: Vec<bool>) -> impl IntoView {
    let nichts = || view! { <p class="leise">"Du hast hier nichts geantwortet."</p> };
    let ok = |i: usize| teile.get(i).copied().unwrap_or(false);
    // Von Hand ausgefüllt: Dann gibt es nur den abgelesenen Text.
    let abgelesen = !leer(&antwort) && !matches!(a.form, Form::Frei | Form::Rechnen { .. }) && serde_json::from_str::<Vec<serde_json::Value>>(&antwort).is_err();
    if abgelesen { return view! { <p class="leise">"Deine Antwort"</p><p class="box abschrift">{antwort}</p><p class="leise">"Richtig ist"</p><p class="box abschrift loesung">{a.loesungstext()}</p> }.into_any(); }
    match a.form.clone() {
        Form::Frei => if leer(&antwort) { nichts().into_any() } else { view! { <p class="leise">"Deine Antwort"</p><p class="box abschrift">{antwort}</p> }.into_any() },
        Form::Rechnen { ergebnis, einheit } => view! {
            {if leer(&antwort) { nichts().into_any() } else { view! { <p class="ergebnis-zeile">{marke(ok(0))}<span>{format!("Dein Ergebnis: {}", a.antworttext(&antwort))}</span></p> }.into_any() }}
            {(!ok(0)).then(|| view! { <p class="box loesung">{format!("Richtig ist {ergebnis} {einheit}").trim().to_string()}</p> })}
        }.into_any(),
        Form::Auswahl { optionen, richtig, .. } => {
            let wahl = gewaehlt(&antwort);
            let wahr = a.art() == AufgabenArt::Wahr;
            view! { {wahl.is_empty().then(nichts)}<ul class="optionen fest" class:zwei=wahr>{optionen.into_iter().enumerate().map(|(i, o)| {
                let (r, w) = (richtig.contains(&i), wahl.contains(&i));
                view! { <li class="option" class:richtig=r class:falsch=w && !r class:egal=!w && !r><span class="buchstabe" aria-hidden="true">{if r { Some("haken") } else if w { Some("zu") } else { None }.map(|n| view! { <Symbol name=n/> })}</span><span>{o}{match (w, r) { (true, true) => Some("deine Wahl, richtig"), (true, false) => Some("deine Wahl, falsch"), (false, true) => Some("richtig"), _ => None }.map(|t| view! { <small>{t}</small> })}</span></li> }
            }).collect_view()}</ul> }.into_any()
        }
        Form::Zuordnen { links, rechts, richtig } => {
            let s = stellen(&antwort, links.len());
            let wort = |k: Option<usize>| k.and_then(|k| rechts.get(k).cloned());
            view! { <ul class="aufgeloest">{links.iter().enumerate().map(|(i, l)| view! { <li>{marke(ok(i))}<span><strong>{l.clone()}</strong>" → "{if ok(i) { wort(s[i]).unwrap_or_default().into_any() } else { view! { {wort(s[i]).map(|t| view! { <s>{t}</s>" " })}<span class="loesung-wort">{wort(richtig.get(i).copied())}</span> }.into_any() }}</span></li> }).collect_view()}</ul> }.into_any()
        }
        Form::Luecken { text, loesungen, .. } => {
            let n = text.matches("[[]]").count();
            let w = woerter_aus(&antwort, n);
            view! { <p class="lueckentext abschrift">{text.split("[[]]").enumerate().map(|(i, t)| view! { {t.to_string()}{(i < n).then(|| if ok(i) { view! { <span class="wort-ok">{w[i].clone()}</span> }.into_any() } else { view! { {(!w[i].trim().is_empty()).then(|| view! { <s>{w[i].clone()}</s>" " })}<span class="loesung-wort">{loesungen.get(i).and_then(|l| l.first()).cloned()}</span> }.into_any() })} }).collect_view()}</p> }.into_any()
        }
        Form::Ordnen { schritte, richtig } => {
            let mein = gewaehlt(&antwort);
            view! { {leer(&antwort).then(nichts)}<ol class="aufgeloest">{richtig.iter().enumerate().map(|(i, s)| { let stand = mein.iter().position(|x| x == s); view! { <li>{marke(stand == Some(i))}<span><strong>{format!("{}. ", i + 1)}</strong>{schritte.get(*s).cloned()}{stand.filter(|p| *p != i).map(|p| view! { <small>{format!("bei dir an Stelle {}", p + 1)}</small> })}</span></li> } }).collect_view()}</ol> }.into_any()
        }
    }
}

/// Je Gedanke ein Punkt: was in der Antwort steht und was fehlt.
#[component]
pub fn Erwartung(a: Aufgabe, erfuellt: Vec<f64>) -> impl IntoView {
    (!a.erwartung.is_empty()).then(|| view! { <p class="leise">"Das gehört in die Antwort"</p><ul class="aufgeloest">{a.erwartung.iter().enumerate().map(|(i, e)| {
        let (klasse, symbol, wort) = match erfuellt.get(i) { None => ("marke-offen", None, "nicht bewertet"), Some(x) if *x >= 1.0 => ("marke-ok", Some("haken"), "steht da"), Some(x) if *x > 0.0 => ("marke-halb", Some("minus"), "nur zum Teil"), _ => ("marke-nein", Some("zu"), "fehlt") };
        view! { <li><span class=klasse role="img" aria-label=wort>{symbol.map(|n| view! { <Symbol name=n/> })}</span><span>{e.clone()}</span></li> }
    }).collect_view()}</ul> })
}
