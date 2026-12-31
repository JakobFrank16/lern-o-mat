//! Admin-Bereich: Anfragen, Lernzettel-Anfragen, Personengruppen, Freigaben, Links, Konten, KI und die Vorschau der Nutzeransicht. Nur für den Admin; der Server prüft das bei jeder Anfrage noch einmal.
use crate::{konto::{Sicher, ZeigeLink}, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Serialize;

const BEREICHE: [(&str, &str); 9] = [("anfragen", "Anfragen"), ("wuensche", "Lernzettel-Anfragen"), ("meldungen", "Meldungen"), ("gruppen", "Personengruppen"), ("freigaben", "Freigaben"), ("links", "Links"), ("ki", "KI"), ("sicherung", "Sicherung"), ("vorschau", "Nutzeransicht testen")];

/// Schickt eine Änderung und lädt danach neu.
fn tu<D: Serialize + 'static>(art: &'static str, pfad: String, daten: D, fehler: RwSignal<String>, danach: impl Fn() + 'static) {
    fehler.set(String::new());
    spawn_local(async move { match sende::<serde_json::Value>(art, &pfad, &daten).await { Ok(_) => danach(), Err(e) => { let _ = fehler.try_set(e); } } });
}

#[component]
pub fn Seite(bereich: String) -> impl IntoView {
    let post = expect_context::<crate::anfragen::Post>();
    let hier = BEREICHE.iter().map(|b| b.0).find(|b| *b == bereich).unwrap_or("anfragen");
    view! {
        <h1>"Verwaltung"</h1>
        <nav class="chips bereiche" aria-label="Bereiche der Verwaltung">{BEREICHE.map(|(b, t)| view! { <a class="knopf klein" class:alt=b != hier href=format!("#/admin/{b}") aria-current=(b == hier).then_some("page")>{t}{(b == "meldungen").then(|| view! { {move || crate::anfragen::zahl(post.da.with(|n| n.meldungen))} })}</a> }).collect_view()}</nav>
        {(hier != "sicherung").then(|| view! { <SicherungFehlt/> })}
        {match hier { "wuensche" => view! { <crate::anfragen::Alle/> }.into_any(), "meldungen" => view! { <crate::melden::Meldungen/> }.into_any(), "gruppen" => view! { <Gruppen/> }.into_any(), "freigaben" => view! { <Freigaben/> }.into_any(), "links" => view! { <Links/> }.into_any(), "ki" => view! { <KiSeite/> }.into_any(), "sicherung" => view! { <Sicherung/> }.into_any(), "vorschau" => view! { <crate::vorschau::Auswahl/> }.into_any(), _ => view! { <Personen/> }.into_any() }}
    }
}

/// Einträge zum Ankreuzen.
fn wahl(liste: Vec<(i64, String)>, auswahl: RwSignal<Vec<i64>>) -> impl IntoView {
    liste.into_iter().map(|(id, text)| view! { <label class="wahl"><input type="checkbox" prop:checked=move || auswahl.with(|a| a.contains(&id))
        on:change=move |ev| { let an = event_target_checked(&ev); auswahl.update(|a| { a.retain(|x| *x != id); if an { a.push(id) } }) }/><span>{text}</span></label> }).collect_view()
}

// ── Anfragen und Konten ───────────────────────────────────────────────────

#[component]
fn Personen() -> impl IntoView {
    let konten = lade::<Vec<Konto>>("/api/konten");
    let gruppen = lade::<Vec<Gruppe>>("/api/gruppen");
    let (fehler, passwort_link) = (RwSignal::new(String::new()), RwSignal::new(None::<(String, String)>));
    let anfrage = move |k: Konto| {
        let (id, auswahl) = (k.id, RwSignal::new(Vec::<i64>::new()));
        let entscheide = move |annehmen: bool| tu("POST", format!("/api/konten/{id}/anfrage"), Entscheidung { annehmen, gruppen: auswahl.get_untracked() }, fehler, move || { konten.neu(); gruppen.neu(); });
        view! { <div class="eintrag">
            <p><strong>{k.name}</strong><br/><span class="leise">{format!("{} · {}", k.email, datum(k.seit))}</span></p>
            {(!k.nachricht.is_empty()).then(|| view! { <p class="box abschrift">{k.nachricht}</p> })}
            {move || gruppen.wert.get().and_then(Result::ok).filter(|g| !g.is_empty()).map(|g| view! { <p>"In welche Gruppen?"<br/><span class="leise">"Schon freigegebene Zettel kommen dadurch nicht von selbst dazu."</span></p>{wahl(g.into_iter().map(|g| (g.id, g.name)).collect(), auswahl)} })}
            <div class="leiste"><button class="klein" on:click=move |_| entscheide(true)>"Annehmen"</button><Sicher text="Ablehnen" frage="Wirklich? Die Anfrage wird gelöscht." tu=move |()| entscheide(false)/></div>
        </div> }
    };
    let konto = move |k: Konto| {
        let (id, name, gesperrt) = (k.id, StoredValue::new(k.name.clone()), k.stand == KontoStand::Gesperrt);
        let in_gruppen = move || gruppen.wert.with(|g| match g { Some(Ok(g)) => g.iter().filter(|g| g.nutzer.contains(&id)).map(|g| g.name.clone()).collect::<Vec<_>>().join(", "), _ => String::new() });
        let sperre = move |zu: bool| tu("PUT", format!("/api/konten/{id}/gesperrt"), zu, fehler, move || konten.neu());
        view! { <div class="eintrag">
            <p><strong>{k.name}</strong>{gesperrt.then(|| view! { " "<span class="schild">"gesperrt"</span> })}{k.admin.then(|| view! { " "<span class="schild">"Admin"</span> })}<br/>
                <span class="leise">{(!k.email.is_empty()).then(|| format!("{} · ", k.email))}{format!("seit {}", datum(k.seit))}{move || { let g = in_gruppen(); (!g.is_empty()).then(|| format!(" · {g}")) }}</span></p>
            {(!k.admin).then(|| view! { <div class="leiste">
                {if gesperrt { view! { <button class="alt klein" on:click=move |_| sperre(false)>"Entsperren"</button> }.into_any() } else { view! {
                    <button class="alt klein" on:click=move |_| spawn_local(async move {
                        match sende::<NeuerLink>("POST", &format!("/api/konten/{id}/passwort"), &()).await { Ok(l) => passwort_link.set(Some((name.get_value(), l.link))), Err(e) => fehler.set(e) }
                    })>"Passwort-Link"</button>
                    <Sicher text="Sperren" tu=move |()| sperre(true)/> }.into_any() }}
                <Sicher text="Löschen" frage="Wirklich? Der Lernstand geht verloren." tu=move |()| tu("DELETE", format!("/api/konten/{id}"), (), fehler, move || konten.neu())/>
            </div> })}
        </div> }
    };
    view! {
        <p class="fehler" role="alert">{fehler}</p>
        {konten.zeige(move |l| {
            let (offen, rest): (Vec<_>, Vec<_>) = l.into_iter().partition(|k| k.stand == KontoStand::Wartet);
            view! {
                <div class="zettel"><h2>{if offen.is_empty() { "Anfragen".to_string() } else { format!("Anfragen ({})", offen.len()) }}</h2>
                    {offen.is_empty().then(|| view! { <p class="leise">"Keine offenen Anfragen. Mitschüler können auf der Anmeldeseite Zugang anfragen."</p> })}
                    {offen.into_iter().map(anfrage).collect_view()}</div>
                <div class="zettel"><h2>"Konten"</h2>
                    {move || passwort_link.get().map(|(n, l)| view! { <p>"Neues Passwort für " <strong>{n}</strong> ", einmalig, 24 Stunden gültig:"</p> <ZeigeLink link=l/> })}
                    {rest.into_iter().map(konto).collect_view()}</div>
            }
        })}
    }
}

// ── Gruppen ───────────────────────────────────────────────────────────────

#[component]
fn Gruppen() -> impl IntoView {
    let (gruppen, konten) = (lade::<Vec<Gruppe>>("/api/gruppen"), lade::<Vec<Konto>>("/api/konten"));
    let (neu, dabei, fehler) = (RwSignal::new(String::new()), RwSignal::new(Vec::<i64>::new()), RwSignal::new(String::new()));
    let personen = move || konten.wert.get().and_then(Result::ok).map(|k| k.into_iter().filter(|k| !k.admin && k.stand != KontoStand::Wartet).map(|k| (k.id, k.name)).collect::<Vec<_>>());
    let anlegen = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        fehler.set(String::new());
        spawn_local(async move {
            let r = match sende::<i64>("POST", "/api/gruppen", &neu.get_untracked()).await { Ok(id) => sende::<()>("PUT", &format!("/api/gruppen/{id}/nutzer"), &dabei.get_untracked()).await, Err(e) => Err(e) };
            match r { Ok(()) => { neu.set(String::new()); dabei.set(vec![]); } Err(e) => { let _ = fehler.try_set(e); } }
            gruppen.neu();
        });
    };
    view! {
        <p class="leise">"Mit Gruppen wählst du beim Freigeben mehrere Personen auf einmal aus. Eine Person darf in mehreren Gruppen sein. Ändert sich eine Gruppe, bleiben schon freigegebene Zettel, wie sie sind."</p>
        <form class="zettel" on:submit=anlegen>
            <h2>"Neue Gruppe"</h2>
            <label for="gruppe">"Name"</label>
            <input id="gruppe" required maxlength="60" placeholder="Team 1" bind:value=neu/>
            {move || personen().filter(|p| !p.is_empty()).map(|p| view! { <details><summary>{move || match dabei.with(Vec::len) { 0 => "Personen auswählen".into(), 1 => "1 Person ausgewählt".to_string(), n => format!("{n} Personen ausgewählt") }}</summary>{wahl(p, dabei)}</details> })}
            <button>"Gruppe anlegen"</button>
            <p class="fehler" role="alert">{fehler}</p>
        </form>
        {gruppen.zeige(move |l| l.into_iter().map(|g| {
            let id = g.id;
            let (name, mitglieder, stand) = (RwSignal::new(g.name.clone()), RwSignal::new(g.nutzer.clone()), RwSignal::new(""));
            let zahl = g.nutzer.len();
            view! { <div class="zettel">
                <h2>{g.name}</h2>
                <p class="leise">{if zahl == 1 { "1 Person".to_string() } else { format!("{zahl} Personen") }}{let drin = g.nutzer; move || personen().map(|p| p.into_iter().filter(|p| drin.contains(&p.0)).map(|p| p.1).collect::<Vec<_>>().join(", ")).filter(|t| !t.is_empty()).map(|t| format!(": {t}"))}</p>
                <details><summary>"Personen ändern"</summary>
                    {move || personen().map(|k| {
                        if k.is_empty() { view! { <p class="leise">"Es gibt noch keine anderen Konten."</p> }.into_any() } else { wahl(k, mitglieder).into_any() } })}
                    <button class="alt klein" on:click=move |_| tu("PUT", format!("/api/gruppen/{id}/nutzer"), mitglieder.get_untracked(), fehler, move || { stand.set("Gespeichert ✓"); gruppen.neu(); })>"Speichern"</button>
                    <span class="leise" role="status">{stand}</span></details>
                <details><summary>"Umbenennen oder löschen"</summary>
                    <input aria-label="Name der Gruppe" maxlength="60" bind:value=name/>
                    <button class="alt klein" on:click=move |_| tu("PUT", format!("/api/gruppen/{id}"), name.get_untracked(), fehler, move || gruppen.neu())>"Umbenennen"</button>
                    <Sicher text="Gruppe löschen" frage="Wirklich? Freigegebene Zettel bleiben sichtbar." tu=move |()| tu("DELETE", format!("/api/gruppen/{id}"), (), fehler, move || gruppen.neu())/></details>
                <a class="knopf alt" href="#/admin/freigaben">"Einzelne Teile freigeben"</a>
            </div> }
        }).collect_view())}
    }
}

// ── Freigaben ─────────────────────────────────────────────────────────────

fn teil_text(t: Option<Teil>) -> &'static str { match t { Some(Teil::Lesen) => "Lernzettel", Some(Teil::Quiz) => "Quiz", Some(Teil::Probe) => "Probearbeit", None => "Alles" } }

#[component]
fn Freigaben() -> impl IntoView {
    let (alle, gruppen, zettel) = (lade::<Vec<Freigabe>>("/api/freigaben"), lade::<Vec<Gruppe>>("/api/gruppen"), lade::<Vec<ZettelKurz>>("/api/zettel"));
    let (gruppe, welcher, fehler) = (RwSignal::new(None::<i64>), RwSignal::new(None::<i64>), RwSignal::new(String::new()));
    let ganz = RwSignal::new(None::<Zettel>);
    let offen = RwSignal::new(None::<i64>);
    Effect::new(move |_| {
        let Some(z) = welcher.get() else { ganz.set(None); return };
        spawn_local(async move { match hole::<Zettel>(&format!("/api/zettel/{z}")).await { Ok(x) if welcher.try_get_untracked() == Some(Some(z)) => ganz.set(Some(x)), Ok(_) => {} Err(e) => { let _ = fehler.try_set(e); } } });
    });
    // Schalter für einen Teil: an, solange eine geltende Freigabe da ist.
    let schalter = move |g: i64, z: i64, art: Teil, probe: Option<i64>, text: String| {
        let da = move || alle.wert.with(|a| match a { Some(Ok(a)) => a.iter().find(|f| f.gruppe == Some(g) && f.zettel == z && f.art == Some(art) && f.probe == probe && f.zurueck.is_none()).map(|f| f.id), _ => None });
        view! { <label class="wahl"><input type="checkbox" class="schalter" role="switch" prop:checked=move || da().is_some() on:change=move |ev| {
            match (event_target_checked(&ev), untrack(da)) {
                (true, _) => tu("POST", "/api/freigaben".into(), NeueFreigabe { gruppe: g, zettel: z, art, probe }, fehler, move || alle.neu()),
                (false, Some(id)) => tu("DELETE", format!("/api/freigaben/{id}"), (), fehler, move || alle.neu()),
                _ => {}
            }
        }/><span>{text}</span></label> }
    };
    let zurueck = move |f: &Freigabe| {
        let (id, z) = (f.id, f.zettel);
        let (art, pfad, daten) = match f.weg {
            FreigabeWeg::Gruppe | FreigabeWeg::Personen => ("DELETE", format!("/api/freigaben/{id}"), serde_json::Value::Null),
            FreigabeWeg::Link => ("DELETE", format!("/api/einladungen/{id}/zettel/{z}"), serde_json::Value::Null),
            FreigabeWeg::Alle => ("PUT", format!("/api/zettel/{z}/freigabe"), serde_json::json!({"freigegeben": false})),
        };
        move |()| tu(art, pfad.clone(), daten.clone(), fehler, move || alle.neu())
    };
    let waehle = |s: RwSignal<Option<i64>>| move |ev| s.set(event_target_value(&ev).parse().ok());
    view! {
        <div class="zettel">
            <h2>"Einzelne Teile freigeben"</h2>
            <p class="leise">"Einen ganzen Zettel gibst du schneller in seinem Fach frei: Halte ihn dort unter „Zettel“ länger gedrückt."</p>
            <label for="fgruppe">"Gruppe"</label>
            <select id="fgruppe" on:change=waehle(gruppe)><option value="">"Bitte wählen"</option>
                {move || gruppen.wert.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|g| view! { <option value=g.id.to_string()>{g.name}</option> }).collect_view()}</select>
            {move || gruppen.wert.with(|g| matches!(g, Some(Ok(g)) if g.is_empty())).then(|| view! { <p class="leise">"Lege zuerst unter „Personengruppen“ eine Gruppe an."</p> })}
            <label for="fzettel">"Lernzettel"</label>
            <select id="fzettel" on:change=waehle(welcher)><option value="">"Bitte wählen"</option>
                {move || zettel.wert.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|z| view! { <option value=z.id.to_string()>{format!("{}: {}", z.fach, z.titel)}</option> }).collect_view()}</select>
            {move || gruppe.get().zip(ganz.get()).map(|(g, z)| { let id = z.kurz.id; view! {
                <p><strong>"Was darf die Gruppe sehen?"</strong></p>
                {schalter(g, id, Teil::Lesen, None, "Lernzettel lesen".into())}
                {(z.kurz.fragen > 0).then(|| schalter(g, id, Teil::Quiz, None, "Quiz".into()))}
                {z.probearbeiten.into_iter().map(|p| schalter(g, id, Teil::Probe, Some(p.id), format!("{}Probearbeit: {}", if p.schwer { "Schwere " } else { "" }, p.titel))).collect_view()}
                <p class="leise">"Gilt sofort, für die Personen, die jetzt in der Gruppe sind. Der Lernpfad braucht Lernzettel und Quiz. Wer einen Zettel neu bekommt, fängt bei null an, auch wenn er ihn früher schon hatte."</p>
                {z.kurz.freigegeben.then(|| view! { <p class="warnung">"Dieser Lernzettel ist für alle Konten freigegeben. Einzelne Schalter wirken erst, wenn du das unten zurücknimmst."</p> })}
            } })}
            <p class="fehler" role="alert">{fehler}</p>
        </div>
        {move || offen.get().map(|id| view! { <crate::freigabe::FreigabeBlatt id zu=move |neu: bool| { offen.set(None); if neu { alle.neu() } }/> })}
        {alle.zeige(move |l| {
            let (jetzt, frueher): (Vec<_>, Vec<_>) = l.into_iter().partition(|f| f.zurueck.is_none());
            view! {
                <div class="zettel"><h2>"Wer sieht was?"</h2>
                    {jetzt.is_empty().then(|| view! { <p class="leise">"Noch nichts freigegeben."</p> })}
                    {jetzt.into_iter().map(|f| { let weg = zurueck(&f); let n = f.personen.len(); view! { <div class="eintrag">
                        <p><strong>{f.titel}</strong>" "<span class="schild">{teil_text(f.art)}</span><br/><span class="leise">{f.ziel}{f.erstellt.map(|e| format!(" · seit {}", datum(e)))}{f.bearbeitet.map(|b| format!(" · bearbeitet am {}", datum(b)))}" · aktiv"</span></p>
                        <details><summary>{if n == 1 { "1 Person".to_string() } else { format!("{n} Personen") }}</summary><p>{if n == 0 { "Niemand".into() } else { f.personen.join(", ") }}</p></details>
                        <div class="leiste">{(f.weg == FreigabeWeg::Personen).then(|| { let z = f.zettel; view! { <button class="alt klein" on:click=move |_| offen.set(Some(z))>"Bearbeiten"</button> } })}<Sicher text="Zurücknehmen" tu=weg/></div>
                    </div> } }).collect_view()}</div>
                {(!frueher.is_empty()).then(|| view! { <div class="zettel"><details><summary>"Zurückgenommen"</summary>
                    {frueher.into_iter().map(|f| view! { <p class="leise">{format!("{} ({}) für {}: {} bis {}", f.titel, teil_text(f.art), f.ziel, f.erstellt.map(datum).unwrap_or_default(), f.zurueck.map(datum).unwrap_or_default())}</p> }).collect_view()}</details></div> })}
            }
        })}
    }
}

// ── Links ─────────────────────────────────────────────────────────────────

/// Lernzettel zum Ankreuzen.
#[component]
fn ZettelWahl(zettel: Geladen<Vec<ZettelKurz>>, auswahl: RwSignal<Vec<i64>>) -> impl IntoView {
    zettel.zeige(move |l| if l.is_empty() { view! { <p class="leise">"Es gibt noch keine Lernzettel."</p> }.into_any() } else {
        wahl(l.into_iter().map(|z| (z.id, format!("{}: {} ({}){}", z.fach, z.titel, zeitpunkt(z.erstellt), if z.freigegeben { " (sehen schon alle)" } else { "" }))).collect(), auswahl).into_any()
    })
}

#[component]
fn Links() -> impl IntoView {
    let einladungen = lade::<Vec<Einladung>>("/api/einladungen");
    let (link, fehler) = (RwSignal::new(None::<String>), RwSignal::new(String::new()));
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    let auswahl = RwSignal::new(Vec::<i64>::new());
    let einladen = move |_| spawn_local(async move {
        match sende::<Einladung>("POST", "/api/einladungen", &auswahl.get_untracked()).await { Ok(e) => { link.set(e.link); einladungen.neu(); } Err(e) => fehler.set(e) }
    });
    view! {
        <p class="fehler" role="alert">{fehler}</p>
        <div class="zettel">
            <h2>"Link zum Einladen"</h2>
            <p>"Welche Lernzettel bekommt man mit dem Link? Dazu gehören jeweils auch Quiz und Probearbeiten."</p>
            <ZettelWahl zettel auswahl/>
            <button on:click=einladen>"Link erstellen"</button>
            <p class="leise">"Wer den Link hat, bekommt ohne Anfrage ein Konto. Er gilt 7 Tage und für höchstens 35 Personen. Wer schon ein Konto hat, kann ihn auch benutzen. Wer einen Zettel neu bekommt, fängt bei null an, auch wenn er ihn früher schon hatte."</p>
            {move || link.get().map(|l| view! { <ZeigeLink link=l/> })}
            {einladungen.zeige(move |l| l.into_iter().map(|e| {
                let id = e.id;
                let wahl = RwSignal::new(e.zettel.clone());
                let stand = RwSignal::new("");
                let vorbei = (e.gueltig_bis as f64) * 1000.0 < js_sys::Date::now();
                let namen = move || { let w = wahl.get(); zettel.wert.with(|z| match z { Some(Ok(z)) => z.iter().filter(|z| w.contains(&z.id)).map(|z| z.titel.clone()).collect::<Vec<_>>().join(", "), _ => String::new() }) };
                view! { <div class="zeile">
                    <span>{format!("Link {id}: ")}{move || { let n = namen(); if n.is_empty() { "Keine Zettel ausgewählt".into() } else { n } }}<br/><span class="leise">{format!("{} von {} genutzt · {} {}", e.genutzt, e.hoechstens, if vorbei { "abgelaufen am" } else { "gültig bis" }, datum(e.gueltig_bis))}</span>
                        <details><summary>"Zettel ändern"</summary><ZettelWahl zettel auswahl=wahl/>
                            <button class="alt klein" on:click=move |_| tu("PUT", format!("/api/einladungen/{id}"), wahl.get_untracked(), fehler, move || stand.set("Gespeichert ✓"))>"Speichern"</button>
                            <span class="leise" role="status">{stand}</span></details></span>
                    {if e.gesperrt { view! { <span class="schild">"gesperrt"</span> }.into_any() } else if vorbei { ().into_any() } else {
                        view! { <Sicher text="Sperren" tu=move |()| tu("DELETE", format!("/api/einladungen/{id}"), (), fehler, move || { link.set(None); einladungen.neu(); })/> }.into_any() }}
                </div> }
            }).collect_view())}
        </div>
    }
}

// ── KI ────────────────────────────────────────────────────────────────────

fn zweck_text(z: &str) -> &str {
    match z { "lesen" => "Fotos ablesen", "themenliste" => "Themenliste lesen", "zuordnen" => "Themen zuordnen", "recherche" => "Recherche", "zettel" => "Lernzettel schreiben", "bebildern" => "Darstellungen und Beispiele", "bilder" => "Genaue Bilder", "anderesbild" => "Anderes Bild suchen", "malen" => "Notfall-Bilder malen", "ausfuehrlicher" | "kuerzer" => "Länge der Stichpunkte", "hilfen" => "Tipps zum Quiz", "probearbeit" => "Probearbeiten schreiben", "korrektur" => "Arbeiten bewerten", "chat" => "Chat", z => z }
}

/// Die PCs mit KI. Ein neuer verbindet sich mit einem Code, der einmal gilt.
#[component]
fn KiPcs() -> impl IntoView {
    let pcs = lade::<Vec<KiPc>>("/api/ki/pcs");
    let (code, fehler) = (RwSignal::new(None::<KiCode>), RwSignal::new(String::new()));
    // Solange der Code dasteht, zeigt die Liste von selbst, wenn der PC da ist.
    if let Ok(t) = set_interval_with_handle(move || if code.with_untracked(Option::is_some) { pcs.neu() }, std::time::Duration::from_secs(5)) { on_cleanup(move || t.clear()); }
    let hole_code = move |_| { fehler.set(String::new()); spawn_local(async move { match sende("POST", "/api/ki/pcs", &()).await { Ok(c) => code.set(Some(c)), Err(e) => fehler.set(e) } }); };
    view! {
        <div class="zettel">
            <h2>"KI-Rechner"</h2>
            {pcs.zeige(move |l| if l.is_empty() { view! { <p class="leise">"Noch kein PC verbunden."</p> }.into_any() } else { l.into_iter().map(|p| {
                let pfad = StoredValue::new(format!("/api/ki/pcs/{}", p.id));
                view! { <div class="zeile"><div><strong>{p.name}</strong><br/><span class="leise">{if p.verbunden { "✓ Verbunden" } else { "Aus oder nicht verbunden" }}</span></div>
                    <Sicher text="Entfernen" frage="Wirklich entfernen?" tu=move |()| tu("DELETE", pfad.get_value(), (), fehler, move || pcs.neu())/></div> }
            }).collect_view().into_any() })}
            {move || code.get().map(|c| view! {
                <p>"Starte auf dem PC " <code>"make ki-verbinden"</code> " und gib dort diesen Code ein:"</p>
                <p class="pccode">{c.code}</p>
                <p class="leise">{format!("Gilt {} Minuten und nur einmal. Gib ihn niemandem weiter.", c.minuten)}</p>
            })}
            <p class="fehler" role="alert">{fehler}</p>
            <button class="alt" on:click=hole_code>{move || if code.with(Option::is_some) { "Neuer Code" } else { "PC verbinden" }}</button>
        </div>
    }
}

#[component]
fn KiSeite() -> impl IntoView {
    view! { <WerSchreibt/> <Malen/> <KiPcs/> <KiZahlen/> }
}

/// Feste Wahl für alle neuen Lernzettel. Gilt sofort.
#[component]
fn WerSchreibt() -> impl IntoView {
    let fehler = RwSignal::new(String::new());
    lade::<KiStatus>("/api/ki").zeige(move |k| {
        let jetzt = Schreiber::ALLE.iter().position(|s| *s == k.schreiber).unwrap_or(0);
        let (stellung, gespeichert) = (RwSignal::new(jetzt), StoredValue::new(jetzt));
        Effect::new(move |_| {
            let neu = stellung.get();
            if neu == gespeichert.get_value() { return; }
            fehler.set(String::new());
            spawn_local(async move { match sende::<()>("PUT", "/api/ki/schreiber", &Schreiber::ALLE[neu]).await {
                Ok(()) => { let _ = gespeichert.try_set_value(neu); }
                Err(e) => { let _ = fehler.try_set(e); if let Some(alt) = gespeichert.try_get_value() { let _ = stellung.try_set(alt); } }
            } });
        });
        let (cloudflare, claude) = (k.anbieter.iter().any(|a| a.name == "Cloudflare"), k.claude.clone().filter(|f| !f.is_empty()));
        view! { <div class="zettel">
            <h2>"Wer schreibt neue Lernzettel?"</h2>
            <crate::erstellen::Regler stellung stufen=&["Lokale KI", "Claude Sonnet", "Claude Opus"] name="Welche KI neue Lernzettel schreibt"/>
            {move || match Schreiber::ALLE[stellung.get()] {
                Schreiber::Lokal => view! { <p class="leise">{if cloudflare { "Kostenlos auf dem eigenen KI-Rechner. Ist er aus, wartet der Lernzettel. Cloudflare ist nur für Chat und Korrekturen da." } else { "Kostenlos auf dem eigenen KI-Rechner." }}</p> }.into_any(),
                s => view! {
                    <p class="leise">{if s == Schreiber::Opus { "Opus ist gründlicher, braucht aber mehr von deinem Claude-Limit als Sonnet. " } else { "Sonnet ist schnell und reicht meistens. " }}"Claude läuft über dein Claude-Abo auf dem KI-Rechner. Der muss dafür an sein."</p>
                    <p class="leise">"An Anthropic gehen Themen, Klasse, Texte aus dem Internet und der abgelesene Text deiner Aufschriebe. Fotos, Material von Mitschülern, weitere Quizfragen und Probearbeiten bleiben bei der lokalen KI."</p>
                    <p class="leise">{format!("In den letzten 24 Stunden: {} von höchstens {} Lernzetteln mit Claude.", k.claude_heute.0, k.claude_heute.1)}</p>
                    {claude.clone().map(|f| view! { <p class="warnung">{format!("Claude ist gerade nicht bereit: {f}")}</p> })}
                }.into_any(),
            }}
            <p class="fehler" role="alert">{fehler}</p>
        </div> }
    })
}

/// Bilder malen ist der Notfall und bleibt aus, bis der Admin es erlaubt.
#[component]
fn Malen() -> impl IntoView {
    let fehler = RwSignal::new(String::new());
    lade::<KiStatus>("/api/ki").zeige(move |k| k.malen.map(|an| {
        let an = RwSignal::new(an);
        let um = move |ev| { let neu = event_target_checked(&ev); fehler.set(String::new()); spawn_local(async move { let r = sende::<()>("PUT", "/api/ki/malen", &neu).await; let _ = an.try_set(neu == r.is_ok()); if let Err(e) = r { let _ = fehler.try_set(e); } }) };
        view! { <div class="zettel"><h2>"Notfall-Bilder"</h2>
            <label class="wahl"><input type="checkbox" class="schalter" role="switch" prop:checked=an on:change=um/><span>"Gibt es kein fertiges Bild, darf die KI eins malen"</span></label>
            <p class="leise">"Zuerst sucht die App immer ein echtes. Ein gemaltes prüft dein KI-Rechner fünfmal, beim kleinsten Zweifel wirft er es weg. Danach entscheidest du. Vorher sieht es niemand."</p>
            <p class="leise">"Nur du als Admin kannst das einschalten und Bilder annehmen. Cloudflare malt höchstens 6 am Tag aus der kostenlosen Menge. Dorthin geht nur, was zu malen ist, zum Beispiel „human eye“."</p>
            <p class="fehler" role="alert">{fehler}</p></div> }
    }))
}

// ── Sicherung ─────────────────────────────────────────────────────────────

/// Wie alt die letzte Sicherung ist, in Tagen. Ohne Sicherung zählt das Einrichten.
fn sicherung_alt(s: &SicherungStand) -> i64 { ((js_sys::Date::now() / 1000.0) as i64 - s.letzte.unwrap_or(s.seit)) / 86400 }

/// Hinweis auf den anderen Seiten der Verwaltung, sonst merkt es niemand.
#[component]
fn SicherungFehlt() -> impl IntoView {
    let g = lade::<SicherungStand>("/api/sicherung");
    move || g.wert.get().and_then(Result::ok).filter(|s| s.eingerichtet && sicherung_alt(s) >= SICHERUNG_WARNEN).map(|s| view! { <p class="warnung">{format!("Seit {} Tagen gab es keine Sicherung. ", sicherung_alt(&s))}<a href="#/admin/sicherung">"Ansehen"</a></p> })
}

#[component]
fn Sicherung() -> impl IntoView {
    let g = lade::<SicherungStand>("/api/sicherung");
    let (neu, fehler) = (RwSignal::new(None::<(SicherungNeu, i64)>), RwSignal::new(String::new()));
    // Solange der Code dasteht, zeigt die Seite von selbst, wenn der PC da ist.
    if let Ok(t) = set_interval_with_handle(move || if neu.with_untracked(Option::is_some) { g.neu() }, std::time::Duration::from_secs(5)) { on_cleanup(move || t.clear()); }
    let hole_code = move |wieder: bool| { fehler.set(String::new()); spawn_local(async move { match sende("POST", "/api/sicherung", &wieder).await { Ok(c) => { let _ = neu.try_set(Some((c, (js_sys::Date::now() / 1000.0) as i64))); g.neu() } Err(e) => { let _ = fehler.try_set(e); } } }); };
    view! { <div class="zettel"><h2>"Sicherung auf deinem PC"</h2>
        <p>"Einmal am Tag holt sich dein PC eine verschlüsselte Kopie von allem: Lernzettel, Bilder, Konten und Fortschritt. Geht auf dem Server etwas kaputt, ist nichts verloren."</p>
        {g.zeige(move |s| { let alt = sicherung_alt(&s); view! {
            {s.eingerichtet.then(|| match s.letzte {
                Some(l) => view! { <p><strong>{if alt < SICHERUNG_WARNEN { "✓ " } else { "" }}"Letzte Sicherung: "</strong>{format!("{}, {} MB", datum(l), format!("{:.1}", (s.groesse as f64 / 1e6).max(0.1)).replace('.', ","))}</p> }.into_any(),
                None => view! { <p><strong>"Noch keine Sicherung."</strong></p> }.into_any(),
            })}
            {(s.eingerichtet && alt >= SICHERUNG_WARNEN).then(|| view! { <p class="warnung">{format!("Seit {alt} Tagen kam nichts an. War dein PC aus? Sonst starte auf dem PC: make sicherung-jetzt")}</p> })}
            {(!s.eingerichtet || !s.verbunden).then(|| view! { <button on:click=move |_| hole_code(false)>"PC verbinden"</button> })}
            {s.verbunden.then(|| view! { <p class="leise">"✓ Ein PC ist verbunden."</p><button class="alt" on:click=move |_| hole_code(false)>"Anderen PC verbinden"</button>
                <Sicher text="Keine Sicherungen mehr" frage="Wirklich? Dein PC bekommt dann nichts mehr." klasse="alt weg" tu=move |()| tu("DELETE", "/api/sicherung".into(), (), fehler, move || { neu.set(None); g.neu() })/> })}
            {s.eingerichtet.then(|| view! { <Sicher text="Code zum Öffnen verloren" frage="Neuen machen? Alte Sicherungen gehen weiter nur mit dem alten Code auf." klasse="alt" tu=move |()| hole_code(true)/> })}
        } })}
        <p class="fehler" role="alert">{fehler}</p>
        {move || neu.get().map(|(n, seit)| { let da = g.wert.with(|w| matches!(w, Some(Ok(s)) if s.letzte.is_some_and(|l| l >= seit))); view! {
            {(!n.wiederherstellen.is_empty()).then(|| view! { <div style="margin-top:16px" class="warnung"><p>"Schreib diesen Code auf Papier und leg ihn gut weg. Nur mit ihm lässt sich eine Sicherung öffnen. Er steht nur jetzt hier."</p><p class="pccode lang">{n.wiederherstellen.clone()}</p></div> })}
            {if da { view! { <p role="status"><strong>"✓ Dein PC ist verbunden, und die erste Sicherung ist da."</strong></p> }.into_any() } else { view! { <p>"Starte auf deinem PC im Ordner vom Lern-O-Mat " <code>"make sicherung-einrichten"</code> " und gib dort diesen Code ein:"</p>
            <p class="pccode">{n.code}</p><p class="leise">{format!("Gilt {} Minuten und nur einmal.", n.minuten)}</p> }.into_any() }}
        } })}
        <p class="leise">"Wer die Datei und den Code auf dem Papier hat, kann alles lesen, auch den Fortschritt deiner Mitschüler. Bewahre beides getrennt auf."</p>
    </div> }
}

#[component]
fn KiZahlen() -> impl IntoView {
    let tausend = |n: i64| if n < 1000 { n.to_string() } else { format!("{} Tsd.", n / 1000) };
    lade::<KiStatus>("/api/ki").zeige(move |k| view! {
        <div class="zettel">
            <h2>"KI"</h2>
            {k.anbieter.is_empty().then(|| view! { <p class="warnung">"Es ist keine KI eingerichtet."</p> })}
            {k.anbieter.iter().map(|a| view! { <p><strong>{a.name.clone()}</strong><br/><span class="leise">{a.modell.clone()}</span><br/>{if a.meldung.is_empty() { "✓ Bereit".to_string() } else { a.meldung.clone() }}</p> }).collect_view()}
            <p class="leise">{format!("Offene Aufträge: {}", k.wartend)}</p>
            <p class="leise">{if k.hefte_cloud { "Heftfotos und abgelesene Seiten gehen auch an den Cloud-Dienst." } else { "Heftfotos bleiben auf dem eigenen KI-Rechner. Abgelesene Seiten auch, außer Claude schreibt den Lernzettel." }}</p>
        </div>
        <div class="zettel">
            <h2>"Verbrauch"</h2>
            <p>{format!("Cloud in den letzten 24 Stunden: {} von höchstens {} Token", tausend(k.heute), tausend(k.grenze))}</p>
            {if k.verbrauch.is_empty() { view! { <p class="leise">"Noch keine Anfragen."</p> }.into_any() } else { view! { <div class="scroll"><table>
                <thead><tr><th>"Letzte 30 Tage"</th><th>"Anfragen"</th><th>"Fehler"</th><th>"Token hin"</th><th>"Token zurück"</th></tr></thead>
                <tbody>{k.verbrauch.iter().map(|v| view! { <tr><td>{zweck_text(&v.zweck).to_string()}<br/><span class="leise">{v.anbieter.clone()}</span></td><td>{v.anfragen}</td><td>{v.fehler}</td><td>{tausend(v.eingabe)}</td><td>{tausend(v.ausgabe)}</td></tr> }).collect_view()}</tbody>
            </table></div> }.into_any() }}
            <p class="leise">"Gezählt werden nur Mengen, nie Inhalte und nie, wer gefragt hat."</p>
        </div>
    })
}
