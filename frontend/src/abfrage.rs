//! Quiz und Karteikarten, für einen Zettel oder als Teil des Lernpfads.
use crate::netz::*;
use gemeinsam::lernpfad::FrageRef;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::{HashSet, VecDeque};

/// Sucht eine Frage in den Kapiteln eines Lernzettels.
pub fn finde(z: &Zettel, f: FrageRef) -> Option<Frage> {
    z.kapitel.iter().find(|k| k.id == f.zettel)?.inhalt.fragen.iter().find(|x| x.id == f.frage).cloned()
}

#[component]
pub fn Seite(id: i64, quiz: bool) -> impl IntoView {
    lade::<Zettel>(format!("/api/zettel/{id}")).zeige(move |z| {
        let mut fragen: Vec<_> = z.reihenfolge.iter().filter_map(|n| Some((n.zettel, finde(&z, *n)?))).collect();
        // Schwieriges bleibt vorn, der Rest wird gemischt.
        let ab = z.schwierig.len().min(fragen.len());
        mische(&mut fragen[..ab]);
        mische(&mut fragen[ab..]);
        if quiz { fragen.truncate(12); }
        let fertig = Callback::new(move |(richtig, gesamt): (u32, u32)| {
            spawn_local(async move { let _ = sende::<()>("POST", &format!("/api/zettel/{id}/quiz"), &serde_json::json!({"richtig": richtig, "gesamt": gesamt})).await; });
        });
        let zurueck = Callback::new(move |()| gehe(&format!("/lernen/{id}")));
        view! { <p class="leise">{z.kurz.titel}</p>{if quiz { view! { <Abfrage fragen wiederholen=false fertig zurueck/> }.into_any() } else { view! { <Karten fragen zurueck/> }.into_any() }} }
    })
}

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
fn FrageHilfe(frage: FrageRef, gewaehlt: Signal<Option<bool>>) -> impl IntoView {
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

/// `wiederholen`: Falsches kommt am Ende noch einmal, bis alles sitzt. Gezählt wird nur die erste Antwort.
/// `merken`: Auch die spätere richtige Antwort speichern; der Lernpfad braucht sie zum Freischalten.
/// `frueher`: Diese Fragen gehören zu alten Themen und bekommen ein Schild.
/// `stumm`: Kein eigenes Ergebnis zeigen, das macht der Aufrufer in `fertig`.
#[component]
pub fn Abfrage(fragen: Vec<(i64, Frage)>, wiederholen: bool, #[prop(optional)] merken: bool, #[prop(optional)] stumm: bool, #[prop(optional)] frueher: Vec<FrageRef>, fertig: Callback<(u32, u32)>, zurueck: Callback<()>) -> impl IntoView {
    let gesamt = fragen.len() as u32;
    let schlange = RwSignal::new(fragen.into_iter().collect::<VecDeque<_>>());
    let (richtig, erste, fehler) = (RwSignal::new(0u32), StoredValue::new(HashSet::<FrageRef>::new()), RwSignal::new(String::new()));

    let warten = StoredValue::new(VecDeque::<Antwort>::new());
    // Zwei gleiche Animationen im Wechsel: Nur ein neuer Name startet sie bei der nächsten Frage neu.
    let gerade = StoredValue::new(false);

    let werte = move |f: FrageRef, ok: bool| {
        let neu = !erste.with_value(|e| e.contains(&f));
        if !neu && !(merken && ok) { return; }
        erste.update_value(|e| { e.insert(f); });
        if ok && neu { richtig.update(|r| *r += 1); }
        // Der Reihe nach senden: Eine spätere richtige Antwort darf die falsche nicht überholen.
        warten.update_value(|w| w.push_back(Antwort { frage: f, richtig: ok, bewertung: None }));
        if warten.with_value(VecDeque::len) > 1 { return; }
        sende_alle(warten, fehler);
    };
    let weiter = move |ok: bool| {
        schlange.update(|s| if let Some(f) = s.pop_front() && !ok && wiederholen { s.push_back(f) });
        if schlange.with_untracked(VecDeque::is_empty) {
            let r = richtig.get_untracked();
            // Erst wenn alles gespeichert ist, weiß der Server Bescheid.
            spawn_local(async move {
                while warten.try_with_value(|w| !w.is_empty()) == Some(true) { gloo_timers::future::TimeoutFuture::new(50).await; }
                fertig.run((r, gesamt));
            });
        }
    };

    move || {
        let Some((z, f)) = schlange.with(|s| s.front().cloned()) else {
            if stumm { return view! { <p class="leise" role="status">"Einen Moment …"</p> }.into_any(); }
            let r = richtig.get_untracked();
            return view! { <div class="zettel">
                {(r == gesamt && gesamt > 0).then(|| view! { <Konfetti/> })}
                <h1>{if r == gesamt { "Alles gewusst!" } else { "Geschafft" }}</h1>
                <p>{format!("{r} von {gesamt} beim ersten Mal richtig.")}</p>
                {(r < gesamt).then(|| view! { <p class="leise">"Was falsch war, kommt beim nächsten Mal zuerst dran."</p> })}
                <p class="fehler">{fehler}</p>
                <button on:click=move |_| zurueck.run(())>"Fertig"</button>
            </div> }.into_any();
        };
        let r = FrageRef { zettel: z, frage: f.id };
        let stufe = ["", "leicht", "mittel", "schwer"][usize::from(f.stufe.min(3))];
        let innen = {
            let mut opt: Vec<(String, bool)> = f.falsch.iter().map(|x| (x.clone(), false)).chain([(f.antwort.clone(), true)]).collect();
            mische(&mut opt);
            let gewaehlt = RwSignal::new(None::<usize>);
            let opt = StoredValue::new(opt);
            let knoepfe = opt.get_value().into_iter().enumerate().map(|(i, (t, ok))| view! {
                <button class=move || match gewaehlt.get() { Some(_) if ok => "antwort richtig", Some(g) if g == i => "antwort falsch", _ => "antwort alt" } disabled=move || gewaehlt.get().is_some()
                    on:click=move |_| { gewaehlt.set(Some(i)); werte(r, ok); }>{t}</button>
            }).collect_view();
            view! {
                {knoepfe}
                <FrageHilfe frage=r gewaehlt=Signal::derive(move || gewaehlt.get().map(|g| opt.with_value(|o| o[g].1)))/>
                <div class="auf-kind" role="status">{move || gewaehlt.get().map(|g| {
                    let ok = opt.with_value(|o| o[g].1);
                    view! { <p><strong>{if ok { "✓ Richtig!" } else { "✗ Nicht ganz. Die richtige Antwort ist grün." }}</strong></p><button on:click=move |_| weiter(ok)>"Weiter"</button> }
                })}</div>
            }
        };
        gerade.update_value(|g| *g = !*g);
        view! { <div class=if gerade.get_value() { "zettel frage-a" } else { "zettel frage-b" }>
            <p class="leise">{format!("Noch {} · {stufe}", schlange.with_untracked(VecDeque::len))}{frueher.contains(&r).then(|| view! { " "<span class="schild">"Altes Thema"</span> })}</p>
            <h2>{f.frage.clone()}</h2>
            {innen}
            <p class="fehler">{fehler}</p>
            <button class="alt klein" on:click=move |_| zurueck.run(())>"Abbrechen"</button>
        </div> }.into_any()
    }
}

/// Schickt gemerkte Antworten der Reihe nach, damit keine die andere überholt.
fn sende_alle(warten: StoredValue<VecDeque<Antwort>>, fehler: RwSignal<String>) {
    spawn_local(async move {
        while let Some(Some(a)) = warten.try_with_value(|w| w.front().copied()) {
            let mut r = sende::<()>("POST", "/api/antwort", &a).await;
            if r.is_err() { gloo_timers::future::TimeoutFuture::new(2000).await; r = sende::<()>("POST", "/api/antwort", &a).await; }
            if r.is_err() { let _ = fehler.try_set("Eine Antwort konnte nicht gespeichert werden.".into()); }
            let _ = warten.try_update_value(|w| w.pop_front());
        }
    });
}

const NOTEN: [&str; 4] = ["Nochmal", "Schwer", "Gut", "Einfach"];

/// Karteikarten: antippen dreht um, danach wischen oder bewerten. „Nochmal“ kommt am Ende wieder.
/// `fertig`: Der Aufrufer zeigt das Ergebnis selbst, sobald alle Antworten gespeichert sind.
#[component]
pub fn Karten(fragen: Vec<(i64, Frage)>, zurueck: Callback<()>, #[prop(optional)] fertig: Option<Callback<()>>) -> impl IntoView {
    let gesamt = fragen.len();
    let schlange = RwSignal::new(fragen.into_iter().collect::<VecDeque<_>>());
    let (nr, offen, fehler) = (RwSignal::new(0u32), RwSignal::new(false), RwSignal::new(String::new()));
    let (erste, warten, gewusst) = (StoredValue::new(HashSet::<FrageRef>::new()), StoredValue::new(VecDeque::<Antwort>::new()), StoredValue::new(0usize));
    // Verschiebung der Karte: beim Ziehen folgt sie dem Finger, beim Bewerten fliegt sie hinaus.
    let (start, zug, fliegt) = (StoredValue::new(None::<i32>), RwSignal::new(0.0f64), RwSignal::new(false));
    let bewerte = move |b: u8| {
        if fliegt.get_untracked() || !offen.get_untracked() { return; }
        let Some((z, f)) = schlange.with_untracked(|s| s.front().map(|(z, f)| (*z, f.id))) else { return };
        let frage = FrageRef { zettel: z, frage: f };
        // Nur die erste Bewertung zählt, sonst wäre alles am Ende gewusst.
        if erste.try_update_value(|e| e.insert(frage)) == Some(true) {
            if b > 1 { gewusst.update_value(|g| *g += 1); }
            warten.update_value(|w| w.push_back(Antwort { frage, richtig: b > 1, bewertung: Some(b) }));
            if warten.with_value(VecDeque::len) == 1 { sende_alle(warten, fehler); }
        }
        fliegt.set(true);
        zug.set(if b == 1 { -700.0 } else { 700.0 });
        set_timeout(move || {
            if schlange.try_update(|s| if let Some(k) = s.pop_front() && b == 1 { s.push_back(k) }).is_none() { return; }
            zug.set(0.0);
            offen.set(false);
            fliegt.set(false);
            nr.update(|n| *n += 1);
        }, std::time::Duration::from_millis(260));
    };
    let los = move |x: i32| {
        let Some(von) = start.get_value() else { return };
        start.set_value(None);
        match (x - von, offen.get_untracked()) { (d, _) if d.abs() < 8 => { zug.set(0.0); offen.update(|o| *o = !*o) } (d, true) if d > 90 => bewerte(3), (d, true) if d < -90 => bewerte(1), _ => zug.set(0.0) }
    };
    let leer = Memo::new(move |_| schlange.with(VecDeque::is_empty));
    Effect::new(move |_| if leer.get() && let Some(f) = fertig {
        spawn_local(async move {
            while warten.try_with_value(|w| !w.is_empty()) == Some(true) { gloo_timers::future::TimeoutFuture::new(50).await; }
            f.run(());
        });
    });
    move || if leer.get() {
        if fertig.is_some() { return view! { <p class="leise" role="status">"Einen Moment …"</p><p class="fehler">{fehler}</p> }.into_any(); }
        let g = gewusst.get_value();
        view! { <div class="zettel">{(g == gesamt && gesamt > 0).then(|| view! { <Konfetti/> })}
            <h1>{if g == gesamt { "Alles gewusst!" } else { "Geschafft" }}</h1><p>{format!("{g} von {gesamt} beim ersten Mal gewusst.")}</p>
            {(g < gesamt).then(|| view! { <p class="leise">"Was schwerfiel, kommt beim nächsten Mal zuerst dran."</p> })}
            <p class="fehler">{fehler}</p><button on:click=move |_| zurueck.run(())>"Fertig"</button></div> }.into_any()
    } else { view! {
        <div class="balken" role="progressbar" aria-label="Fortschritt" aria-valuemin="0" aria-valuemax=gesamt aria-valuenow=move || gesamt - schlange.with(VecDeque::len)><i style=move || format!("width:{}%", 100 * (gesamt - schlange.with(VecDeque::len)) / gesamt.max(1))></i></div>
        <For each=move || [nr.get()] key=|n| *n children=move |_| {
            let (_, f) = schlange.with_untracked(|s| s.front().cloned()).unwrap_or_default();
            let stufe = ["", "leicht", "mittel", "schwer"][usize::from(f.stufe.min(3))];
            view! { <div class="karte3d lesetext" class:auf=offen class:zieht=move || zug.get() != 0.0 && !fliegt.get() role="button" tabindex="0" aria-label="Karteikarte umdrehen"
                style=move || { let z = zug.get(); format!("transform:translateX({z}px) rotate({}deg)", z / 24.0) }
                on:pointerdown=move |ev| if ev.button() == 0 && !fliegt.get_untracked() { start.set_value(Some(ev.client_x())); if let Some(e) = ev.current_target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok()) { let _ = e.set_pointer_capture(ev.pointer_id()); } }
                on:pointermove=move |ev| if let Some(v) = start.get_value() && offen.get_untracked() { zug.set(f64::from(ev.client_x() - v)) }
                on:pointerup=move |ev| los(ev.client_x()) on:pointercancel=move |_| { start.set_value(None); zug.set(0.0) }
                on:keydown=move |ev| match ev.key().as_str() { "Enter" | " " => { ev.prevent_default(); offen.update(|o| *o = !*o) } k => if let Ok(b @ 1..=4) = k.parse::<u8>() { bewerte(b) } }>
                <div class="blattseiten">
                    <div class="vorn" aria-hidden=move || offen.get().to_string()><span class="leise">{stufe}</span><p class="gross-text">{f.frage}</p><span class="leise">"Antippen zum Umdrehen"</span></div>
                    <div class="hinten" aria-hidden=move || (!offen.get()).to_string()><span class="leise">"Antwort"</span><p class="gross-text">{f.antwort}</p><span class="leise">"← nochmal · gut →"</span></div>
                </div>
            </div> }
        }/>
        <p class="fehler">{fehler}</p>
        <div class="bewertung" class:auf=offen role="group" aria-label="Wie gut wusstest du es?">
            {NOTEN.iter().enumerate().map(|(i, t)| view! { <button type="button" class=format!("glas b{}", i + 1) disabled={move || i > 0 && !offen.get()}
                on:click=move |_| if offen.get_untracked() { bewerte(i as u8 + 1) } else { offen.set(true) }>{move || if i == 0 && !offen.get() { "Antwort zeigen" } else { *t }}</button> }).collect_view()}
        </div>
    }.into_any() }
}
