//! Schreibtrainer: ein Baustein, ein kurzer Text, dann nachsehen, was schon drinsteht.
use crate::{glas::Symbol, konto::Sicher, netz::*};
use gemeinsam::schreiben::{self, BAUSTEINE, Baustein, SchreibText, TEXT_LAENGE, THEMA_LAENGE, TextNeu};
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn Uebersicht() -> impl IntoView {
    view! { <h1>"Schreiben"</h1><p class="leise">"Übe einen Teil nach dem anderen. Du siehst, was hineingehört, schreibst selbst und prüfst dann."</p>
        {lade::<Vec<SchreibText>>("/api/texte").zeige(|l| (!l.is_empty()).then(|| view! { <div class="zettel"><h2>"Deine Texte"</h2>
            {l.into_iter().filter_map(|t| schreiben::baustein(&t.baustein).map(|b| view! { <a class="zeile" href=format!("#/schreiben/{}/{}", b.kuerzel, t.id)><span class="breit"><strong>{if t.thema.is_empty() { b.name.to_string() } else { t.thema.clone() }}</strong><br/><span class="leise">{format!("{} · {}", b.name, datum(t.am))}</span></span>
                {t.stellen.map(|s| view! { <span class="schild">{format!("{} von {}", s.iter().flatten().count(), s.len())}</span> })}</a> })).collect_view()}</div> }))}
        {BAUSTEINE.chunk_by(|a, b| a.gruppe == b.gruppe).map(|g| view! { <div class="zettel"><h2>{g[0].gruppe}</h2>{g.iter().map(|b| view! { <a class="zeile" href=format!("#/schreiben/{}", b.kuerzel)><span><strong>{b.name}</strong><br/><span class="leise">{b.merkmale.iter().map(|m| m.name).collect::<Vec<_>>().join(" · ")}</span></span><Symbol name="vor"/></a> }).collect_view()}</div> }).collect_view()}
        <p class="leise">"Deine Texte siehst nur du."</p>
    }
}

#[component]
pub fn Ueben(kuerzel: String, id: i64) -> impl IntoView {
    let Some(b) = schreiben::baustein(&kuerzel) else { return view! { <div class="zettel"><p>"Diese Übung gibt es nicht."</p><a class="knopf" href="#/schreiben">"Alle Übungen"</a></div> }.into_any() };
    if id == 0 { return view! { <Blatt b da=None/> }.into_any(); }
    lade::<Vec<SchreibText>>("/api/texte").zeige(move |l| match l.into_iter().find(|t| t.id == id && t.baustein == b.kuerzel) {
        Some(t) => view! { <Blatt b da=Some(t)/> }.into_any(),
        None => view! { <div class="zettel"><p>"Diesen Text gibt es nicht mehr."</p><a class="knopf" href="#/schreiben">"Alle Übungen"</a></div> }.into_any(),
    }).into_any()
}

#[component]
fn Blatt(b: &'static Baustein, da: Option<SchreibText>) -> impl IntoView {
    let id = RwSignal::new(da.as_ref().map(|d| d.id));
    let (thema, text) = (RwSignal::new(da.as_ref().map(|d| d.thema.clone()).unwrap_or_default()), RwSignal::new(da.as_ref().map(|d| d.text.clone()).unwrap_or_default()));
    let (stellen, fehler, laeuft) = (RwSignal::new(da.and_then(|d| d.stellen)), RwSignal::new(String::new()), RwSignal::new(false));
    let (gesichert, selbst) = (RwSignal::new(false), RwSignal::new(false));
    let geaendert = StoredValue::new(false);
    let haken = RwSignal::new(vec![false; b.merkmale.len() + b.fragen.len()]);
    let sichere = move || async move {
        let t = TextNeu { baustein: b.kuerzel.into(), thema: thema.get_untracked(), text: text.get_untracked() };
        match id.get_untracked() {
            Some(i) => sende::<()>("PUT", &format!("/api/texte/{i}"), &t).await.map(|()| i),
            None => { let i = sende::<i64>("POST", "/api/texte", &t).await?; let _ = id.try_set(Some(i)); Ok(i) }
        }
    };
    let speichern = move |_| spawn_local(async move { match sichere().await { Ok(_) => { geaendert.try_set_value(false); let _ = gesichert.try_set(true); let _ = fehler.try_set(String::new()); } Err(e) => { let _ = fehler.try_set(e); } } });
    let nachsehen = move |_| {
        if laeuft.get_untracked() { return; }
        laeuft.set(true); fehler.set(String::new());
        let gefragt = text.get_untracked();
        spawn_local(async move {
            let r = match sichere().await { Ok(i) => sende::<Vec<Option<String>>>("POST", &format!("/api/texte/{i}/rueckmeldung"), &()).await, Err(e) => Err(e) };
            // Wer inzwischen weiterschreibt, bekommt keine veraltete Rückmeldung.
            match r { Ok(s) => if text.try_with_untracked(|t| *t == gefragt) == Some(true) { geaendert.try_set_value(false); let _ = stellen.try_set(Some(s)); let _ = gesichert.try_set(true); }, Err(e) => { let _ = fehler.try_set(e); let _ = selbst.try_set(true); } }
            let _ = laeuft.try_set(false);
        });
    };
    let weg = move |()| if let Some(i) = id.get_untracked() { spawn_local(async move { match sende::<()>("DELETE", &format!("/api/texte/{i}"), &()).await { Ok(()) => { geaendert.set_value(false); ersetze("/schreiben") } Err(e) => { let _ = fehler.try_set(e); } } }) };
    // Wer die Seite verlässt, verliert nichts.
    on_cleanup(move || if geaendert.try_get_value() == Some(true) && laeuft.try_get_untracked() == Some(false) && text.try_with_untracked(|t| !t.trim().is_empty()) == Some(true) {
        let (t, i) = (TextNeu { baustein: b.kuerzel.into(), thema: thema.get_untracked(), text: text.get_untracked() }, id.get_untracked());
        spawn_local(async move { let _ = match i { Some(i) => sende::<()>("PUT", &format!("/api/texte/{i}"), &t).await, None => sende::<i64>("POST", "/api/texte", &t).await.map(|_| ()) }; });
    });
    let leer = move || text.with(|t| t.trim().is_empty());
    let kasten = move |i: usize, t: &'static str| { let an = move || haken.with(|h| h[i]); view! { <button type="button" class="haken-zeile" role="checkbox" aria-checked=move || an().to_string() class:an=an on:click=move |_| haken.update(|h| h[i] = !h[i])><span class="kasten" aria-hidden="true"><Symbol name="haken"/></span><span>{t}</span></button> } };
    view! { <p class="leise">{b.gruppe}</p><h1>{b.name}</h1>
        <div class="zettel"><h2>"Das gehört hinein"</h2><ol class="merkmale">{b.merkmale.iter().map(|m| view! { <li><strong>{m.name}</strong><span class="leise">{m.rat}</span></li> }).collect_view()}</ol>
            <details><summary>"Satzanfänge"</summary><ul>{b.anfaenge.iter().map(|a| view! { <li>{*a}</li> }).collect_view()}</ul></details></div>
        <div class="zettel schreibblatt">
            <label class="feld"><span>{b.thema}</span><input maxlength=THEMA_LAENGE prop:value=thema on:input=move |ev| { thema.set(event_target_value(&ev)); geaendert.set_value(true); gesichert.set(false); }/></label>
            <label class="feld"><span>"Dein Text"</span><textarea rows="8" maxlength=TEXT_LAENGE prop:value=text on:input=move |ev| { text.set(event_target_value(&ev)); stellen.set(None); geaendert.set_value(true); gesichert.set(false); }></textarea></label>
            <p class="leise" role="status">{move || format!("{} Wörter{}", text.with(|t| t.split_whitespace().count()), if gesichert.get() { " · Gespeichert ✓" } else { "" })}</p>
            {move || (!leer()).then(|| text.with(|t| schreiben::hinweise(b, t))).map(|l| l.into_iter().map(|h| view! { <p class="schreib-hinweis"><Symbol name="idee"/>{h}</p> }).collect_view())}
            <p class="fehler" role="alert">{fehler}</p>
            <button type="button" disabled=move || leer() || laeuft.get() || stellen.with(Option::is_some) on:click=nachsehen>{move || if laeuft.get() { "Die KI liest deinen Text …" } else { "Nachsehen, was drinsteht" }}</button>
            <div class="leiste"><button type="button" class="alt klein" disabled=move || leer() || gesichert.get() on:click=speichern>"Speichern"</button><button type="button" class="alt klein" aria-expanded=move || selbst.get().to_string() on:click=move |_| selbst.update(|s| *s = !*s)>"Selbst prüfen"</button>{move || id.get().map(|_| view! { <Sicher text="Löschen" tu=weg/> })}</div>
        </div>
        {move || stellen.get().map(|s| { let da = s.iter().flatten().count(); view! { <section class="zettel fundliste" aria-live="polite"><h2>{if da == s.len() { "Alles gefunden ✓".to_string() } else { format!("{da} von {} gefunden", s.len()) }}</h2>
            <ul>{b.merkmale.iter().zip(s).map(|(m, s)| { let gefunden = s.is_some(); view! { <li class:da=gefunden><span class="fund-marke"><Symbol name=if gefunden { "haken" } else { "plus" }/></span><div><strong>{m.name}</strong>{match s { Some(s) => view! { <q>{s}</q> }.into_any(), None => view! { <p>{format!("Nicht gefunden. {}", m.rat)}</p> }.into_any() }}</div></li> } }).collect_view()}</ul>
            <p class="leise">"Die KI sucht nur nach diesen Punkten. Sie kann etwas übersehen und sagt nichts darüber, wie gut dein Text ist."</p></section> } })}
        {move || (selbst.get() || stellen.with(Option::is_some)).then(|| view! { <div class="zettel"><h2>"Prüf selbst"</h2>
            {selbst.get().then(|| b.merkmale.iter().enumerate().map(|(i, m)| kasten(i, m.name)).collect_view())}
            {b.fragen.iter().enumerate().map(|(i, f)| kasten(b.merkmale.len() + i, f)).collect_view()}</div> })}
    }
}
