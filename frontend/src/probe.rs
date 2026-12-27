//! Probearbeit wie in der Schule: Deckblatt, Prüfungsmodus mit Zeit und Übersicht, danach Bewertung mit Note.
use crate::{abfrage::Konfetti, aufgabe::{Aufgeloest, Auftrag, Eingabe, Erwartung}, bild, glas::Symbol, konto::Sicher, netz::*, stand::{Kreis, Raete, themen_ergebnis}};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::{future::Future, pin::Pin};

type Sichern = Callback<(), Pin<Box<dyn Future<Output = E<()>>>>>;

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Bearbeitung>(format!("/api/bearbeitungen/{id}"));
    // Überlebt das Neuzeichnen nach dem Einlesen.
    let gelesen = RwSignal::new(None::<Vec<String>>);
    g.zeige(move |b| if b.abgegeben { view! { <Bewertet b g/> }.into_any() } else if b.begonnen { view! { <Schreiben b g gelesen/> }.into_any() } else { view! { <Deckblatt b g gelesen/> }.into_any() })
}

fn stufe_text(b: &Bearbeitung) -> &'static str { if b.stufe > 0 { STUFEN[usize::from(b.stufe.min(3))] } else if b.schwer { "Schwer" } else { "Leicht bis schwer" } }
fn punkte_von(b: &Bearbeitung) -> u32 { b.aufgaben.iter().map(|a| a.punkte).sum() }

// ── Deckblatt ─────────────────────────────────────────────────────────────

#[component]
fn Deckblatt(b: Bearbeitung, g: Geladen<Bearbeitung>, gelesen: RwSignal<Option<Vec<String>>>) -> impl IntoView {
    let (id, zettel) = (b.id, b.zettel);
    let (fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(false));
    let los = move |mit_zeit: bool| { laeuft.set(true); spawn_local(async move { match sende::<Bearbeitung>("POST", &format!("/api/bearbeitungen/{id}/beginnen"), &mit_zeit).await { Ok(b) => { let _ = g.wert.try_set(Some(Ok(b))); window().scroll_to_with_x_and_y(0.0, 0.0); } Err(e) => { let _ = fehler.try_set(e); let _ = laeuft.try_set(false); } } }) };
    let sichern: Sichern = Callback::new(|()| Box::pin(async { Ok(()) }) as Pin<Box<dyn Future<Output = E<()>>>>);
    view! { <div class="deckblatt">
        <p class="deck-fach">{format!("{} · Klasse {}", b.fach, b.klasse)}</p>
        <h1><small>"Probearbeit"</small>{b.thema.clone()}</h1>
        {(b.themen.len() > 1 || b.themen.first().is_some_and(|t| *t != b.thema)).then(|| view! { <p><strong>"Themen: "</strong>{b.themen.join(", ")}</p> })}
        <dl class="angaben">
            <div><dt><Symbol name="uhr"/>"Zeit"</dt><dd>{format!("{} Minuten", b.minuten)}</dd></div>
            <div><dt><Symbol name="aufgaben"/>"Aufgaben"</dt><dd>{gruppen(&b.aufgaben).len()}</dd></div>
            <div><dt><Symbol name="pokal"/>"Punkte"</dt><dd>{punkte_von(&b)}</dd></div>
            <div><dt><Symbol name="kurve"/>"Schwierigkeit"</dt><dd>{stufe_text(&b)}</dd></div>
        </dl>
        <ul class="deck-regeln">
            <li>"Leg alles weg, was du in der Schule auch nicht benutzen darfst."</li>
            <li>"Schreib in ganzen Sätzen. Für jeden richtigen Gedanken gibt es einen Punkt."</li>
            <li>"Du kannst zwischen den Aufgaben springen und bis zur Abgabe alles ändern."</li>
            <li>"Die Lösungen siehst du erst nach der Abgabe."</li>
        </ul>
        <p class="fehler" role="alert">{fehler}</p>
        <button type="button" class="haupt" disabled=laeuft on:click=move |_| los(true)>{format!("Starten, {} Minuten", b.minuten)}</button>
        <button type="button" class="alt" disabled=laeuft on:click=move |_| los(false)>"Ohne Zeit schreiben"</button>
        <MitDerHand id g gelesen sichern/>
        <a class="knopf alt" href=format!("#/lernen/{zettel}")>"Später"</a>
    </div> }
}

/// So viele Seiten nimmt der Server je Arbeit an.
const SEITEN: u32 = 20;

/// PDF zum Ausfüllen und der Rückweg: ausgefüllte Seiten hochladen, die KI liest sie ab. `sichern` speichert vorher Getipptes.
#[component]
fn MitDerHand(id: i64, g: Geladen<Bearbeitung>, gelesen: RwSignal<Option<Vec<String>>>, sichern: Sichern) -> impl IntoView {
    let (stand, fehler, laedt) = (RwSignal::new(Abschrift::default()), RwSignal::new(String::new()), RwSignal::new(None::<String>));
    let pfad = move || format!("/api/bearbeitungen/{id}/abschrift");
    let verfolge = move || spawn_local(async move { loop {
        if let Ok(a) = hole::<Abschrift>(&pfad()).await {
            let (fertig, leer, probleme) = (a.fertig == a.gesamt, a.gesamt == 0, a.fehler.clone());
            if stand.try_set(a).is_some() || leer { return; }
            if fertig {
                let r = match sichern.run(()).await { Ok(()) => sende::<Bearbeitung>("POST", &format!("{}/uebernehmen", pfad()), &()).await, Err(e) => Err(e) };
                match r { Ok(b) => { let _ = gelesen.try_set(Some(probleme)); let _ = g.wert.try_set(Some(Ok(b))); } Err(e) => { let _ = fehler.try_set(e); } }
                return;
            }
        }
        gloo_timers::future::TimeoutFuture::new(2500).await;
        if stand.try_get_untracked().is_none() { return; }
    } });
    verfolge();
    let lade_hoch = move |ev: web_sys::Event| {
        let dateien = bild::dateien(&ev);
        if dateien.is_empty() || laedt.with_untracked(Option::is_some) { return; }
        fehler.set(String::new());
        gelesen.set(None);
        laedt.set(Some("Seiten werden vorbereitet …".into()));
        spawn_local(async move {
            let mut n = 0;
            'alle: for f in dateien {
                let seiten = match bild::seiten(&f, SEITEN).await { Ok(s) => s, Err(e) => { let _ = fehler.try_set(e); continue; } };
                for s in seiten {
                    n += 1;
                    let _ = laedt.try_set(Some(format!("Seite {n} wird hochgeladen …")));
                    if let Err(e) = sende_bild::<()>(&pfad(), &s).await { let _ = fehler.try_set(e); break 'alle; }
                }
            }
            if laedt.try_set(None).is_none() { verfolge(); }
        });
    };
    let abbrechen = move |()| spawn_local(async move { match sende::<()>("DELETE", &pfad(), &()).await { Ok(()) => stand.set(Abschrift::default()), Err(e) => fehler.set(e) } });
    // Wird gerade gelesen, soll man das sehen.
    let offen = move || stand.with(|s| s.gesamt > 0) || gelesen.with(Option::is_some) || laedt.with(Option::is_some);
    let liest = Memo::new(move |_| stand.with(|s| s.gesamt > 0));
    view! { <details class="mit-der-hand" open=offen><summary>"Lieber mit der Hand schreiben?"</summary>
        <p class="leise">"Lade die Arbeit als PDF herunter und öffne sie zum Beispiel in GoodNotes oder OneNote. Fülle sie aus und lade die Seiten hier wieder hoch, als PDF oder als Fotos."</p>
        <a class="knopf alt" href=adresse(&format!("/api/bearbeitungen/{id}/pdf")) download="">"Als PDF herunterladen"</a>
        <Show when=move || !liest.get() && laedt.with(Option::is_none)><label class="knopf alt">"Ausgefüllte Seiten einlesen"<input type="file" accept="image/*,application/pdf" multiple on:change=lade_hoch/></label></Show>
        {move || laedt.get().map(|t| view! { <p role="status">{t}</p> })}
        <Show when=move || liest.get()>
            <p class="warnung" role="status">{move || stand.with(|s| format!("Die KI liest deine Schrift: {} von {} Seiten.{}", s.fertig, s.gesamt, if s.meldung.is_empty() { String::new() } else { format!(" {} Es geht weiter, sobald er an ist.", s.meldung) }))}</p>
            <p class="leise">"Du kannst die App schließen. Der Text steht danach in den Feldern."</p>
            <Sicher text="Einlesen abbrechen" klasse="alt klein weg" tu=abbrechen/>
        </Show>
        {move || gelesen.get().map(|f| view! {
            <p class="warnung" role="status">"Eingelesen ✓ Prüfe die Antworten und verbessere, was falsch gelesen wurde. Gib dann ab: Du bekommst Punkte, eine Note und Tipps."</p>
            {f.into_iter().map(|f| view! { <p class="fehler">{f}</p> }).collect_view()}
        })}
        <p class="fehler" role="alert">{fehler}</p>
        <p class="leise">{move || if stand.with(|s| s.cloud) { "Deine Fotos liest der KI-Dienst, den der Admin eingerichtet hat. Hier werden sie danach gelöscht." } else { "Deine Fotos liest nur der KI-Rechner des Admins, kein Dienst im Internet. Danach werden sie gelöscht." }}</p>
    </details> }
}

// ── Prüfungsmodus ─────────────────────────────────────────────────────────

/// Fenster über der Arbeit.
#[component]
pub fn Fenster(auf: RwSignal<bool>, #[prop(into)] titel: String, children: ChildrenFn) -> impl IntoView {
    let (blatt, name) = (NodeRef::<leptos::html::Dialog>::new(), titel.clone());
    Effect::new(move |_| { let (Some(b), da) = (blatt.get(), auf.get()) else { return }; if da && !b.open() { let _ = b.show_modal(); } else if !da && b.open() { b.close(); } });
    view! { <dialog class="blatt glas pruefungs-fenster" node_ref=blatt aria-label=name on:close=move |_| auf.set(false) on:click=move |ev| if ev.target() == blatt.get_untracked().map(wasm_bindgen::JsCast::unchecked_into) { auf.set(false) }>
        <div class="blatt-innen"><div class="blatt-kopf"><h2>{titel}</h2><button type="button" class="rund" aria-label="Schließen" on:click=move |_| auf.set(false)><Symbol name="zu"/></button></div>{move || auf.get().then(|| children())}</div></dialog> }
}

/// „42:07“
fn uhr_text(s: i64) -> String { let s = s.max(0); format!("{}:{:02}", s / 60, s % 60) }

#[component]
fn Schreiben(b: Bearbeitung, g: Geladen<Bearbeitung>, gelesen: RwSignal<Option<Vec<String>>>) -> impl IntoView {
    let id = b.id;
    let felder: Vec<RwSignal<String>> = b.antworten.iter().map(|a| RwSignal::new(a.clone())).collect();
    let felder = StoredValue::new(felder);
    let markiert = RwSignal::new(b.markiert.clone());
    let (nr, meldung) = (StoredValue::new(0u32), RwSignal::new(String::new()));
    let stand = move || Zwischenstand { antworten: felder.with_value(|f| f.iter().map(|x| x.get_untracked()).collect()), markiert: markiert.get_untracked() };
    let speichere = move || async move { if felder.is_disposed() { return Ok(()); } sende::<()>("PUT", &format!("/api/bearbeitungen/{id}/antworten"), &stand()).await };
    // Kurz nach der letzten Änderung speichern. Ohne Netz immer wieder, bis es klappt.
    let geaendert = move || {
        nr.update_value(|s| *s += 1);
        let ich = nr.get_value();
        spawn_local(async move {
            let mut warte = 800;
            loop {
                gloo_timers::future::TimeoutFuture::new(warte).await;
                if nr.try_get_value() != Some(ich) { return; }
                match speichere().await { Ok(()) => { let _ = meldung.try_set("Gespeichert ✓".into()); return; } Err(e) => { let _ = meldung.try_set(format!("Noch nicht gespeichert: {e}")); } }
                warte = 5000;
            }
        });
    };
    let erst = StoredValue::new(true);
    Effect::new(move |_| {
        felder.with_value(|f| f.iter().for_each(|x| x.track()));
        markiert.track();
        if erst.get_value() { erst.set_value(false); } else { geaendert(); }
    });
    let (uebersicht, zeit_um, gibt_ab) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(false));
    let abgeben = move || {
        if gibt_ab.get_untracked() { return; }
        gibt_ab.set(true);
        spawn_local(async move {
            nr.update_value(|s| *s += 1);
            let r = match speichere().await { Ok(()) => sende::<Bearbeitung>("POST", &format!("/api/bearbeitungen/{id}/abgeben"), &()).await, Err(e) => Err(e) };
            match r { Ok(b) => { uebersicht.set(false); zeit_um.set(false); let _ = g.wert.try_set(Some(Ok(b))); window().scroll_to_with_x_and_y(0.0, 0.0); } Err(e) => { let _ = meldung.try_set(format!("Nicht abgegeben: {e}")); let _ = gibt_ab.try_set(false); } }
        });
    };
    let sichern: Sichern = Callback::new(move |()| { nr.update_value(|s| *s += 1); Box::pin(speichere()) as Pin<Box<dyn Future<Output = E<()>>>> });

    // Die Uhr rechnet mit der Zeit des Geräts ab jetzt, damit sie auch im Hintergrund richtig weiterläuft.
    let ende = b.rest.map(|r| js_sys::Date::now() + r as f64 * 1000.0);
    let ohne_zeit = RwSignal::new(ende.is_none());
    let rest = RwSignal::new(b.rest.unwrap_or(0));
    if let Some(ende) = ende { spawn_local(async move { loop {
        if ohne_zeit.try_get_untracked() != Some(false) { return; }
        let s = ((ende - js_sys::Date::now()) / 1000.0).ceil() as i64;
        let _ = rest.try_set(s);
        if s <= 0 { let _ = uebersicht.try_set(false); let _ = zeit_um.try_set(true); return; }
        gloo_timers::future::TimeoutFuture::new(500).await;
    } }); }
    let weiter_ohne = move |_| spawn_local(async move { match sende::<Bearbeitung>("POST", &format!("/api/bearbeitungen/{id}/beginnen"), &false).await { Ok(_) => { let _ = ohne_zeit.try_set(true); let _ = zeit_um.try_set(false); } Err(e) => { let _ = meldung.try_set(e); } } });

    let bereiche = gruppen(&b.aufgaben);
    let zahl = bereiche.len();
    let bereiche = StoredValue::new(bereiche);
    let aufgaben = StoredValue::new(b.aufgaben.clone());
    // 0 leer, 1 angefangen, 2 bearbeitet
    let lage = move |n: usize| { let r = bereiche.with_value(|b| b[n].clone()); let l = r.len(); let fertig = felder.with_value(|f| aufgaben.with_value(|a| r.clone().filter(|i| f[*i].with(|w| !unfertig(&a[*i], w))).count())); let da = felder.with_value(|f| r.clone().any(|i| f[i].with(|w| !leer(w)))); if fertig == l { 2u8 } else { u8::from(da) } };
    let fertige = Memo::new(move |_| (0..zahl).filter(|n| lage(*n) == 2).count());
    let gemerkt = move |n: usize| markiert.with(|m| bereiche.with_value(|b| b[n].clone()).any(|i| m.contains(&i)));
    let springe = move |n: usize| { uebersicht.set(false); if let Some(e) = document().get_element_by_id(&format!("aufgabe-{n}")) { e.scroll_into_view(); } };
    let nummern_text = nummern(&b.aufgaben);
    let titel = b.thema.clone();
    let moeglich = punkte_von(&b);
    let hinweis = StoredValue::new(titel.clone());
    let offene = move || (0..zahl).filter(|n| lage(*n) < 2).map(|n| (n + 1).to_string()).collect::<Vec<_>>();
    view! { <div class="assistent pruefung">
        <div class="assistent-kopf">
            <button type="button" class="glas rund" aria-label="Unterbrechen. Deine Antworten bleiben gespeichert." on:click=move |_| gehe("/arbeiten")><Symbol name="zurueck"/></button>
            {move || if ohne_zeit.get() { view! { <span class="uhr ohne">"Ohne Zeit"</span> }.into_any() } else { view! { <span class="uhr" class:knapp=move || rest.get() < 300 role="timer" aria-label=move || format!("Noch {} Minuten", rest.get().max(0) / 60)><Symbol name="uhr"/>{move || uhr_text(rest.get())}</span> }.into_any() }}
            <button type="button" class="glas uebersicht-knopf" on:click=move |_| uebersicht.set(true)>"Übersicht"</button>
        </div>
        <nav class="aufgaben-leiste" aria-label="Aufgaben">{(0..zahl).map(|n| view! { <button type="button" class:fertig=move || lage(n) == 2 class:angefangen=move || lage(n) == 1 class:gemerkt=move || gemerkt(n) on:click=move |_| springe(n) aria-label=move || format!("Aufgabe {}, {}{}", n + 1, ["offen", "angefangen", "bearbeitet"][usize::from(lage(n))], if gemerkt(n) { ", gemerkt" } else { "" })>{n + 1}</button> }).collect_view()}</nav>
        <div class="assistent-mitte"><div>
            <header class="pruefung-kopf"><h1>{titel}</h1><p class="leise">{format!("{} · Klasse {} · {zahl} Aufgaben · {moeglich} Punkte · Bearbeitungszeit {} Minuten", b.fach, b.klasse, b.minuten)}</p></header>
            {bereiche.get_value().into_iter().enumerate().map(|(n, r)| {
                let teile: Vec<_> = r.clone().map(|i| aufgaben.with_value(|a| a[i].clone())).collect();
                let punkte: u32 = teile.iter().map(|a| a.punkte).sum();
                let (mehrere, kopf, material) = (teile.len() > 1, teile[0].titel.clone(), teile[0].material.clone());
                let erste = r.start;
                let namen: Vec<String> = r.clone().map(|i| nummern_text[i].clone()).collect();
                view! { <section class="pruefungsblatt" id=format!("aufgabe-{n}") aria-label=format!("Aufgabe {}", n + 1)>
                    <header><h2><small>{format!("Aufgabe {}", n + 1)}</small>{kopf}</h2><span class="punkte-schild">{format!("{punkte} P.")}</span>
                        <button type="button" class="rund merken" class:an=move || gemerkt(n) aria-pressed=move || gemerkt(n).to_string() aria-label="Zum Wiederkommen merken" on:click=move |_| { let da = gemerkt(n); let r = bereiche.with_value(|b| b[n].clone()); markiert.update(|m| { m.retain(|i| !r.contains(i)); if !da { m.push(erste); m.sort_unstable(); } }) }><Symbol name="zeichen"/></button></header>
                    {(!material.is_empty()).then(|| view! { <div class="material abschrift">{material}</div> })}
                    {teile.into_iter().zip(r).zip(namen).enumerate().map(|(t, ((mut a, i), name))| { a.material.clear(); let wert = felder.with_value(|f| f[i]); view! { <div class="teilaufgabe">
                        {mehrere.then(|| view! { <p class="teil-kopf"><b>{format!("{})", char::from(b'a' + t as u8))}</b><span class="leise">{format!("{} P.", a.punkte)}</span></p> })}
                        <Auftrag a=a.clone()/><Eingabe a name=format!("Aufgabe {name}") wert/></div> } }).collect_view()}
                </section> }
            }).collect_view()}
            <MitDerHand id g gelesen sichern/>
        </div></div>
        <div class="assistent-fuss pruefung-fuss">
            <div><strong>{move || format!("{} von {zahl} bearbeitet", fertige.get())}</strong><small role="status">{move || meldung.with(|m| if m.is_empty() { "Wird automatisch gespeichert".to_string() } else { m.clone() })}</small></div>
            <button type="button" class="haupt" on:click=move |_| uebersicht.set(true)>"Abgeben"</button>
        </div>
        <Fenster auf=uebersicht titel="Übersicht">
            <p class="leise">{hinweis.get_value()}</p>
            <div class="uebersicht">{(0..zahl).map(|n| { let k = aufgaben.with_value(|a| bereiche.with_value(|b| { let r = b[n].clone(); (a[r.start].titel.clone(), a[r].iter().map(|x| x.punkte).sum::<u32>()) })); view! { <button type="button" class="uebersicht-zeile" on:click=move |_| springe(n)>
                <b class:fertig=move || lage(n) == 2 class:angefangen=move || lage(n) == 1>{n + 1}</b><span>{if k.0.is_empty() { format!("Aufgabe {}", n + 1) } else { k.0 }}<small>{move || ["Noch offen", "Angefangen", "Bearbeitet"][usize::from(lage(n))]}{move || gemerkt(n).then_some(" · gemerkt")}</small></span><span class="leise">{format!("{} P.", k.1)}</span></button> } }).collect_view()}</div>
            {move || { let o = offene(); (!o.is_empty()).then(|| view! { <p class="warnung">{if o.len() == 1 { format!("Aufgabe {} ist noch nicht fertig.", o[0]) } else { format!("Noch nicht fertig: Aufgabe {}.", o.join(", ")) }}</p> }) }}
            <p class="fehler" role="alert">{move || meldung.with(|m| if m.starts_with("Nicht") { m.clone() } else { String::new() })}</p>
            <Sicher text="Arbeit abgeben" frage="Wirklich abgeben? Danach kannst du nichts mehr ändern." klasse="haupt" tu=move |()| abgeben()/>
        </Fenster>
        <Fenster auf=zeit_um titel="Die Zeit ist um">
            <p>"In der Schule würdest du jetzt abgeben. Zum Üben darfst du auch noch zu Ende schreiben. Deine Antworten sind alle da."</p>
            <button type="button" class="haupt" disabled=gibt_ab on:click=move |_| abgeben()>"Jetzt abgeben"</button>
            <button type="button" class="alt" disabled=gibt_ab on:click=weiter_ohne>"Noch zu Ende schreiben"</button>
            <p class="fehler" role="alert">{move || meldung.with(|m| if m.starts_with("Nicht") { m.clone() } else { String::new() })}</p>
        </Fenster>
    </div> }
}

// ── Bewertung ─────────────────────────────────────────────────────────────

#[component]
fn Bewertet(b: Bearbeitung, g: Geladen<Bearbeitung>) -> impl IntoView {
    let (id, zettel) = (b.id, b.zettel);
    let moeglich = punkte_von(&b);
    let punkte = RwSignal::new(b.punkte.clone());
    let (fehler, geaendert) = (RwSignal::new(String::new()), RwSignal::new(false));
    let hat = b.punkte.iter().flatten().sum::<f64>();
    let alle_da = b.punkte.iter().all(Option::is_some);
    let anteil = prozent(hat, f64::from(moeglich));
    let speichern = move |_| spawn_local(async move { match sende::<Bearbeitung>("PUT", &format!("/api/bearbeitungen/{id}/punkte"), &punkte.get_untracked()).await { Ok(b) => { g.wert.set(Some(Ok(b))); window().scroll_to_with_x_and_y(0.0, 0.0); } Err(e) => fehler.set(e) } });
    let bewerten = move |_| spawn_local(async move { match sende::<Bearbeitung>("POST", &format!("/api/bearbeitungen/{id}/korrektur"), &()).await { Ok(b) => g.wert.set(Some(Ok(b))), Err(e) => fehler.set(e) } });
    if b.korrektur == Korrektur::Wartet {
        // Erst neu zeichnen, wenn die Rückmeldung da ist, sonst wären Eingaben weg.
        spawn_local(async move { loop {
            gloo_timers::future::TimeoutFuture::new(1500).await;
            match geaendert.try_get_untracked() { None => return, Some(true) => continue, Some(false) => () }
            if let Ok(b) = hole::<Bearbeitung>(&format!("/api/bearbeitungen/{id}")).await && b.korrektur != Korrektur::Wartet { let _ = g.wert.try_set(Some(Ok(b))); return; }
        } });
    }
    let stand = match b.korrektur {
        Korrektur::Wartet if alle_da => ().into_any(),
        Korrektur::Wartet => view! { <p class="warnung" role="status">"Die KI liest gerade deine freien Antworten. Gleich siehst du hier deine Punkte und die Note. Dauert es dir zu lange, vergleiche selbst mit der Lösung und trage deine Punkte ein."</p> }.into_any(),
        Korrektur::Fertig => view! { <p class="leise">"Die KI hat freie Antworten bewertet und kann sich irren. Vergleiche mit der Lösung und ändere die Punkte, wenn etwas nicht stimmt."</p> }.into_any(),
        k => (!alle_da).then(|| view! { <div class="zettel">
            {(k == Korrektur::Fehler).then(|| view! { <p>"Die Bewertung hat nicht geklappt."</p> })}
            <p>"Deine freien Antworten sind noch nicht bewertet. Vergleiche sie selbst mit der Lösung und trage Punkte ein, oder:"</p>
            <button class="alt" on:click=bewerten>"Von der KI bewerten lassen"</button></div> }).into_any(),
    };
    let themen = auswertung(&b.aufgaben, &b.punkte, &b.thema).into_iter().map(|(thema, punkte, moeglich)| ThemaErgebnis { kapitel: 0, zettel, thema, punkte, moeglich }).collect::<Vec<_>>();
    let (feedback, antworten, namen) = (b.feedback.clone(), b.antworten.clone(), nummern(&b.aufgaben));
    let fertig = alle_da;
    view! { <div class="lernraum bewertet">
        {(fertig && anteil >= 77).then(|| view! { <Konfetti/> })}
        <p class="leise">{format!("{} · Klasse {} · Probearbeit", b.fach, b.klasse)}</p>
        <h1>{b.thema.clone()}</h1>
        {fertig.then(|| view! { <div class="zettel ende-zahlen"><Kreis prozent=anteil unten=format!("{} von {moeglich} Punkten", punkte_text(hat))/>
            <div class="note"><small>"Deine Note"</small><b class:lang=b.note.as_ref().is_some_and(|n| n.chars().count() > 3)>{b.note.clone().unwrap_or_else(|| "–".into())}</b>
                {b.dauer.map(|d| view! { <small>{if d == 1 { "1 Minute gebraucht".to_string() } else if d < 600 { format!("{d} Minuten gebraucht") } else { "Über mehrere Stunden geschrieben".into() }}</small> })}</div></div>
            <p class="leise">"Gerechnet mit deinem Notenschlüssel. "<a href="#/profil">"Ändern"</a>". Deine Lehrkraft kann anders bewerten."</p> })}
        {stand}
        <p class="fehler" role="alert">{fehler}</p>
        {(themen.len() > 1 && fertig).then(|| view! { <div class="zettel"><h2>"Nach Themen"</h2>{themen_ergebnis(&themen)}</div> })}
        {fertig.then(|| view! { <Raete rat=b.rat.clone() titel="Das solltest du noch lernen"/> })}
        <h2>"Deine Arbeit"</h2>
        {gruppen(&b.aufgaben).into_iter().enumerate().map(|(n, r)| {
            let teile = &b.aufgaben[r.clone()];
            let (moeglich, hat): (u32, Option<f64>) = (teile.iter().map(|a| a.punkte).sum(), b.punkte[r.clone()].iter().copied().sum());
            let mehrere = teile.len() > 1;
            view! { <section class="pruefungsblatt"><header><h2><small>{format!("Aufgabe {}", n + 1)}</small>{teile[0].titel.clone()}</h2><span class="punkte-schild" class:voll=hat.is_some_and(|h| h >= f64::from(moeglich))>{match hat { Some(h) => format!("{} / {moeglich} P.", punkte_text(h)), None => format!("{moeglich} P.") }}</span></header>
                {(!teile[0].material.is_empty()).then(|| view! { <div class="material abschrift">{teile[0].material.clone()}</div> })}
                {teile.iter().cloned().zip(r).enumerate().map(|(t, (mut a, i))| {
                    a.material.clear();
                    let f = feedback.get(i).cloned().unwrap_or_default();
                    let (frei, max, name) = (a.form == Form::Frei, a.punkte, namen[i].clone());
                    let jetzt = b.punkte.get(i).copied().flatten();
                    view! { <div class="teilaufgabe">
                        <p class="teil-kopf"><b>{if mehrere { format!("{})", char::from(b'a' + t as u8)) } else { String::new() }}</b><span class="leise">{match jetzt { Some(p) => format!("{} von {max} P.", punkte_text(p)), None => format!("{max} P., noch nicht bewertet") }}</span></p>
                        <Auftrag a=a.clone()/>
                        <Aufgeloest a=a.clone() antwort=antworten.get(i).cloned().unwrap_or_default() teile=f.teile.clone()/>
                        {(!f.gut.is_empty()).then(|| view! { <p class="lob"><Symbol name="haken"/><span>{f.gut.clone()}</span></p> })}
                        {(!f.fehlt.is_empty()).then(|| view! { <p class="luecke-text"><Symbol name="kurve"/><span>{f.fehlt.clone()}</span></p> })}
                        {(!f.tipp.is_empty()).then(|| view! { <p class="leise">{format!("Tipp: {}", f.tipp)}</p> })}
                        {frei.then(|| view! { <Erwartung a=a.clone() erfuellt=f.erfuellt.clone()/> })}
                        {(!a.loesung.is_empty()).then(|| view! { <div class="box loesung"><strong>{if frei { "Musterlösung" } else { "Darum" }}</strong><p class="abschrift">{a.loesung.clone()}</p></div> })}
                        <crate::melden::Melden ort=MeldeOrt::Probe { bearbeitung: id, stelle: i }/>
                        <label class="punkte-feld"><span>"Deine Punkte"</span><input type="number" inputmode="decimal" min="0" max=max step="0.5" aria-label=format!("Punkte für Aufgabe {name}") prop:value=punkte.with_untracked(|p| p.get(i).copied().flatten().map(|p| p.to_string()).unwrap_or_default())
                            on:input=move |ev| { geaendert.set(true); punkte.update(|p| if let Some(p) = p.get_mut(i) { *p = event_target_value(&ev).replace(',', ".").parse().ok() }) }/><span class="leise">{format!("von {max}")}</span></label>
                    </div> }
                }).collect_view()}
            </section> }
        }).collect_view()}
        <Show when=move || geaendert.get()><div class="klebt"><button type="button" class="haupt" on:click=speichern>"Punkte speichern"</button></div></Show>
        <button class="alt" on:click=move |_| crate::chat::beginne(None, Some(id), fehler)>"Besprich die Arbeit mit der KI"</button>
        <a class="knopf alt" href="#/arbeiten">"Alle Probearbeiten"</a>
        <a class="knopf alt" href=format!("#/lernen/{zettel}")>"Zurück zum Lernen"</a>
    </div> }
}
