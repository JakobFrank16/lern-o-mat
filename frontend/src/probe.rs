//! Probearbeit schreiben, in der App oder von Hand, abgeben und selbst bewerten.
use crate::{bild, konto::Sicher, netz::*, zettel::note_schild};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Bearbeitung>(format!("/api/bearbeitungen/{id}"));
    // Überlebt das Neuzeichnen nach dem Einlesen.
    let gelesen = RwSignal::new(None::<Vec<String>>);
    g.zeige(move |b| {
        let kopf = view! {
            <p class="leise">{format!("Klasse {}, etwa {} Minuten", b.klasse, b.minuten)}</p>
            <h1>{format!("{}Probearbeit: {}", if b.schwer { "Schwere " } else { "" }, b.thema)}</h1>
        };
        let zettel = b.zettel;
        let fehler = RwSignal::new(String::new());
        let hilfe = if b.abgegeben { "Besprich die Arbeit mit der KI" } else { "Tipp von der KI holen" };
        let innen = if b.abgegeben { view! { <Bewerten b g/> }.into_any() } else { view! { <Schreiben b g gelesen/> }.into_any() };
        view! { <div class="zettel">{kopf}{innen}<button class="alt" on:click=move |_| crate::chat::beginne(None, Some(id), fehler)>{hilfe}</button><p class="fehler" role="alert">{fehler}</p><a class="knopf alt" href=format!("#/lernen/{zettel}")>"Zurück zum Lernen"</a></div> }
    })
}

/// Thema und Schwierigkeit einer Aufgabe; ältere Arbeiten haben beides nicht.
fn art(a: &Aufgabe) -> impl IntoView + use<> {
    let stufe = ["", "leicht", "mittel", "schwer"][usize::from(a.stufe.min(3))];
    let thema = a.thema.clone();
    (!stufe.is_empty()).then(|| view! { <p class="leise"><span class="schild">{stufe}</span>" "{thema}</p> })
}

/// So viele Seiten nimmt der Server je Arbeit an.
const SEITEN: u32 = 20;

/// PDF zum Ausfüllen und der Rückweg: ausgefüllte Seiten hochladen, die KI liest sie ab. `sichern` speichert vorher Getipptes.
#[component]
fn MitDerHand(id: i64, g: Geladen<Bearbeitung>, gelesen: RwSignal<Option<Vec<String>>>, sichern: Callback<(), std::pin::Pin<Box<dyn Future<Output = E<()>>>>>) -> impl IntoView {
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
    let liest = Memo::new(move |_| stand.with(|s| s.gesamt > 0));
    view! { <div class="box">
        <strong>"Lieber mit der Hand schreiben?"</strong>
        <p class="leise">"Lade die Arbeit als PDF herunter und öffne sie zum Beispiel in GoodNotes oder OneNote. Fülle sie aus und lade die Seiten hier wieder hoch, als PDF oder als Fotos."</p>
        <a class="knopf alt" href=adresse(&format!("/api/bearbeitungen/{id}/pdf")) download="">"Als PDF herunterladen"</a>
        <Show when=move || !liest.get() && laedt.with(Option::is_none)><label class="knopf alt">"Ausgefüllte Seiten einlesen"<input type="file" accept="image/*,application/pdf" multiple on:change=lade_hoch/></label></Show>
        {move || laedt.get().map(|t| view! { <p role="status">{t}</p> })}
        <Show when=move || liest.get()>
            <p class="warnung" role="status">{move || stand.with(|s| format!("Die KI liest deine Schrift: {} von {} Seiten.{}", s.fertig, s.gesamt, if s.meldung.is_empty() { String::new() } else { format!(" {} Es geht weiter, sobald er an ist.", s.meldung) }))}</p>
            <p class="leise">"Du kannst die App schließen. Der Text steht danach in den Feldern unten."</p>
            <Sicher text="Einlesen abbrechen" klasse="alt klein weg" tu=abbrechen/>
        </Show>
        {move || gelesen.get().map(|f| view! {
            <p class="warnung" role="status">"Eingelesen ✓ Prüfe die Antworten unten und verbessere, was falsch gelesen wurde. Gib dann ab: Du bekommst Punkte, eine Note und Tipps."</p>
            {f.into_iter().map(|f| view! { <p class="fehler">{f}</p> }).collect_view()}
        })}
        <p class="fehler" role="alert">{fehler}</p>
        <p class="leise">{move || if stand.with(|s| s.cloud) { "Deine Fotos liest der KI-Dienst, den der Admin eingerichtet hat. Hier werden sie danach gelöscht." } else { "Deine Fotos liest nur der KI-Rechner des Admins, kein Dienst im Internet. Danach werden sie gelöscht." }}</p>
    </div> }
}

#[component]
fn Schreiben(b: Bearbeitung, g: Geladen<Bearbeitung>, gelesen: RwSignal<Option<Vec<String>>>) -> impl IntoView {
    let id = b.id;
    let antworten = RwSignal::new(b.antworten.clone());
    let (stand, meldung) = (StoredValue::new(0u32), RwSignal::new("Deine Antworten werden automatisch gespeichert.".to_string()));
    let speichere = move || async move { sende::<()>("PUT", &format!("/api/bearbeitungen/{id}/antworten"), &antworten.try_get_untracked().unwrap_or_default()).await };
    let geaendert = move || {
        stand.update_value(|s| *s += 1);
        let ich = stand.get_value();
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(800).await;
            // Nur der letzte Tastendruck speichert.
            if stand.try_get_value() != Some(ich) { return; }
            let r = speichere().await;
            let _ = meldung.try_set(match r { Ok(()) => "Gespeichert ✓".into(), Err(e) => format!("Nicht gespeichert: {e}") });
        });
    };
    let abgeben = move |()| spawn_local(async move {
        stand.update_value(|s| *s += 1);
        if let Err(e) = speichere().await { meldung.set(format!("Nicht abgegeben: {e}")); return; }
        match sende::<Bearbeitung>("POST", &format!("/api/bearbeitungen/{id}/abgeben"), &()).await { Ok(b) => g.wert.set(Some(Ok(b))), Err(e) => meldung.set(e) }
    });
    let sichern = Callback::new(move |()| { stand.update_value(|s| *s += 1); Box::pin(speichere()) as std::pin::Pin<Box<dyn Future<Output = E<()>>>> });
    view! {
        <MitDerHand id g gelesen sichern/>
        {b.aufgaben.into_iter().enumerate().map(|(i, a)| view! {
            <h3>{format!("Aufgabe {} ({} Punkte)", i + 1, a.punkte)}</h3>
            {art(&a)}
            <p class="abschrift">{a.text}</p>
            <textarea rows="5" aria-label=format!("Antwort zu Aufgabe {}", i + 1) prop:value=antworten.with_untracked(|x| x.get(i).cloned().unwrap_or_default())
                on:input=move |ev| { antworten.update(|x| if let Some(x) = x.get_mut(i) { *x = event_target_value(&ev) }); geaendert(); }></textarea>
        }).collect_view()}
        <p class="leise" role="status">{meldung}</p>
        <Sicher text="Abgeben" frage="Wirklich abgeben? Danach siehst du die Musterlösung." klasse="" tu=abgeben/>
    }
}

/// Was schon sitzt und was noch fehlt, je Thema.
fn auswertung_text(b: &Bearbeitung) -> impl IntoView + use<> {
    let themen = gemeinsam::auswertung(&b.aufgaben, &b.punkte, &b.thema);
    let (gut, offen): (Vec<_>, Vec<_>) = themen.into_iter().partition(|t| sitzt(t.1, t.2));
    let zahl = |t: &(String, f64, u32)| format!("{} ({} von {} Punkten)", t.0, note_text(t.1).trim_end_matches(",0"), t.2);
    let gut: Vec<_> = gut.iter().map(|t| view! { <li>{zahl(t)}</li> }).collect();
    let offen: Vec<_> = offen.iter().map(|t| {
        let fehlt: Vec<_> = b.aufgaben.iter().zip(&b.feedback).enumerate().filter(|(_, (a, f))| (a.thema == t.0 || a.thema.is_empty()) && !f.fehlt.is_empty())
            .map(|(i, (_, f))| view! { <p class="leise">{format!("Aufgabe {}: {}", i + 1, f.fehlt)}</p> }).collect();
        view! { <li><strong>{zahl(t)}</strong>{fehlt}</li> }
    }).collect();
    view! {
        {(!gut.is_empty()).then(|| view! { <h2>"Das passt schon ✓"</h2><ul>{gut}</ul> })}
        {(!offen.is_empty()).then(|| view! { <h2>"Das solltest du noch lernen"</h2><ul>{offen}</ul> })}
    }
}

#[component]
fn Bewerten(b: Bearbeitung, g: Geladen<Bearbeitung>) -> impl IntoView {
    let id = b.id;
    let moeglich: u32 = b.aufgaben.iter().map(|a| a.punkte).sum();
    let punkte = RwSignal::new(b.punkte.clone());
    let fehler = RwSignal::new(String::new());
    let hat = b.punkte.iter().flatten().sum::<f64>();
    let speichern = move |_| spawn_local(async move {
        match sende::<Bearbeitung>("PUT", &format!("/api/bearbeitungen/{id}/punkte"), &punkte.get_untracked()).await { Ok(b) => g.wert.set(Some(Ok(b))), Err(e) => fehler.set(e) }
    });
    let bewerten = move |_| spawn_local(async move {
        match sende::<Bearbeitung>("POST", &format!("/api/bearbeitungen/{id}/korrektur"), &()).await { Ok(b) => g.wert.set(Some(Ok(b))), Err(e) => fehler.set(e) }
    });
    if b.korrektur == Korrektur::Wartet {
        // Erst neu zeichnen, wenn die Rückmeldung da ist, sonst wären Eingaben weg.
        spawn_local(async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(1500).await;
                if fehler.try_get_untracked().is_none() { return; }
                if let Ok(b) = hole::<Bearbeitung>(&format!("/api/bearbeitungen/{id}")).await && b.korrektur != Korrektur::Wartet { let _ = g.wert.try_set(Some(Ok(b))); return; }
            }
        });
    }
    let stand = match b.korrektur {
        Korrektur::Wartet => view! { <p class="warnung" role="status">"Die KI liest gerade deine Arbeit. Gleich siehst du hier, was schon passt und was du noch lernen solltest."</p> }.into_any(),
        Korrektur::Fertig => view! { <p class="leise">"Die KI hat die Punkte vorgeschlagen und kann sich irren. Vergleiche mit der Musterlösung und ändere die Punkte, wenn etwas nicht stimmt."</p> }.into_any(),
        k => view! {
            {(k == Korrektur::Fehler).then(|| view! { <p>"Die Rückmeldung hat nicht geklappt."</p> })}
            <button class="alt" on:click=bewerten>"Rückmeldung von der KI holen"</button>
            <p>"Oder vergleiche selbst mit der Musterlösung und trage deine Punkte ein."</p>
        }.into_any(),
    };
    let feedback = b.feedback.clone();
    view! {
        {b.note.map(|n| view! { <p class="warnung">{format!("{} von {moeglich} Punkten · {}", note_text(hat).trim_end_matches(",0"), note_schild(Some(n)))}<br/><span class="leise">"Grob gerechnet, deine Lehrkraft kann anders bewerten."</span></p> })}
        {auswertung_text(&b)}
        {stand}
        {b.aufgaben.into_iter().zip(b.antworten).enumerate().map(|(i, (a, antwort))| view! {
            <h3>{format!("Aufgabe {}", i + 1)}</h3>
            {art(&a)}
            <p class="abschrift">{a.text}</p>
            <p class="leise">"Deine Antwort"</p>
            <p class="box abschrift">{if antwort.trim().is_empty() { "(nichts geschrieben)".into() } else { antwort }}</p>
            {feedback.get(i).cloned().map(|f| view! {
                {(!f.gut.is_empty()).then(|| view! { <p>"✓ "{f.gut}</p> })}
                {(!f.fehlt.is_empty()).then(|| view! { <p>"→ "{f.fehlt}</p> })}
            })}
            <p class="leise">"Musterlösung"</p>
            <p class="box abschrift">{a.loesung}</p>
            <label for=format!("p{i}")>{format!("Deine Punkte (von {})", a.punkte)}</label>
            <input id=format!("p{i}") type="number" inputmode="decimal" min="0" max=a.punkte step="0.5" prop:value=punkte.with_untracked(|p| p.get(i).copied().flatten().map(|p| p.to_string()).unwrap_or_default())
                on:input=move |ev| punkte.update(|p| if let Some(p) = p.get_mut(i) { *p = event_target_value(&ev).replace(',', ".").parse().ok() })/>
        }).collect_view()}
        <p class="fehler" role="alert">{fehler}</p>
        <button on:click=speichern>"Punkte speichern und Note berechnen"</button>
    }
}
