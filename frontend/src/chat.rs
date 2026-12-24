//! Chat mit der KI: Gespräche und die Ansicht eines Gesprächs.
use crate::{bild, konto::Sicher, netz::*, zettel::GrafikBild};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Kleiner als bei Heftseiten, damit mehrere Bilder ins Modell passen.
const KANTE: f64 = 1400.0;

/// Beginnt ein Gespräch, auf Wunsch zu einem Lernzettel oder einer eigenen Probearbeit, und öffnet es.
pub fn beginne(zettel: Option<i64>, probe: Option<i64>, fehler: RwSignal<String>) {
    spawn_local(async move {
        match sende::<i64>("POST", "/api/chats", &NeuerChat { zettel, probe }).await { Ok(id) => gehe(&format!("/chat/{id}")), Err(e) => { let _ = fehler.try_set(e); } }
    });
}

/// Sagt ehrlich, wohin die Fragen gehen.
#[component]
fn WerAntwortet() -> impl IntoView {
    let h = lade::<KiHinweis>("/api/ki/hinweis");
    move || h.wert.get().and_then(Result::ok).map(|h| view! { <p class="leise">{match h.cloud {
        Some(c) => format!("Deine Fragen beantwortet der KI-Dienst {c}. Dein Name und deine E-Mail-Adresse gehen nicht mit. Schreib nichts Privates hinein, auch nicht über andere."),
        None => "Deine Fragen beantwortet der eigene KI-Rechner. Sie gehen an keinen anderen Dienst.".into(),
    }}</p> })
}

#[component]
pub fn Liste() -> impl IntoView {
    let (fehler, wahl) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    view! {
        <div class="zettel">
            <h1>"Frag die KI"</h1>
            <p>"Stell Fragen zu einem Thema oder schick ein Foto von einer Aufgabe. Du kannst dir auch etwas zeichnen lassen, zum Beispiel: „Zeichne eine Mindmap zu …“."</p>
            <label for="worum">"Worum geht es?"</label>
            <select id="worum" on:change=move |ev| wahl.set(event_target_value(&ev))>
                <option value="">"Etwas anderes"</option>
                {move || zettel.wert.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|z| view! { <option value=z.id.to_string()>{format!("{}: {}", z.fach, z.titel)}</option> }).collect_view()}
            </select>
            <p class="fehler" role="alert">{fehler}</p>
            <button on:click=move |_| beginne(wahl.get_untracked().parse().ok(), None, fehler)>"Neues Gespräch"</button>
            <p class="leise">"Deine Gespräche siehst nur du. Bilder werden nach 24 Stunden gelöscht. Die KI kann sich irren."</p>
            <WerAntwortet/>
        </div>
        {lade::<Vec<ChatKurz>>("/api/chats").zeige(|l| (!l.is_empty()).then(|| view! { <div class="zettel"><h2>"Deine Gespräche"</h2>
            {l.into_iter().map(|c| view! { <a class="zeile" href=format!("#/chat/{}", c.id)><span>{c.titel}<br/><span class="leise">{datum(c.am)}</span></span></a> }).collect_view()}
        </div> }))}
    }
}

/// **fett** innerhalb einer Zeile.
fn zeile(t: &str) -> impl IntoView + use<> {
    // Eine ganz *kursive* Zeile zeigen wir ohne die Sternchen.
    let t = t.strip_prefix('*').and_then(|x| x.strip_suffix('*')).filter(|x| !x.contains('*')).unwrap_or(t);
    let teile: Vec<String> = t.split("**").map(String::from).collect();
    // Ohne schließende Sternchen bleibt alles normal.
    let ganz = teile.len() % 2 == 1;
    teile.into_iter().enumerate().map(|(i, t)| if i % 2 == 1 && ganz { view! { <strong>{t}</strong> }.into_any() } else { t.into_any() }).collect_view()
}

/// Zeigt Absätze, Aufzählungen und Überschriften; HTML bleibt Text.
fn antwort_text(t: &str) -> impl IntoView + use<> {
    t.lines().map(str::trim).filter(|z| !z.is_empty() && *z != "---").map(|z| {
        if let Some(p) = z.strip_prefix("- ").or_else(|| z.strip_prefix("* ")).or_else(|| z.strip_prefix("• ")) { view! { <p class="punkt">{zeile(p)}</p> }.into_any() }
        else if z.starts_with('#') { view! { <p><strong>{z.trim_start_matches('#').trim().replace("**", "")}</strong></p> }.into_any() }
        else { view! { <p>{zeile(z)}</p> }.into_any() }
    }).collect_view()
}

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Chat>(format!("/api/chats/{id}"));
    let (text, fehler) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    let (bilder, laedt) = (RwSignal::new(Vec::<i64>::new()), RwSignal::new(0usize));
    let offen = Memo::new(move |_| g.wert.with(|w| matches!(w, Some(Ok(c)) if c.nachrichten.last().is_some_and(|n| matches!(n.stand, AntwortStand::Wartet | AntwortStand::Laeuft)))));
    let zahl = Memo::new(move |_| g.wert.with(|w| match w { Some(Ok(c)) => c.nachrichten.iter().filter(|n| !n.text.is_empty()).count(), _ => 0 }));
    let ende = NodeRef::<leptos::html::Div>::new();
    let live = RwSignal::new(String::new());
    // Mitscrollen, außer jemand liest gerade weiter oben.
    let unten = move || ende.get_untracked().is_none_or(|e| e.get_bounding_client_rect().bottom() < window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0) + 260.0);
    Effect::new(move |_| if !live.with(String::is_empty) && unten() {
        request_animation_frame(move || if let Some(Some(e)) = ende.try_get_untracked() { e.scroll_into_view_with_bool(false) });
    });
    Effect::new(move |vorher: Option<usize>| { let n = zahl.get(); if n > 0 && (vorher.unwrap_or(0) == 0 || unten()) {
        set_timeout(move || if let Some(Some(e)) = ende.try_get_untracked() { e.scroll_into_view_with_bool(false) }, std::time::Duration::from_millis(60));
    } n });
    let lebt = StoredValue::new(());
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(250).await;
            if lebt.try_get_value().is_none() { break; }
            if offen.try_get_untracked() != Some(true) { continue; }
            // Nur die laufende Antwort holen; der ganze Verlauf kommt, wenn sich ihr Stand ändert.
            let Ok(n) = hole::<Nachricht>(&format!("/api/chats/{id}/letzte")).await else { gloo_timers::future::TimeoutFuture::new(2000).await; continue };
            let alt = g.wert.try_with_untracked(|w| match w { Some(Ok(c)) => c.nachrichten.last().map(|n| (n.stand, n.text.clone())), _ => None }).flatten();
            let wartet = n.stand == AntwortStand::Wartet;
            if alt.as_ref().map(|a| a.0) != Some(n.stand) || (wartet && alt.is_some_and(|a| a.1 != n.text)) { g.neu(); }
            if n.stand == AntwortStand::Laeuft { let _ = live.try_set(n.text); } else if wartet { gloo_timers::future::TimeoutFuture::new(750).await; }
        }
    });
    let nimm = move |dateien: Vec<web_sys::File>| {
        if dateien.is_empty() { return; }
        fehler.set(String::new());
        let platz = 4usize.saturating_sub(bilder.with_untracked(Vec::len) + laedt.get_untracked());
        if dateien.len() > platz { fehler.set("Höchstens 4 Bilder auf einmal.".into()); }
        let dateien: Vec<_> = dateien.into_iter().take(platz).collect();
        laedt.update(|l| *l += dateien.len());
        spawn_local(async move {
            for f in dateien {
                let r = match bild::verkleinere(&f, KANTE).await { Ok(b) => sende_bild::<i64>(&format!("/api/chats/{id}/bild"), &b).await, Err(e) => Err(e) };
                match r { Ok(b) => { let _ = bilder.try_update(|x| x.push(b)); } Err(e) => { let _ = fehler.try_set(e); } }
                let _ = laedt.try_update(|l| *l -= 1);
            }
        });
    };
    let sendet = RwSignal::new(false);
    let kann = move || !sendet.get() && !offen.get() && laedt.get() == 0 && (!text.with(|t| t.trim().is_empty()) || !bilder.with(Vec::is_empty));
    let los = move || {
        if !untrack(kann) { return; }
        sendet.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<()>("POST", &format!("/api/chats/{id}"), &NeueNachricht { text: text.get_untracked(), bilder: bilder.get_untracked() }).await {
                Ok(()) => { let _ = live.try_set(String::new()); let _ = text.try_set(String::new()); let _ = bilder.try_set(vec![]); g.neu(); }
                Err(e) => { let _ = fehler.try_set(e); }
            }
            let _ = sendet.try_set(false);
        });
    };
    view! {
        {g.zeige(move |c| view! {
            <div class="chat">
                <p class="leise"><a href="#/chat">"Alle Gespräche"</a>{c.zettel.map(|(z, t)| view! { " · Lernzettel: " <a href=format!("#/zettel/{z}")>{t}</a> })}{c.probe.map(|(b, t)| view! { " · Probearbeit: " <a href=format!("#/probe/{b}")>{t}</a> })}</p>
                {c.nachrichten.is_empty().then(|| view! { <div class="blase ki"><p>"Hallo! Was möchtest du wissen? Du kannst auch ein Foto schicken oder dir eine Grafik wünschen."</p></div> })}
                {let letzte = c.nachrichten.last().map(|n| n.id); c.nachrichten.into_iter().map(|n| {
                    let zeichnen = n.von_ki && n.stand == AntwortStand::Fertig && n.grafik.is_none() && Some(n.id) == letzte;
                    let klasse = if n.von_ki { "blase ki" } else { "blase ich" };
                    let innen = match n.stand {
                        AntwortStand::Laeuft => view! { {move || if live.with(String::is_empty) { view! { <p class="leise" role="status">"Die KI denkt nach"<span class="denkt" aria-hidden="true"><i></i><i></i><i></i></span></p> }.into_any() } else { antwort_text(&live.get()).into_any() }} }.into_any(),
                        AntwortStand::Wartet => view! { <p class="leise" role="status">{if n.text.is_empty() { "Gleich bist du dran …".to_string() } else { format!("{} Die Antwort kommt automatisch, sobald es weitergeht.", n.text) }}</p> }.into_any(),
                        AntwortStand::Fehler => view! { <p class="fehler">{n.text}</p> }.into_any(),
                        AntwortStand::Fertig if n.von_ki => antwort_text(&n.text).into_any(),
                        AntwortStand::Fertig => view! { <p class="abschrift">{n.text}</p> }.into_any(),
                    };
                    view! { <div class=klasse>
                        {(!n.bilder.is_empty()).then(|| view! { <div class="bilder">{n.bilder.iter().map(|b| view! { <img src=format!("/api/chatbild/{b}") alt="Dein Bild"/> }).collect_view()}</div> })}
                        {innen}
                        {n.grafik.map(|g| view! { <GrafikBild g/><p class="leise">"Von der KI gezeichnet. Prüfe, ob alles stimmt."</p> })}
                        {zeichnen.then(|| view! { <button class="alt klein" on:click=move |_| { text.set("Zeichne dazu eine passende Grafik.".into()); los() }>"Als Grafik zeigen"</button> })}
                    </div> }
                }).collect_view()}
            </div>
        })}
        <Sicher text="Gespräch löschen" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/chats/{id}"), &()).await { Ok(()) => gehe("/chat"), Err(e) => fehler.set(e) } })/>
        <div node_ref=ende></div>
        <form class="schreiben glas" on:submit=move |ev| { ev.prevent_default(); los() }>
            <textarea rows="1" aria-label="Deine Frage" placeholder="Schreib deine Frage …" maxlength="4000" prop:value=text on:input=move |ev| text.set(event_target_value(&ev))
                on:keydown=move |ev| if ev.key() == "Enter" && !ev.shift_key() && !ev.is_composing() && window().match_media("(pointer:fine)").ok().flatten().is_some_and(|m| m.matches()) { ev.prevent_default(); los() }
                on:paste=move |ev: web_sys::ClipboardEvent| {
                    let Some(d) = ev.clipboard_data() else { return };
                    let v: Vec<_> = d.files().map(|l| (0..l.length()).filter_map(|i| l.get(i)).filter(|f| f.type_().starts_with("image/")).collect()).unwrap_or_default();
                    if !v.is_empty() { ev.prevent_default(); nimm(v) }
                }></textarea>
            {move || (!bilder.with(Vec::is_empty) || laedt.get() > 0).then(|| view! { <div class="bilder">
                {bilder.get().into_iter().map(|b| view! { <button type="button" class="bildweg" aria-label="Bild entfernen" on:click=move |_| bilder.update(|x| x.retain(|y| *y != b))><img src=format!("/api/chatbild/{b}") alt=""/><span aria-hidden="true">"✕"</span></button> }).collect_view()}
                {(laedt.get() > 0).then(|| view! { <span class="leise" role="status">"Bild wird geladen …"</span> })}
            </div> })}
            <p class="fehler" role="alert">{fehler}</p>
            <div class="leiste">
                <label class="knopf alt klein">"Foto"<input type="file" accept="image/*" capture="environment" on:change=move |ev| nimm(bild::dateien(&ev))/></label>
                <label class="knopf alt klein">"Bild"<input type="file" accept="image/*" multiple on:change=move |ev| nimm(bild::dateien(&ev))/></label>
                <button class="klein" disabled=move || !kann()>"Senden"</button>
            </div>
        </form>
    }
}
