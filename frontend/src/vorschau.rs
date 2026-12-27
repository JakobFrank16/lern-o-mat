//! Vorschau der Nutzeransicht mit Werkzeug zum Gestalten. Nur für den Admin.
//! Im Rahmen läuft dieselbe App noch einmal (`/?vorschau=…`). Ihre Anfragen gehen an eine getrennte Kopie mit einer Testperson, siehe backend/src/vorschau.rs.
use crate::{erstellen::Regler, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

const BEREIT: &str = "lom-bereit";
const GROESSEN: &[&str] = &["Handy", "Tablet", "PC"];
const MASSE: [(f64, f64); 3] = [(390.0, 844.0), (820.0, 1180.0), (1280.0, 860.0)];

// ── Im Rahmen ─────────────────────────────────────────────────────────────

/// Ohne den Rahmen mit der Leiste gibt es keine Vorschau, sonst sähe sie aus wie die echte App.
pub fn im_rahmen() -> bool { window().parent().ok().flatten().is_some_and(|p| !js_sys::Object::is(&p, &window())) }

/// Übernimmt Entwürfe aus dem Werkzeug, noch bevor sie gespeichert sind.
pub fn hoere_zu() {
    let ich = window();
    let von_eltern = |ev: &web_sys::MessageEvent| ev.origin() == window().location().origin().unwrap_or_default() && window().parent().ok().flatten().is_some_and(|p| ev.source().is_some_and(|s| js_sys::Object::is(&s, &p)));
    std::mem::forget(window_event_listener(leptos::ev::message, move |ev| if von_eltern(&ev) && let Some(g) = ev.data().as_string().and_then(|d| serde_json::from_str::<Gestaltung>(&d).ok()) { crate::gestaltung::gestalt().set(g.geprueft()) }));
    if let (Ok(Some(p)), Ok(o)) = (ich.parent(), ich.location().origin()) { let _ = p.post_message(&BEREIT.into(), &o); }
}

// ── Auswahl ───────────────────────────────────────────────────────────────

#[component]
pub fn Auswahl() -> impl IntoView {
    let (offen, fehler, laeuft) = (RwSignal::new(None::<(String, String)>), RwSignal::new(String::new()), RwSignal::new(false));
    let oeffne = move |id: i64, name: String| {
        if laeuft.get_untracked() { return; }
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<VorschauStart>("POST", "/api/vorschau", &id).await { Ok(v) => { let _ = offen.try_set(Some((v.nr, name))); } Err(e) => { let _ = fehler.try_set(e); } }
            let _ = laeuft.try_set(false);
        });
    };
    view! {
        <div class="zettel">
            <h2>"Nutzeransicht testen"</h2>
            <p>"Wähle ein Konto. Du siehst die App dann mit seinen Freigaben und kannst das Aussehen für alle Mitschüler ändern."</p>
            <p class="leise">"Du meldest dich dabei nicht als diese Person an. Name, Chats, Antworten, Ergebnisse und Einstellungen werden nicht geladen. Du siehst eine Testperson mit Beispielen, und was du ausprobierst, ändert kein echtes Konto."</p>
            <p class="fehler" role="alert">{fehler}</p>
            {lade::<Vec<VorschauPerson>>("/api/vorschau").zeige(move |l| l.into_iter().map(|p| {
                let (id, name) = (p.id, StoredValue::new(p.name.clone()));
                let zahl = |n: u32, eins: &str, viele: &str| format!("{n} {}", if n == 1 { eins } else { viele });
                view! { <button type="button" class="zeile person" disabled=laeuft on:click=move |_| oeffne(id, name.get_value())>
                    <span><strong>{p.name}</strong><br/><span class="leise">{if id == 0 { "Ohne Gruppe und Link. ".to_string() } else if p.gruppen.is_empty() { "Keine Gruppe. ".into() } else { format!("{}. ", p.gruppen.join(", ")) }}
                        {format!("Sieht {}, {}, {}", zahl(p.zettel, "Lernzettel", "Lernzettel"), zahl(p.quiz, "Quiz", "Quizze"), zahl(p.proben, "Probearbeit", "Probearbeiten"))}</span></span>
                    <crate::glas::Symbol name="vor"/>
                </button> }
            }).collect_view())}
        </div>
        {move || offen.get().map(|(nr, name)| view! { <Studio nr name/> })}
    }
}

// ── Rahmen mit Leiste ─────────────────────────────────────────────────────

#[component]
fn Studio(nr: String, name: String) -> impl IntoView {
    let (dialog, rahmen, flaeche) = (NodeRef::<leptos::html::Dialog>::new(), NodeRef::<leptos::html::Iframe>::new(), NodeRef::<leptos::html::Div>::new());
    let (geraet, gestalten, platz) = (RwSignal::new(0usize), RwSignal::new(false), RwSignal::new((0.0, 0.0)));
    let (entwurf, gilt) = (RwSignal::new(Gestaltung::default()), RwSignal::new(None::<Gestaltung>));
    let (bereit, sicher, fehler) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(String::new()));
    spawn_local(async move { match hole::<Gestaltung>("/api/gestaltung").await { Ok(g) => { let _ = entwurf.try_set(g.clone()); let _ = gilt.try_set(Some(g)); } Err(e) => { let _ = fehler.try_set(e); } } });
    let geaendert = Memo::new(move |_| gilt.with(|g| g.as_ref().is_some_and(|g| *g != entwurf.get().geprueft())));

    let miss = move || if let Some(Some(f)) = flaeche.try_get_untracked() { platz.set((f64::from(f.client_width()), f64::from(f.client_height()))) };
    Effect::new(move |_| if let Some(d) = dialog.get() { if !d.open() { let _ = d.show_modal(); } miss(); });
    Effect::new(move |_| { gestalten.track(); request_animation_frame(miss); });
    let groesser = window_event_listener(leptos::ev::resize, move |_| miss());
    // Die App im Rahmen meldet sich, sobald sie Entwürfe annimmt.
    let post = window_event_listener(leptos::ev::message, move |ev| {
        let von_rahmen = rahmen.get_untracked().and_then(|r| r.content_window()).is_some_and(|w| ev.source().is_some_and(|s| js_sys::Object::is(&s, &w)));
        if von_rahmen && ev.data().as_string().as_deref() == Some(BEREIT) { bereit.set(false); bereit.set(true); }
    });
    Effect::new(move |_| {
        let g = entwurf.get();
        if !bereit.get() || gilt.with(Option::is_none) { return; }
        if let (Some(w), Ok(o), Ok(t)) = (rahmen.get_untracked().and_then(|r| r.content_window()), window().location().origin(), serde_json::to_string(&g)) { let _ = w.post_message(&t.into(), &o); }
    });
    let meine = nr.clone();
    on_cleanup(move || { groesser.remove(); post.remove(); spawn_local(async move { let _ = sende::<()>("DELETE", "/api/vorschau", &meine).await; }); });

    // Zweites Tippen nur, wenn sonst Änderungen verloren gehen.
    let zurueck = move || if geaendert.get_untracked() && !sicher.get_untracked() { sicher.set(true) } else { gehe("/admin") };
    let masse = Memo::new(move |_| {
        let ((b, h), (pb, ph)) = (MASSE[geraet.get().min(2)], platz.get());
        if pb < 1.0 { return (b, h, 1.0); }
        // Auf dem Handy füllt die Handy-Ansicht den ganzen Platz.
        if geraet.get() == 0 && pb <= 480.0 { return (pb, ph, 1.0); }
        let s = (pb / b).min(1.0);
        (b, if geraet.get() == 2 { (ph / s).min(h * 1.2) } else { h.min(ph / s) }, s)
    });
    let quelle = format!("/?vorschau={nr}");
    view! { <dialog class="studio" node_ref=dialog aria-label="Admin-Vorschau" on:cancel=move |ev: web_sys::Event| { ev.prevent_default(); zurueck() } on:close=move |_| gehe("/admin")>
        <header class="studio-leiste">
            <div><strong>"Admin-Vorschau – Nutzeransicht"</strong><span>{if name == "Neues Konto" { "Neues Konto ohne Freigaben · nur Testdaten".to_string() } else { format!("Freigaben wie bei {name} · nur Testdaten") }}</span></div>
            <button type="button" on:click=move |_| zurueck()>{move || if sicher.get() && geaendert.get() { "Entwurf verwerfen und zurück?" } else { "Zurück zum Admin-Bereich" }}</button>
        </header>
        <div class="studio-werkzeug">
            <Regler stellung=geraet stufen=GROESSEN name="Bildschirmgröße der Vorschau"/>
            <button type="button" class="klein" class:alt=move || !gestalten.get() aria-expanded=move || gestalten.get().to_string() on:click=move |_| gestalten.update(|g| *g = !*g)>{move || if gestalten.get() { "Fertig" } else { "Gestalten" }}</button>
        </div>
        <p class="fehler" role="alert">{fehler}</p>
        <div class="studio-mitte" class:gestaltet=gestalten>
            <div class="buehne" node_ref=flaeche>
                <div class="geraet" class:frei=move || { masse.get().2 >= 1.0 && platz.get().0 > 480.0 } style=move || { let (b, h, s) = masse.get(); format!("width:{}px;height:{}px", b * s, h * s) }>
                    <iframe node_ref=rahmen src=quelle title="Nutzeransicht" style=move || { let (b, h, s) = masse.get(); format!("width:{b}px;height:{h}px;transform:scale({s})") }></iframe>
                </div>
            </div>
            {move || gestalten.get().then(|| view! { <Gestalten entwurf gilt geaendert=geaendert.into()/> })}
        </div>
    </dialog> }
}

// ── Werkzeug zum Gestalten ────────────────────────────────────────────────

/// Verbindet einen Regler mit einem Feld des Entwurfs, in beide Richtungen.
fn feld(entwurf: RwSignal<Gestaltung>, lies: fn(&Gestaltung) -> usize, setze: fn(&mut Gestaltung, usize)) -> RwSignal<usize> {
    let s = RwSignal::new(entwurf.with_untracked(lies));
    Effect::new(move |_| { let neu = entwurf.with(lies); if s.get_untracked() != neu { s.set(neu) } });
    Effect::new(move |_| { let neu = s.get(); if entwurf.with_untracked(lies) != neu { entwurf.update(|g| setze(g, neu)) } });
    s
}

fn tausche<T>(v: &mut [T], i: usize, hoch: bool) { let j = if hoch { i.wrapping_sub(1) } else { i + 1 }; if j < v.len() { v.swap(i, j) } }

fn pfeile(name: String, i: usize, n: usize, tu: Callback<(usize, bool)>) -> impl IntoView {
    view! { <button type="button" class="rund" disabled=i == 0 aria-label=format!("{name} nach vorn") on:click=move |_| tu.run((i, true))>"↑"</button>
        <button type="button" class="rund" disabled=i + 1 == n aria-label=format!("{name} nach hinten") on:click=move |_| tu.run((i, false))>"↓"</button> }
}

/// Reihenfolge von Blöcken, ohne dass einer verloren gehen kann.
fn reihenfolge<T: Copy + PartialEq + Send + Sync + 'static>(entwurf: RwSignal<Gestaltung>, lies: fn(&Gestaltung) -> &Vec<T>, aendere: fn(&mut Gestaltung) -> &mut Vec<T>, name: fn(T) -> &'static str) -> impl IntoView {
    let l = Memo::new(move |_| entwurf.with(|g| lies(g).clone()));
    let tu = Callback::new(move |(i, hoch)| entwurf.update(|g| tausche(aendere(g), i, hoch)));
    move || { let l = l.get(); let n = l.len(); l.into_iter().enumerate().map(|(i, t)| view! { <div class="ordnen"><span>{name(t)}</span>{pfeile(name(t).into(), i, n, tu)}</div> }).collect_view() }
}

/// Beschriftungen, die nur in der früheren Ansicht vorkommen.
const NUR_FRUEHER: &[&str] = &["seite-zettel", "seite-lernen", "damit-lernen", "pfad", "pfad-start", "karten", "quiz", "proben", "ki-dazu"];

#[component]
fn Gestalten(entwurf: RwSignal<Gestaltung>, gilt: RwSignal<Option<Gestaltung>>, geaendert: Signal<bool>) -> impl IntoView {
    let (laeuft, meldung) = (RwSignal::new(false), RwSignal::new(None::<Result<(), String>>));
    Effect::new(move |_| if geaendert.get() { meldung.set(None) });
    let uebernimm = move |_| {
        laeuft.set(true);
        spawn_local(async move {
            let r = sende::<Gestaltung>("PUT", "/api/gestaltung", &entwurf.get_untracked()).await;
            let _ = meldung.try_set(Some(r.map(|g| { let _ = entwurf.try_set(g.clone()); let _ = gilt.try_set(Some(g)); })));
            let _ = laeuft.try_set(false);
        });
    };
    let regler = move |titel: &'static str, stufen: &'static [&'static str], s: RwSignal<usize>| view! { <p class="feldname">{titel}</p><Regler stellung=s stufen name=titel/> };
    let tabs = Memo::new(move |_| entwurf.with(|g| g.tabs.iter().map(|t| t.tab).collect::<Vec<_>>()));
    let schiebe = Callback::new(move |(i, hoch)| entwurf.update(|g| tausche(&mut g.tabs, i, hoch)));
    let von = move |tab: Tab, f: fn(&TabWahl) -> String| entwurf.with(|g| g.tabs.iter().find(|t| t.tab == tab).map(f).unwrap_or_default());
    let setze = move |tab: Tab, f: &dyn Fn(&mut TabWahl)| entwurf.update(|g| if let Some(t) = g.tabs.iter_mut().find(|t| t.tab == tab) { f(t) });
    let frueher = Memo::new(move |_| entwurf.with(|g| !g.nach_faechern()));
    view! { <section class="gestalten" aria-label="Aussehen ändern">
        <p class="leise">"Du siehst Änderungen sofort in der Vorschau. Für die Mitschüler gelten sie erst, wenn du sie übernimmst."</p>
        <details open=true><summary>"Farben und Größen"</summary>
            <p class="feldname">"Hauptfarbe"</p>
            <div class="farben" role="group" aria-label="Hauptfarbe">{FARBEN.iter().enumerate().map(|(i, (n, hell, _))| view! { <button type="button" aria-label=*n title=*n aria-pressed=move || (entwurf.with(|g| g.farbe) == i).to_string() style=format!("background:{hell}") on:click=move |_| entwurf.update(|g| g.farbe = i)></button> }).collect_view()}</div>
            {regler("Hintergrund", HINTERGRUND, feld(entwurf, |g| g.hintergrund, |g, x| g.hintergrund = x))}
            {regler("Abstände", ABSTAND, feld(entwurf, |g| g.abstand, |g, x| g.abstand = x))}
            {regler("Runde Ecken", ECKEN, feld(entwurf, |g| g.ecken, |g, x| g.ecken = x))}
            {regler("Aufbau der App", ANSICHT, feld(entwurf, |g| g.ansicht, |g, x| g.ansicht = x))}
            {regler("Schrift und Knöpfe", GROESSE, feld(entwurf, |g| g.groesse, |g, x| g.groesse = x))}
        </details>
        <details><summary>"Startseite und Menü"</summary>
            <label for="g-will">"Begrüßung auf der Startseite"</label>
            <textarea id="g-will" rows="2" maxlength=WILLKOMMEN_LAENGE.to_string() placeholder="Hallo {Name}, viel Erfolg beim Lernen!" prop:value=move || entwurf.with(|g| g.willkommen.clone()) on:input=move |ev| { let t = event_target_value(&ev); entwurf.update(|g| g.willkommen = t) }></textarea>
            <p class="leise">"Leer lassen für keine. {Name} wird zum Namen der Person."</p>
            <Show when=move || frueher.get() fallback=|| view! { <p class="leise">"Das Menü ist fest: Fächer, Arbeiten und Chat. Nur im Aufbau „Früher“ kannst du es ändern."</p> }>
            <p class="feldname">"Menü"</p>
            <p class="leise">"Der erste Eintrag ist die Startseite. Zettel, Chat und Profil bleiben immer sichtbar."</p>
            {move || { let l = tabs.get(); let n = l.len(); l.into_iter().enumerate().map(|(i, tab)| view! { <div class="ordnen">
                <input type="checkbox" class="schalter" role="switch" aria-label=format!("{} zeigen", tab.name()) disabled=tab.pflicht() prop:checked=move || von(tab, |t| t.da.to_string()) == "true" on:change=move |ev| { let an = event_target_checked(&ev); setze(tab, &move |t| t.da = an) }/>
                <input aria-label=format!("Name von {}", tab.name()) maxlength=TAB_LAENGE.to_string() placeholder=tab.name() prop:value=move || von(tab, |t| t.name.clone()) on:input=move |ev| { let t = event_target_value(&ev); setze(tab, &move |x| x.name = t.clone()) }/>
                {pfeile(tab.name().into(), i, n, schiebe)}
            </div> }).collect_view() }}
            </Show>
        </details>
        <details><summary>"Lernzettel und Lernseite"</summary>
            {move || frueher.get().then(|| regler("Übersicht der Lernzettel", LISTE, feld(entwurf, |g| g.liste, |g, x| g.liste = x)))}
            <p class="feldname">"Reihenfolge im Lernzettel"</p>
            {reihenfolge(entwurf, |g| &g.zettelseite, |g| &mut g.zettelseite, ZettelTeil::name)}
            {move || frueher.get().then(|| view! { <p class="feldname">"Reihenfolge beim Lernen"</p>
            {reihenfolge(entwurf, |g| &g.lernseite, |g| &mut g.lernseite, LernTeil::name)} })}
        </details>
        <details><summary>"Beschriftungen"</summary>
            <p class="leise">"Leer lassen für den üblichen Text."</p>
            {move || TEXTE.iter().filter(|t| frueher.get() || !NUR_FRUEHER.contains(&t.0)).map(|(k, ueblich, wo)| view! { <label>{*wo}<input maxlength=TEXT_LAENGE.to_string() placeholder=*ueblich prop:value=move || entwurf.with(|g| g.texte.get(*k).cloned().unwrap_or_default())
                on:input=move |ev| { let t = event_target_value(&ev); entwurf.update(|g| if t.is_empty() { g.texte.remove(*k); } else { g.texte.insert(k.to_string(), t); }) }/></label> }).collect_view()}
        </details>
        <div class="leiste">
            <button type="button" class="alt klein" disabled=move || !geaendert.get() on:click=move |_| if let Some(g) = gilt.get_untracked() { entwurf.set(g) }>"Entwurf verwerfen"</button>
            <button type="button" class="alt klein" on:click=move |_| entwurf.update(|g| *g = Gestaltung { ansicht: g.ansicht, ..Default::default() })>"Üblicher Stand"</button>
        </div>
        <div class="abschluss">
            <p role="status" class:fehler=move || matches!(meldung.get(), Some(Err(_)))>{move || match meldung.get() { Some(Err(e)) => e, Some(Ok(())) => "Übernommen ✓ Sichtbar, sobald jemand die App neu öffnet.".into(), None if geaendert.get() => "Entwurf, noch nicht übernommen.".into(), None => "So sehen es alle Mitschüler.".into() }}</p>
            <button type="button" disabled=move || laeuft.get() || !geaendert.get() on:click=uebernimm>"Für alle übernehmen"</button>
        </div>
    </section> }
}
