//! Anmelden, Links einlösen, Einladungen und Konten.
use crate::{Wer, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn Anmelden() -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let (name, passwort, fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<Ich>("POST", "/api/anmelden", &Anmeldung { name: name.get_untracked(), passwort: passwort.get_untracked() }).await {
                Ok(i) => wer.set(Some(i)),
                Err(e) => { fehler.set(e); laeuft.set(false); }
            }
        });
    };
    view! {
        <form class="zettel" on:submit=los>
            <h1>"Anmelden"</h1>
            <label for="name">"Name"</label>
            <input id="name" autocomplete="username" autocapitalize="none" required bind:value=name/>
            <label for="passwort">"Passwort"</label>
            <input id="passwort" type="password" autocomplete="current-password" required bind:value=passwort/>
            <p class="fehler" role="alert">{fehler}</p>
            <button disabled=laeuft>"Anmelden"</button>
            <p class="leise">"Noch kein Konto? Öffne den Einladungslink aus deiner Klasse."</p>
        </form>
    }
}

#[component]
pub fn Link(token: String) -> impl IntoView {
    let info = lade::<LinkInfo>(format!("/api/link/{token}"));
    let wer = expect_context::<Wer>().0;
    let token = StoredValue::new(token);
    info.zeige(move |i| {
        let freischalten = i.art == LinkArt::Einladung;
        let liste = i.zettel.clone();
        let zettel = move || (!liste.is_empty()).then(|| view! { <p>"Damit bekommst du diese Lernzettel:"</p><ul>{liste.iter().map(|z| view! { <li>{z.clone()}</li> }).collect_view()}</ul> });
        let (dazu, hat_konto) = (RwSignal::new(String::new()), RwSignal::new(false));
        let i = StoredValue::new(i);
        let form = move || { let i = i.get_value();
        let neu = i.art != LinkArt::Passwort;
        let (name, passwort, fehler, laeuft) = (RwSignal::new(i.name.clone()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
        let los = move |ev: web_sys::SubmitEvent| {
            ev.prevent_default();
            laeuft.set(true);
            fehler.set(String::new());
            spawn_local(async move {
                match sende::<Ich>("POST", "/api/link", &MitLink { link: token.get_value(), name: name.get_untracked(), passwort: passwort.get_untracked() }).await {
                    Ok(i) => { wer.set(Some(i)); gehe("/"); }
                    Err(e) => { fehler.set(e); laeuft.set(false); }
                }
            });
        };
        view! {
            <form class="zettel" on:submit=los>
                <h1>{match i.art { LinkArt::Einladung => "Willkommen!", LinkArt::Einrichtung => "Admin-Konto anlegen", LinkArt::Passwort => "Neues Passwort" }}</h1>
                {if neu { view! {
                    <label for="name">"Dein Name oder Spitzname"</label>
                    <input id="name" autocomplete="username" required minlength="2" maxlength="30" bind:value=name/>
                    <p class="leise">"Damit meldest du dich später an."</p>
                }.into_any() } else { view! { <p>"Für: " <strong>{i.name.clone()}</strong></p> }.into_any() }}
                <label for="passwort">"Passwort (mindestens 8 Zeichen)"</label>
                <input id="passwort" type="password" autocomplete="new-password" required minlength="8" bind:value=passwort/>
                <p class="fehler" role="alert">{fehler}</p>
                <button disabled=laeuft>{if neu { "Konto anlegen" } else { "Speichern" }}</button>
                {freischalten.then(|| view! { <button type="button" class="alt" on:click=move |_| hat_konto.set(true)>"Ich habe schon ein Konto"</button> })}
            </form>
        } };
        let ich = Memo::new(move |_| wer.with(|w| w.as_ref().map(|i| i.name.clone())));
        move || match (freischalten, ich.get(), hat_konto.get()) {
            (true, Some(name), _) => view! { <div class="zettel">
                <h1>"Lernzettel freischalten"</h1>
                <p>"Du bist angemeldet als " <strong>{name}</strong> "."</p>
                {zettel()}
                <p class="fehler" role="alert">{dazu}</p>
                <button on:click=move |_| spawn_local(async move { match sende::<()>("POST", &format!("/api/link/{}", token.get_value()), &()).await { Ok(()) => gehe("/zettel"), Err(e) => dazu.set(e) } })>"Freischalten"</button>
            </div> }.into_any(),
            (true, None, true) => view! { <Anmelden/> }.into_any(),
            _ => view! { {zettel()} {form()} }.into_any(),
        }
    })
}

fn adresse(token: &str) -> String { format!("{}/#/link/{token}", window().location().origin().unwrap_or_default()) }

#[component]
fn ZeigeLink(link: String) -> impl IntoView {
    let kopiert = RwSignal::new(false);
    let a = StoredValue::new(adresse(&link));
    view! {
        <p class="link">{a.get_value()}</p>
        <button class="alt klein" on:click=move |_| { let _ = window().navigator().clipboard().write_text(&a.get_value()); kopiert.set(true); }>
            {move || if kopiert.get() { "Kopiert ✓" } else { "Link kopieren" }}
        </button>
        <p class="leise">"Der Link wird nur jetzt angezeigt."</p>
    }
}

/// Knopf, der erst beim zweiten Tippen handelt.
#[component]
pub fn Sicher(text: &'static str, #[prop(default = "Wirklich?")] frage: &'static str, #[prop(default = "alt klein weg")] klasse: &'static str, #[prop(into)] tu: Callback<()>) -> impl IntoView {
    let sicher = RwSignal::new(false);
    view! { <button type="button" class=klasse on:click=move |_| if sicher.get() { sicher.set(false); tu.run(()) } else { sicher.set(true) }>{move || if sicher.get() { frage } else { text }}</button> }
}

#[component]
pub fn Verwaltung(admin: bool) -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let stil = expect_context::<crate::glas::Stil>();
    let abmelden = move |_| spawn_local(async move { let _ = sende::<()>("POST", "/api/abmelden", &()).await; wer.set(None); gehe("/"); });
    view! {
        <div class="zettel">
            <h1>"Profil"</h1>
            <p>"Angemeldet als " <strong>{move || wer.get().map(|i| i.name)}</strong></p>
            <button class="alt" on:click=move |_| stil.blatt.set(true)>"Aussehen und Schriftgröße"</button>
            <button class="alt" on:click=abmelden>"Abmelden"</button>
        </div>
        {admin.then(|| view! { <Admin/> })}
    }
}

/// Lernzettel zum Ankreuzen.
#[component]
fn ZettelWahl(zettel: Geladen<Vec<ZettelKurz>>, auswahl: RwSignal<Vec<i64>>) -> impl IntoView {
    zettel.zeige(move |l| if l.is_empty() { view! { <p class="leise">"Es gibt noch keine Lernzettel."</p> }.into_any() } else { l.into_iter().map(|z| {
        let id = z.id;
        view! { <label class="wahl"><input type="checkbox" prop:checked=move || auswahl.with(|a| a.contains(&id)) on:change=move |ev| { let an = event_target_checked(&ev); auswahl.update(|a| { a.retain(|x| *x != id); if an { a.push(id) } }) }/>
            <span>{format!("{}: {}", z.fach, z.titel)}{z.freigegeben.then_some(" (sehen schon alle)")}</span></label> }
    }).collect_view().into_any() })
}

#[component]
fn Admin() -> impl IntoView {
    let einladungen = lade::<Vec<Einladung>>("/api/einladungen");
    let konten = lade::<Vec<Konto>>("/api/konten");
    let ki = lade::<KiStatus>("/api/ki");
    let (link, passwort_link, fehler) = (RwSignal::new(None::<String>), RwSignal::new(None::<(String, String)>), RwSignal::new(String::new()));
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    let auswahl = RwSignal::new(Vec::<i64>::new());
    let einladen = move |_| spawn_local(async move {
        match sende::<Einladung>("POST", "/api/einladungen", &auswahl.get_untracked()).await { Ok(e) => { link.set(e.link); einladungen.neu(); } Err(e) => fehler.set(e) }
    });
    view! {
        <p class="fehler" role="alert">{fehler}</p>
        <div class="zettel">
            <h2>"KI-Rechner"</h2>
            {ki.zeige(|k| view! {
                <p>{if k.bereit { "✓ Die KI ist bereit.".to_string() } else { k.meldung }}</p>
                <p class="leise">{format!("Offene Aufträge: {}", k.wartend)}</p>
            })}
        </div>
        <div class="zettel">
            <h2>"Link zum Einladen"</h2>
            <p>"Welche Lernzettel bekommt man mit dem Link?"</p>
            <ZettelWahl zettel auswahl/>
            <button on:click=einladen>"Link erstellen"</button>
            <p class="leise">"Ein Link gilt 7 Tage und für höchstens 35 Personen. Wer schon ein Konto hat, kann ihn auch benutzen."</p>
            {move || link.get().map(|l| view! { <ZeigeLink link=l/> })}
            {einladungen.zeige(move |l| l.into_iter().map(|e| {
                let id = e.id;
                let wahl = RwSignal::new(e.zettel.clone());
                let stand = RwSignal::new("");
                let vorbei = (e.gueltig_bis as f64) * 1000.0 < js_sys::Date::now();
                let namen = move || { let w = wahl.get(); zettel.wert.with(|z| match z { Some(Ok(z)) => z.iter().filter(|z| w.contains(&z.id)).map(|z| z.titel.clone()).collect::<Vec<_>>().join(", "), _ => String::new() }) };
                view! { <div class="zeile">
                    <span>{move || { let n = namen(); if n.is_empty() { "Keine Zettel ausgewählt".into() } else { n } }}<br/><span class="leise">{format!("{} von {} genutzt · {} {}", e.genutzt, e.hoechstens, if vorbei { "abgelaufen am" } else { "gültig bis" }, datum(e.gueltig_bis))}</span>
                        <details><summary>"Zettel ändern"</summary><ZettelWahl zettel auswahl=wahl/>
                            <button class="alt klein" on:click=move |_| spawn_local(async move { match sende::<()>("PUT", &format!("/api/einladungen/{id}"), &wahl.get_untracked()).await { Ok(()) => stand.set("Gespeichert ✓"), Err(e) => fehler.set(e) } })>"Speichern"</button>
                            <span class="leise" role="status">{stand}</span></details></span>
                    {if e.gesperrt { view! { <span class="schild">"gesperrt"</span> }.into_any() } else if vorbei { ().into_any() } else {
                        view! { <Sicher text="Sperren" tu=move |()| spawn_local(async move { let _ = sende::<()>("DELETE", &format!("/api/einladungen/{id}"), &()).await; link.set(None); einladungen.neu(); })/> }.into_any() }}
                </div> }
            }).collect_view())}
        </div>
        <div class="zettel">
            <h2>"Konten"</h2>
            {move || passwort_link.get().map(|(n, l)| view! { <p>"Neues Passwort für " <strong>{n}</strong> ", einmalig, 24 Stunden gültig:"</p> <ZeigeLink link=l/> })}
            {konten.zeige(move |l| l.into_iter().map(|k| {
                let (id, name) = (k.id, StoredValue::new(k.name.clone()));
                view! { <div class="zeile">
                    <span>{k.name}<br/><span class="leise">{format!("seit {}", datum(k.seit))}</span></span>
                    {if k.admin { view! { <span class="schild">"Admin"</span> }.into_any() } else { view! { <span>
                        <button class="alt klein" on:click=move |_| spawn_local(async move {
                            match sende::<NeuerLink>("POST", &format!("/api/konten/{id}/passwort"), &()).await { Ok(l) => passwort_link.set(Some((name.get_value(), l.link))), Err(e) => fehler.set(e) }
                        })>"Passwort-Link"</button>
                        <Sicher text="Löschen" tu=move |()| spawn_local(async move { let _ = sende::<()>("DELETE", &format!("/api/konten/{id}"), &()).await; konten.neu(); })/>
                    </span> }.into_any() }}
                </div> }
            }).collect_view())}
        </div>
    }
}
