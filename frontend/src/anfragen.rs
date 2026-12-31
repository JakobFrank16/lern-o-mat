//! Lernzettel-Anfragen: wünschen, darüber schreiben, benachrichtigt werden. Der Admin sieht hier alle, jede andere Person nur ihre eigenen; das prüft der Server.
use crate::{Wer, bild, erstellen::FAECHER, freigabe::FreigabeBlatt, konto::Sicher, netz::*};
use gemeinsam::{ZettelKurz, anfragen::*};
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeSet;

/// Benachrichtigungen der angemeldeten Person, von `main` regelmäßig aufgefrischt.
#[derive(Clone, Copy)]
pub struct Post { pub da: RwSignal<Neues>, wer: Wer }
impl Post {
    pub fn leer(wer: Wer) -> Self { Self { da: RwSignal::new(Neues::default()), wer } }
    pub fn neu(self) {
        spawn_local(async move {
            let ich = move || self.wer.0.with_untracked(|w| w.as_ref().map(|i| i.id));
            let vorher = ich();
            if vorher.is_none() { return self.da.set(Neues::default()); }
            // Wer inzwischen abgemeldet ist, bekommt nichts Fremdes zu sehen.
            if let Ok(n) = hole::<Neues>("/api/neues").await && ich() == vorher && self.da.with_untracked(|a| *a != n) { self.da.set(n); }
        });
    }
    /// Ungelesenes und gemeldete Aufgaben.
    pub fn zahl(self) -> u32 { self.da.with(|n| n.ungelesen + n.meldungen) }
}

fn bin_admin() -> bool { expect_context::<Wer>().0.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin)) }

fn schild(s: AnfrageStand) -> impl IntoView {
    view! { <span class="schild" class:gut=matches!(s, AnfrageStand::Angenommen | AnfrageStand::Fertig) class:schlecht=s == AnfrageStand::Abgelehnt>{s.name()}</span> }
}

/// Runde Zahl für Ungelesenes.
pub fn zahl(n: u32) -> impl IntoView { (n > 0).then(|| view! { <b class="zahl" aria-label=format!("{n} ungelesen")>{if n > 99 { "99+".into() } else { n.to_string() }}</b> }) }

fn zeile(a: AnfrageKurz) -> impl IntoView {
    let wer = a.nutzer.as_ref().map_or_else(|| "Admin".to_string(), |n| n.1.clone());
    let angaben = [a.nutzer.as_ref().map(|n| format!("von {}", n.1)), Some(a.fach), Some(a.klasse).filter(|k| !k.is_empty()), Some(datum(a.am))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    view! { <a class="zeile anfrage" class:neu=a.ungelesen != 0 href=format!("#/anfrage/{}", a.id)>
        <span><strong>{a.titel}</strong><br/><span class="leise">{angaben}</span>
            {(!a.letzte.is_empty()).then(|| view! { <span class="letzte leise">{format!("{wer}: {}", a.letzte)}</span> })}</span>
        <span class="rechts">{schild(a.stand)}{zahl(a.ungelesen)}</span>
    </a> }
}

/// Lädt die Liste neu, sobald eine Benachrichtigung dazukommt.
fn mit_post(liste: Geladen<Vec<AnfrageKurz>>) {
    let post = expect_context::<Post>().da;
    Effect::new(move |war: Option<Neues>| { let n = post.get(); if war.is_some_and(|w| w != n) { liste.neu(); } n });
}

// ── Eigene Anfragen ───────────────────────────────────────────────────────

#[component]
pub fn Meine() -> impl IntoView {
    let liste = lade::<Vec<AnfrageKurz>>("/api/anfragen");
    mit_post(liste);
    view! {
        <div class="zettel"><h1>"Lernzettel anfragen"</h1>
            <p>"Dir fehlt ein Lernzettel? Schreib, was du brauchst. Der Admin schaut es sich an und antwortet dir hier."</p>
            <a class="knopf" href="#/anfrage/neu">"Neue Anfrage"</a></div>
        <div class="zettel"><h2>"Deine Anfragen"</h2>
            {liste.zeige(|l| if l.is_empty() { view! { <p class="leise">"Noch keine Anfragen."</p> }.into_any() } else { l.into_iter().map(zeile).collect_view().into_any() })}</div>
        <p class="leise">"Deine Anfragen und Nachrichten sehen nur du und der Admin."</p>
    }
}

/// Fotos und PDFs auswählen und gleich hochladen. `material`: Nummern der fertigen Seiten.
fn nimm(dateien: Vec<web_sys::File>, material: RwSignal<Vec<i64>>, laedt: RwSignal<bool>, fehler: RwSignal<String>) {
    if dateien.is_empty() || laedt.get_untracked() { return; }
    laedt.set(true);
    fehler.set(String::new());
    spawn_local(async move {
        'alle: for f in dateien {
            let frei = || MATERIAL_ZAHL.saturating_sub(material.try_with_untracked(Vec::len).unwrap_or(MATERIAL_ZAHL));
            // Eine Seite mehr als erlaubt, damit ein zu langes PDF auffällt.
            let seiten = match bild::seiten(&f, frei() as u32 + 1).await { Ok(s) => s, Err(e) => { let _ = fehler.try_set(e); continue } };
            for s in seiten {
                if frei() == 0 { let _ = fehler.try_set(format!("Es gehen höchstens {MATERIAL_ZAHL} Seiten auf einmal. Der Rest fehlt.")); break 'alle; }
                match sende_bild::<i64>("/api/anfragen/material", &s).await { Ok(id) => { let _ = material.try_update(|m| m.push(id)); } Err(e) => { let _ = fehler.try_set(e); break 'alle; } }
            }
        }
        let _ = laedt.try_set(false);
    });
}

fn bildweg(id: i64) -> String { adresse(&format!("/api/anfragen/material/{id}")) }

/// Schon hochgeladene Seiten, zum Entfernen antippen.
fn gewaehlt(material: RwSignal<Vec<i64>>, laedt: RwSignal<bool>) -> impl IntoView {
    move || (material.with(|m| !m.is_empty()) || laedt.get()).then(|| view! { <div class="bilder">
        {material.get().into_iter().map(|b| view! { <button type="button" class="bildweg" aria-label="Seite entfernen" on:click=move |_| material.update(|m| m.retain(|x| *x != b))><img src=bildweg(b) alt=""/><span aria-hidden="true">"✕"</span></button> }).collect_view()}
        {laedt.get().then(|| view! { <span class="leise" role="status">"Wird geladen …"</span> })}
    </div> })
}

/// Seiten zum Ansehen; Antippen öffnet sie groß.
fn seiten(material: Vec<i64>) -> impl IntoView {
    (!material.is_empty()).then(|| view! { <div class="bilder">{material.into_iter().enumerate().map(|(i, b)| view! { <a href=bildweg(b) target="_blank" rel="noopener" aria-label=format!("Seite {} groß ansehen", i + 1)><img src=bildweg(b) alt="" loading="lazy"/></a> }).collect_view()}</div> })
}

const ANDERES: &str = "Anderes Fach";

#[component]
pub fn Neu() -> impl IntoView {
    let leer = || RwSignal::new(String::new());
    let (titel, fach, anderes, klasse, beschreibung, nachricht, fehler) = (leer(), leer(), leer(), leer(), leer(), leer(), leer());
    let (material, laedt, sendet) = (RwSignal::new(Vec::<i64>::new()), RwSignal::new(false), RwSignal::new(false));
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if sendet.get_untracked() || laedt.get_untracked() { return; }
        sendet.set(true);
        fehler.set(String::new());
        let gewaehlt = fach.get_untracked();
        let a = NeueAnfrage { titel: titel.get_untracked(), fach: if gewaehlt == ANDERES { anderes.get_untracked() } else { gewaehlt }, klasse: klasse.get_untracked(), beschreibung: beschreibung.get_untracked(), nachricht: nachricht.get_untracked(), material: material.get_untracked() };
        spawn_local(async move {
            match sende::<i64>("POST", "/api/anfragen", &a).await {
                // Zurück führt danach zur Liste, nicht noch einmal ins leere Formular.
                Ok(id) => { let _ = window().location().replace(&format!("#/anfrage/{id}")); }
                Err(e) => { let _ = fehler.try_set(e); let _ = sendet.try_set(false); }
            }
        });
    };
    view! { <form class="zettel" on:submit=los>
        <h1>"Neue Anfrage"</h1>
        <label for="atitel">"Titel oder Thema"</label>
        <input id="atitel" required minlength="3" maxlength=TITEL_LAENGE.to_string() placeholder="Zellatmung" bind:value=titel/>
        <label for="afach">"Fach"</label>
        <select id="afach" required on:change=move |ev| fach.set(event_target_value(&ev))>
            <option value="">"Bitte wählen"</option>
            {FAECHER.iter().chain([&ANDERES]).map(|f| view! { <option>{*f}</option> }).collect_view()}
        </select>
        <Show when=move || fach.with(|f| f == ANDERES)><label for="aanderes">"Welches Fach?"</label><input id="aanderes" required maxlength="40" bind:value=anderes/></Show>
        <label for="aklasse">"Klasse oder Kurs (freiwillig)"</label>
        <input id="aklasse" maxlength=KLASSE_LAENGE.to_string() placeholder="10b" bind:value=klasse/>
        <label for="abeschreibung">"Was soll genau vorkommen?"</label>
        <textarea id="abeschreibung" required rows="5" maxlength=TEXT_LAENGE.to_string() placeholder="- Ablauf in den Mitochondrien\n- Unterschied zur Gärung" bind:value=beschreibung></textarea>
        <p class="leise">"Am besten jeder Punkt in einer eigenen Zeile mit „-“ davor."</p>
        <label for="amaterial">"Material (freiwillig)"</label>
        <input id="amaterial" type="file" accept="image/*,application/pdf" multiple disabled=laedt on:change=move |ev| nimm(bild::dateien(&ev), material, laedt, fehler)/>
        {gewaehlt(material, laedt)}
        <p class="leise">{format!("Fotos oder PDF, höchstens {MATERIAL_ZAHL} Seiten. Speichere Word-Dateien vorher als PDF. Das Material sieht nur der Admin. Spätestens {ERLEDIGT_TAGE} Tage nach dem Abschluss wird es gelöscht.")}</p>
        <label for="anachricht">"Nachricht an den Admin (freiwillig)"</label>
        <textarea id="anachricht" rows="3" maxlength=TEXT_LAENGE.to_string() placeholder="Wir schreiben am 14. darüber." bind:value=nachricht></textarea>
        <p class="fehler" role="alert">{fehler}</p>
        <button disabled=move || sendet.get() || laedt.get()>{move || if sendet.get() { "Einen Moment …" } else { "Anfrage absenden" }}</button>
    </form> }
}

// ── Eine Anfrage mit Verlauf ──────────────────────────────────────────────

/// Der erste ungelesene Eintrag der anderen Seite.
fn erster_neuer(a: &Anfrage, admin: bool) -> Option<i64> {
    let fremd = a.verlauf.iter().filter(|e| if admin { !e.von_admin && matches!(e.art, EreignisArt::Eingang | EreignisArt::Text) } else { e.von_admin || e.art != EreignisArt::Text });
    fremd.rev().take(a.kurz.ungelesen as usize).last().map(|e| e.id)
}

fn hole_neu(id: i64, admin: bool, a: RwSignal<Option<E<Anfrage>>>, neu_ab: RwSignal<Option<i64>>, post: Post) {
    spawn_local(async move {
        let r = hole::<Anfrage>(&format!("/api/anfragen/{id}")).await;
        let Some(erstes) = a.try_with_untracked(Option::is_none) else { return };
        let mut x = match r { Ok(x) => x, Err(e) => { if a.with_untracked(|a| !matches!(a, Some(Ok(_)))) { a.set(Some(Err(e))); } return } };
        // Nur was wirklich auf dem Bildschirm ist, gilt als gelesen.
        let gelesen = x.verlauf.last().map(|e| e.id).filter(|_| x.kurz.ungelesen > 0 && !document().hidden());
        if gelesen.is_some() && neu_ab.get_untracked().is_none() { neu_ab.set(erster_neuer(&x, admin)); }
        let eingang = x.verlauf.first().map(|e| e.id);
        x.kurz.ungelesen = 0;
        // Ist noch alles neu, braucht es keinen Strich dazwischen.
        if neu_ab.get_untracked() == eingang { neu_ab.set(None); }
        let springe = erstes && neu_ab.get_untracked().is_some();
        if a.with_untracked(|alt| !matches!(alt, Some(Ok(y)) if *y == x)) { a.set(Some(Ok(x))); }
        if let Some(bis) = gelesen && sende::<()>("PUT", &format!("/api/anfragen/{id}/gelesen"), &bis).await.is_ok() { post.neu(); }
        if springe && let Some(e) = document().get_element_by_id("neu-ab") { e.scroll_into_view(); }
    });
}

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let (admin, post) = (bin_admin(), expect_context::<Post>());
    let (a, neu_ab) = (RwSignal::new(None::<E<Anfrage>>), RwSignal::new(None::<i64>));
    let lade_neu = move || hole_neu(id, admin, a, neu_ab, post);
    lade_neu();
    spawn_local(async move { loop {
        gloo_timers::future::TimeoutFuture::new(6000).await;
        if a.try_with_untracked(|_| ()).is_none() { break; }
        if !document().hidden() { lade_neu(); }
    } });
    let (text, material, laedt, sendet, fehler) = (RwSignal::new(String::new()), RwSignal::new(Vec::<i64>::new()), RwSignal::new(false), RwSignal::new(false), RwSignal::new(String::new()));
    let freigabe = RwSignal::new(None::<i64>);
    let ende = NodeRef::<leptos::html::Div>::new();
    let tu = Callback::new(move |(art, pfad, daten): (&'static str, &'static str, serde_json::Value)| {
        fehler.set(String::new());
        spawn_local(async move { match sende::<()>(art, &format!("/api/anfragen/{id}/{pfad}"), &daten).await { Ok(()) => lade_neu(), Err(e) => { let _ = fehler.try_set(e); } } });
    });
    let kann = move || !sendet.get() && !laedt.get() && (text.with(|t| !t.trim().is_empty()) || material.with(|m| !m.is_empty()));
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if !untrack(kann) { return; }
        sendet.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<()>("POST", &format!("/api/anfragen/{id}/nachricht"), &AnfrageNachricht { text: text.get_untracked(), material: material.get_untracked() }).await {
                Ok(()) => {
                    let _ = text.try_set(String::new());
                    let _ = material.try_set(vec![]);
                    if a.try_with_untracked(|_| ()).is_none() { return; }
                    lade_neu();
                    gloo_timers::future::TimeoutFuture::new(500).await;
                    if let Some(e) = ende.try_get_untracked().flatten() { e.scroll_into_view(); }
                }
                Err(e) => { let _ = fehler.try_set(e); }
            }
            let _ = sendet.try_set(false);
        });
    };
    view! {
        {move || freigabe.get().map(|z| view! { <FreigabeBlatt id=z zu=move |_: bool| { freigabe.set(None); lade_neu(); }/> })}
        {move || match a.get() {
            None => view! { <p class="leise" role="status">"Lädt …"</p> }.into_any(),
            Some(Err(e)) => view! { <div class="zettel"><p class="fehler">{e}</p><button class="alt" on:click=move |_| lade_neu()>"Noch einmal versuchen"</button></div> }.into_any(),
            Some(Ok(x)) => {
                let k = x.kurz.clone();
                let name = k.nutzer.as_ref().map(|n| n.1.clone());
                let erste: Vec<i64> = x.verlauf.iter().filter(|e| e.art == EreignisArt::Eingang).flat_map(|e| e.material.clone()).collect();
                let angaben = [name.as_ref().map(|n| format!("von {n}")), Some(k.fach), Some(k.klasse).filter(|k| !k.is_empty()), Some(datum(k.am))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                view! {
                    <div class="zettel">
                        <p>{schild(k.stand)}</p>
                        <h1>{k.titel}</h1>
                        <p class="leise">{angaben}</p>
                        <p class="abschrift">{x.beschreibung.clone()}</p>
                        {seiten(erste)}
                        {x.material_weg.then(|| view! { <p class="leise">{format!("Älteres Material wurde {ERLEDIGT_TAGE} Tage nach dem Abschluss gelöscht.")}</p> })}
                        {(!admin).then(|| match (&x.zettel, k.stand) {
                            (Some((z, t)), _) => view! { <div class="box"><p>"Dein Lernzettel ist da: " <strong>{t.clone()}</strong></p><a class="knopf" href=format!("#/zettel/{z}")>"Lernzettel öffnen"</a></div> }.into_any(),
                            (None, AnfrageStand::Fertig) => view! { <p class="box">"Sobald ein Lernzettel dazu für dich freigegeben ist, kannst du ihn hier öffnen."</p> }.into_any(),
                            _ => ().into_any(),
                        })}
                        {k.stand.abgeschlossen().then(|| view! { <p class="leise">{format!("Diese Anfrage ist erledigt. Die App löscht sie bald von selbst, meist wenn ihr beide alles gelesen habt, sonst {ERLEDIGT_TAGE} Tage nach dem letzten Eintrag.{}", if k.stand == AnfrageStand::Fertig { " Der Lernzettel bleibt." } else { "" })}</p> })}
                    </div>
                    {admin.then(|| view! { <Bearbeiten a=x.clone() tu freigabe/> })}
                    <h2 class="fach">"Verlauf"</h2>
                    <div class="chat">{x.verlauf.into_iter().map(|e| eintrag(e, admin, name.as_deref(), neu_ab)).collect_view()}</div>
                }.into_any()
            }
        }}
        <div node_ref=ende></div>
        <form class="schreiben glas" on:submit=los>
            <textarea rows="1" aria-label="Deine Nachricht" placeholder="Schreib eine Nachricht …" maxlength=TEXT_LAENGE.to_string() prop:value=text on:input=move |ev| text.set(event_target_value(&ev))></textarea>
            {gewaehlt(material, laedt)}
            <p class="fehler" role="alert">{fehler}</p>
            <div class="leiste">
                <label class="knopf alt klein">"Foto oder PDF"<input type="file" accept="image/*,application/pdf" multiple disabled=laedt on:change=move |ev| nimm(bild::dateien(&ev), material, laedt, fehler)/></label>
                <button class="klein" disabled=move || !kann()>"Senden"</button>
            </div>
        </form>
    }
}

fn eintrag(e: Ereignis, admin: bool, name: Option<&str>, neu_ab: RwSignal<Option<i64>>) -> impl IntoView {
    let id = e.id;
    let neu = move || (neu_ab.get() == Some(id)).then(|| view! { <p id="neu-ab" class="neu-ab"><span>"Neu"</span></p> });
    let wann = zeitpunkt(e.am);
    let innen = if e.art == EreignisArt::Text {
        let wer = if e.von_admin == admin { "Du".to_string() } else if e.von_admin { "Admin".into() } else { name.unwrap_or("Mitschüler").to_string() };
        view! { <div class=if e.von_admin == admin { "blase ich" } else { "blase ki" }>
            {seiten(e.material)}
            <p class="abschrift">{e.text}</p>
            <p class="leise wann">{format!("{wer} · {wann}")}</p>
        </div> }.into_any()
    } else {
        let was = match (e.art, e.stand) {
            (EreignisArt::Eingang, _) => if admin { "Anfrage eingereicht".to_string() } else { "Deine Anfrage ist eingegangen".into() },
            (EreignisArt::Zettel, _) => "Fertiggestellt: Der Lernzettel ist verknüpft".into(),
            (EreignisArt::Frei, _) => if admin { "Lernzettel für die Person freigegeben".into() } else { "Der Lernzettel ist jetzt für dich freigegeben".into() },
            (_, s) => s.map_or("Geändert", AnfrageStand::name).into(),
        };
        view! { <p class="ereignis leise">{format!("{was} · {wann}")}</p> }.into_any()
    };
    view! { {neu}{innen} }
}

/// Was der Admin mit der Anfrage tun kann, der nächste Schritt zuerst.
#[component]
fn Bearbeiten(a: Anfrage, tu: Callback<(&'static str, &'static str, serde_json::Value)>, freigabe: RwSignal<Option<i64>>) -> impl IntoView {
    let (id, stand) = (a.kurz.id, a.kurz.stand);
    let person = a.kurz.nutzer.map(|n| n.1).unwrap_or_default();
    let setze = move |s: AnfrageStand| tu.run(("PUT", "stand", serde_json::json!(s)));
    let sichtbar = a.sichtbar;
    let freigeben = move |z: i64| (!sichtbar).then(|| view! { <p class="warnung">{format!("{person} kann diesen Lernzettel noch nicht sehen.")}</p><button on:click=move |_| freigabe.set(Some(z))>"Freigeben"</button> });
    let schritt = match (stand, a.zettel.clone(), a.entwurf, a.vorhaben) {
        (AnfrageStand::Abgelehnt, ..) => view! { <button class="alt" on:click=move |_| setze(AnfrageStand::Angenommen)>"Doch annehmen"</button> }.into_any(),
        (AnfrageStand::Neu | AnfrageStand::Pruefung, ..) => view! {
            <button on:click=move |_| setze(AnfrageStand::Angenommen)>"Annehmen"</button>
            <Sicher text="Ablehnen" frage="Wirklich ablehnen?" klasse="alt weg" tu=move |()| setze(AnfrageStand::Abgelehnt)/>
            <p class="leise">"Schreib unten dazu, warum."</p>
        }.into_any(),
        (AnfrageStand::Fertig, Some((z, t)), ..) => view! { <p>"Verknüpft mit " <a href=format!("#/zettel/{z}")>{t}</a></p>{freigeben(z)} }.into_any(),
        (AnfrageStand::Fertig, None, ..) => view! { <p class="leise">"Erledigt, ohne verknüpften Lernzettel."</p> }.into_any(),
        (_, _, Some((z, t)), _) => view! {
            <p>"Erstellt: " <a href=format!("#/zettel/{z}")>{t}</a></p>
            <p class="leise">"Prüfe ihn, gib ihn frei und verknüpfe ihn dann. Damit ist die Anfrage fertig."</p>
            {freigeben(z)}
            <button class:alt=!sichtbar on:click=move |_| tu.run(("PUT", "zettel", serde_json::json!(z)))>"Fertig, mit der Anfrage verknüpfen"</button>
        }.into_any(),
        (_, _, None, Some(v)) => view! { <p>"Der Lernzettel zu dieser Anfrage ist in Arbeit."</p><a class="knopf" href=format!("#/vorhaben/{v}")>"Weiter beim Erstellen"</a> }.into_any(),
        _ => view! { <a class="knopf" href=format!("#/neu/{id}")>"Lernzettel zu dieser Anfrage erstellen"</a><p class="leise">"Thema, Fach, Beschreibung und Material sind dann schon da."</p> }.into_any(),
    };
    let auswahl = RwSignal::new(None::<i64>);
    let auf = RwSignal::new(false);
    view! { <div class="zettel"><h2>"Bearbeiten"</h2>
        {schritt}
        <label for="stand">"Stand"</label>
        <select id="stand" on:change=move |ev| if let Some(s) = AnfrageStand::aus(&event_target_value(&ev)) { setze(s) }>
            {AnfrageStand::ALLE.into_iter().filter(|s| *s != AnfrageStand::Neu || stand == *s).map(|s| view! { <option value=s.kuerzel() selected=s == stand>{if s == AnfrageStand::Fertig { "Fertiggestellt (erledigt)" } else { s.name() }}</option> }).collect_view()}
        </select>
        <details on:toggle=move |_| auf.set(true)><summary>"Einen vorhandenen Lernzettel verknüpfen"</summary>
            {move || auf.get().then(|| lade::<Vec<ZettelKurz>>("/api/zettel").zeige(move |l| view! {
                <select aria-label="Lernzettel" on:change=move |ev| auswahl.set(event_target_value(&ev).parse().ok())>
                    <option value="">"Bitte wählen"</option>
                    {l.into_iter().map(|z| view! { <option value=z.id.to_string()>{format!("{}: {} ({})", z.fach, z.titel, zeitpunkt(z.erstellt))}</option> }).collect_view()}
                </select>
                <button class="alt" disabled=move || auswahl.get().is_none() on:click=move |_| if let Some(z) = auswahl.get_untracked() { tu.run(("PUT", "zettel", serde_json::json!(z))) }>"Verknüpfen und fertigstellen"</button>
            }))}
        </details>
    </div> }
}

// ── Alle Anfragen, nur für den Admin ──────────────────────────────────────

#[component]
pub fn Alle() -> impl IntoView {
    let liste = lade::<Vec<AnfrageKurz>>("/api/anfragen");
    mit_post(liste);
    let leer = || RwSignal::new(String::new());
    let (fach, nutzer, stand) = (leer(), leer(), leer());
    let da = move || liste.wert.with(|w| match w { Some(Ok(l)) => l.clone(), _ => vec![] });
    let faecher = Memo::new(move |_| da().into_iter().map(|a| a.fach).collect::<BTreeSet<_>>());
    let personen = Memo::new(move |_| da().into_iter().filter_map(|a| a.nutzer).map(|(id, n)| (n, id)).collect::<BTreeSet<_>>());
    let filter = move |name: &'static str, wert: RwSignal<String>, alle: &'static str, optionen: Vec<(String, String)>| view! {
        <select aria-label=name on:change=move |ev| wert.set(event_target_value(&ev))><option value="">{alle}</option>
            {optionen.into_iter().map(|(w, t)| { let an = wert.with_untracked(|x| *x == w); view! { <option value=w selected=an>{t}</option> } }).collect_view()}</select>
    };
    view! { <div class="zettel"><h2>"Lernzettel-Anfragen"</h2>
        <div class="sieb">
            {move || filter("Fach", fach, "Alle Fächer", faecher.get().into_iter().map(|f| (f.clone(), f)).collect())}
            {move || filter("Person", nutzer, "Jede Person", personen.get().into_iter().map(|(n, id)| (id.to_string(), n)).collect())}
            {filter("Stand", stand, "Jeder Stand", [("offen".to_string(), "Alle offenen".to_string())].into_iter().chain(AnfrageStand::ALLE.into_iter().map(|s| (s.kuerzel().to_string(), s.name().to_string()))).collect())}
        </div>
        {liste.zeige(move |l| {
            if l.is_empty() { return view! { <p class="leise">"Noch keine Anfragen. Mitschüler finden „Lernzettel anfragen“ bei ihren Zetteln und im Profil."</p> }.into_any(); }
            let passt = |a: &AnfrageKurz| (fach.with(|f| f.is_empty() || *f == a.fach)) & (nutzer.with(|n| n.is_empty() || a.nutzer.as_ref().is_some_and(|p| p.0.to_string() == *n)))
                & (stand.with(|s| s.is_empty() || s == a.stand.kuerzel() || s == "offen" && !a.stand.abgeschlossen()));
            let l: Vec<_> = l.into_iter().filter(passt).collect();
            if l.is_empty() { view! { <p class="leise">"Nichts gefunden."</p> }.into_any() } else { l.into_iter().map(zeile).collect_view().into_any() }
        })}
    </div> }
}

// ── Benachrichtigungen ────────────────────────────────────────────────────

#[component]
pub fn Hinweise() -> impl IntoView {
    let post = expect_context::<Post>();
    post.neu();
    view! { <div class="zettel"><h1>"Neuigkeiten"</h1>
        {move || post.da.with(|n| n.meldungen).ne(&0).then(|| view! { <a class="zeile anfrage neu" href="#/admin/meldungen"><span>{match post.da.with(|n| n.meldungen) { 1 => "Eine Aufgabe ist gemeldet".to_string(), n => format!("{n} Aufgaben sind gemeldet") }}<br/><span class="leise">"Prüfe, ob sie stimmen."</span></span><span class="schild">"Offen"</span></a> })}
        {move || { let l = post.da.with(|n| n.hinweise.clone()); if l.is_empty() { (post.da.with(|n| n.meldungen) == 0).then(|| view! { <p class="leise">"Noch nichts Neues."</p> }).into_any() } else {
            l.into_iter().map(|h| view! { <a class="zeile anfrage" class:neu=h.neu href=format!("#/anfrage/{}", h.anfrage)><span>{h.text}<br/><span class="leise">{zeitpunkt(h.am)}</span></span>{h.neu.then(|| view! { <span class="schild">"Neu"</span> })}</a> }).collect_view().into_any() } }}
    </div> }
}

/// Einstieg bei den Zetteln und im Profil der Mitschüler.
#[component]
pub fn Einstieg() -> impl IntoView {
    view! { <div class="zettel"><h2>"Fehlt dir ein Lernzettel?"</h2><a class="knopf alt" href="#/anfragen">"Lernzettel anfragen"</a></div> }
}
