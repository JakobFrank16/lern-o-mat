//! Lernzettel erstellen: Angaben, Fotos, Text prüfen, Themen prüfen, Fortschritt. Dazu die Aufschriebe.
use crate::{bild, konto::{SchulFelder, Sicher}, netz::*};
use gemeinsam::anfragen::{Anfrage, AusAnfrage, klasse_aus, themen_vorschlag};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::HashSet;

pub const FAECHER: &[&str] = &["Deutsch", "Mathematik", "Englisch", "Französisch", "Latein", "Spanisch", "Biologie", "Chemie", "Physik", "NwT", "Informatik", "Geographie", "Geschichte", "Gemeinschaftskunde", "Wirtschaft", "Religion", "Ethik", "Musik", "Kunst", "Sport"];

/// Regler mit festen Stellungen: ziehen, antippen oder Pfeiltasten.
#[component]
pub fn Regler(stellung: RwSignal<usize>, stufen: &'static [&'static str], name: &'static str) -> impl IntoView {
    let n = stufen.len();
    let bahn = NodeRef::<leptos::html::Div>::new();
    // Wo der Finger aufsetzte und wohin er den Griff gerade zieht.
    let (start, zug) = (StoredValue::new(None::<i32>), RwSignal::new(None::<f64>));
    let ort = move |x: i32| bahn.get_untracked().map_or(0.0, |b| { let r = b.get_bounding_client_rect(); ((f64::from(x) - r.left()) / r.width().max(1.0) * n as f64 - 0.5).clamp(0.0, (n - 1) as f64) });
    let lage_jetzt = move || zug.get_untracked().unwrap_or(stellung.get_untracked() as f64);
    let lage = move || zug.get().unwrap_or(stellung.get() as f64);
    let lass_los = move || { start.set_value(None); zug.set(None); };
    view! { <div class="regler" class:zieht=move || zug.get().is_some() node_ref=bahn role="slider" tabindex="0" aria-label=name
        aria-valuemin="0" aria-valuemax=n - 1 aria-valuenow=move || stellung.get() aria-valuetext=move || stufen[stellung.get()] style=format!("--n:{n}")
        on:pointerdown=move |ev| if ev.button() == 0 { start.set_value(Some(ev.client_x())); if let Some(b) = bahn.get_untracked() { let _ = b.set_pointer_capture(ev.pointer_id()); } }
        on:pointermove=move |ev| if let Some(s) = start.get_value() && (zug.with_untracked(Option::is_some) || (ev.client_x() - s).abs() > 4) {
            // An jeder Stellung einmal ticken.
            let neu = ort(ev.client_x());
            if neu.round() != lage_jetzt().round() { crate::glas::tick() }
            zug.set(Some(neu));
        }
        on:pointerup=move |ev| if start.get_value().is_some() { stellung.set(ort(ev.client_x()).round() as usize); lass_los() }
        on:pointercancel=move |_| lass_los()
        on:keydown=move |ev| {
            let jetzt = stellung.get_untracked();
            let neu = match ev.key().as_str() { "ArrowLeft" | "ArrowDown" => jetzt.saturating_sub(1), "ArrowRight" | "ArrowUp" => (jetzt + 1).min(n - 1), "Home" => 0, "End" => n - 1, _ => return };
            ev.prevent_default();
            stellung.set(neu);
        }>
        <i class="tropfen" style=("transform", move || format!("translateX({}%)", lage() * 100.0))></i>
        {stufen.iter().enumerate().map(|(i, s)| view! { <span class:an=move || lage().round() as usize == i>{*s}</span> }).collect_view()}
    </div> }
}

const UMFANG: &[&str] = &["Kurz", "Mittel", "Ausführlich"];

/// Regler für den Umfang mit einem Satz, was er bedeutet.
#[component]
pub fn UmfangRegler(stellung: RwSignal<usize>) -> impl IntoView {
    view! {
        <p><strong>"Wie ausführlich soll der Lernzettel sein?"</strong></p>
        <Regler stellung stufen=UMFANG name="Umfang des Lernzettels"/>
        <p class="leise">{move || ["Das Wichtigste in etwa 3 Schritten je Thema.", "Jedes Thema in 4 bis 5 Schritten erklärt.", "Jedes Thema genau erklärt, in 6 bis 8 Schritten."][stellung.get()]}</p>
    }
}

pub fn umfang_aus(stellung: usize) -> Umfang { [Umfang::Kurz, Umfang::Mittel, Umfang::Lang][stellung] }

/// Themen aus dem Textfeld: eins je Zeile, ohne Aufzählungszeichen.
pub fn themen_aus(t: &str) -> Vec<String> { t.lines().map(|z| z.trim().trim_start_matches(['-', '*', '•']).trim().to_string()).filter(|z| !z.is_empty()).collect() }

/// `von`: Nummer der Lernzettel-Anfrage, deren Angaben schon eingetragen sein sollen, sonst 0.
#[component]
pub fn Neu(von: i64) -> impl IntoView {
    if von > 0 { lade::<Anfrage>(format!("/api/anfragen/{von}")).zeige(|a| view! { <Formular von=Some(a)/> }).into_any() } else { view! { <Formular von=None/> }.into_any() }
}

#[component]
fn Formular(von: Option<Anfrage>) -> impl IntoView {
    let anfrage = von.as_ref().map(|a| a.kurz.id);
    let material = von.as_ref().map_or(0, |a| a.material.len());
    let mitnehmen = RwSignal::new(material > 0);
    let internet = RwSignal::new(anfrage.is_some() && material == 0);
    let bilder = RwSignal::new(true);
    let laufend = lade::<Vec<Vorhaben>>("/api/vorhaben");
    let ki = lade::<KiStatus>("/api/ki");
    let seiten = lade::<Vec<Seite_>>("/api/seiten");
    let fach = RwSignal::new(von.as_ref().map(|a| a.kurz.fach.clone()).or_else(|| gemerkt("fach")).unwrap_or_else(|| "Deutsch".into()));
    let fremdes_fach = fach.get_untracked();
    let fremdes_fach = (!FAECHER.contains(&fremdes_fach.as_str())).then_some(fremdes_fach);
    let klasse = RwSignal::new(von.as_ref().and_then(|a| klasse_aus(&a.kurz.klasse)).map(|k| k.to_string()).or_else(|| gemerkt("klasse")).unwrap_or_else(|| "10".into()));
    let vorgabe = von.as_ref().map(|a| themen_vorschlag(&a.kurz.titel, &a.beschreibung).join("\n")).unwrap_or_default();
    let (werk, themen, umfang) = (RwSignal::new(String::new()), RwSignal::new(vorgabe), RwSignal::new(1usize));
    let (schule, recherche) = (SchulFelder::gemerkt(), RwSignal::new(true));
    let (auswahl, fehler, laeuft, info) = (RwSignal::new(HashSet::<i64>::new()), RwSignal::new(String::new()), RwSignal::new(false), RwSignal::new(String::new()));

    let liste_foto = move |ev: web_sys::Event| {
        let Some(f) = bild::dateien(&ev).into_iter().next() else { return };
        info.set("Themenliste wird gelesen …".into());
        spawn_local(async move {
            let r = async {
                let id: i64 = sende_bild("/api/themenliste", &bild::verkleinere(&f, bild::HEFT).await?).await?;
                for _ in 0..150 {
                    if let Some(t) = hole::<Option<Vec<String>>>(&format!("/api/themenliste/{id}")).await? { return Ok(t); }
                    gloo_timers::future::TimeoutFuture::new(2000).await;
                }
                Err("Der KI-Rechner antwortet nicht. Tippe die Themen ein.".to_string())
            }.await;
            let _ = info.try_set(match r {
                Ok(t) => { let _ = themen.try_update(|x| *x = [x.trim(), &t.join("\n")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")); "Themen übernommen. Prüfe sie kurz.".into() }
                Err(e) => e,
            });
        });
    };
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        laeuft.set(true);
        fehler.set(String::new());
        if anfrage.is_none() { merke("fach", &fach.get_untracked()); merke("klasse", &klasse.get_untracked()); }
        let (land, schulart) = schule.schule();
        spawn_local(async move {
            let a = NeuesVorhaben {
                fach: fach.get_untracked(), klasse: klasse.get_untracked().parse().unwrap_or(10), werk: werk.get_untracked(),
                umfang: umfang_aus(umfang.get_untracked()),
                themen: themen_aus(&themen.get_untracked()),
                automatisch: false, seiten: auswahl.get_untracked().into_iter().collect(),
                internet: internet.get_untracked(), bilder: bilder.get_untracked(), fotos: true, recherche: recherche.get_untracked(), land, schulart, pfad: None,
                schreiber: Schreiber::Lokal,
            };
            let r = match anfrage {
                Some(n) => sende::<i64>("POST", &format!("/api/anfragen/{n}/erstellen"), &AusAnfrage { angaben: a, material: mitnehmen.get_untracked() }).await,
                None => sende::<Vorhaben>("POST", "/api/vorhaben", &a).await.map(|v| v.id),
            };
            match r { Ok(v) => gehe(&format!("/vorhaben/{v}")), Err(e) => { fehler.set(e); laeuft.set(false); } }
        });
    };
    view! {
        {move || laufend.wert.get().and_then(Result::ok).filter(|l| anfrage.is_none() && !l.is_empty()).map(|l| view! { <div class="zettel"><h2>"Laufende Aufträge"</h2>{l.into_iter().map(|v| view! {
            <a class="zeile" href=format!("#/vorhaben/{}", v.id)><span>{format!("{} vom {}", v.angaben.fach, datum(v.erstellt))}<br/><span class="leise">{v.schritt.clone()}</span></span><span class="schild">{phase_text(v.phase)}</span></a>
        }).collect_view()}</div> })}
        <form class="zettel" on:submit=los>
            <h1>"Lernzettel erstellen"</h1>
            {von.map(|a| view! { <div class="box"><p><strong>{format!("Aus der Anfrage „{}“", a.kurz.titel)}</strong><br/><span class="leise">{a.kurz.nutzer.map(|n| format!("von {}", n.1))}</span></p>
                <p class="abschrift">{a.beschreibung}</p>
                <p class="leise">"Titel und Stichpunkte stehen unten schon bei den Themen. An die KI geht nur, was du unten eingibst."</p>
                {(material > 0).then(|| view! { <label class="wahl"><input type="checkbox" bind:checked=mitnehmen/><span>{if material == 1 { "1 Seite Material mitnehmen".to_string() } else { format!("{material} Seiten Material mitnehmen") }}<br/><span class="leise">"Wird abgelesen wie Fotos deiner Aufschriebe."</span></span></label> })}
            </div> })}
            <label class="wahl"><input type="checkbox" class="schalter" role="switch" bind:checked=internet/><span><strong>"Zusätzlich zu meinen Aufschrieben Informationen aus dem Internet nutzen?"</strong></span></label>
            <p class="leise">{move || if internet.get() { "Ja: Deine Aufschriebe gehen vor. Was fehlt, sucht die App im Bildungsplan und auf geprüften Fachseiten, zur Not bei Wikipedia. Ins Internet gehen nur Suchwörter zum Thema. Du kannst die Fotos auch weglassen, dann kommt alles aus dem Internet." } else { "Nein: Nur was in deinen Aufschrieben steht, kommt in den Lernzettel." }}</p>
            <label class="wahl"><input type="checkbox" class="schalter" role="switch" bind:checked=bilder/><span><strong>"Bilder aus dem Internet zur Veranschaulichung zeigen?"</strong></span></label>
            <p class="leise">{move || if bilder.get() { "Ja: Muss man etwas genau sehen, zum Beispiel das Herz, kommen bis zu 2 fertige Bilder je Thema aus Wikipedia dazu. Am Text ändert das nichts." } else { "Nein: Der Lernzettel bekommt keine Bilder aus dem Internet." }}</p>
            {move || ki.wert.get().and_then(Result::ok).map(|k| {
                let eigener = k.anbieter.iter().any(|a| a.name == "Eigener KI-Rechner");
                let claude = k.schreiber != Schreiber::Lokal;
                let warnung = if !eigener && !k.hefte_cloud { Some("Fotos lassen sich gerade nicht ablesen: Der eigene KI-Rechner ist nicht eingerichtet.".to_string()) }
                    else if claude && k.claude_heute.0 >= k.claude_heute.1 { Some(format!("Heute sind schon {} Lernzettel mit Claude entstanden. Warte bis morgen oder stell auf die lokale KI um.", k.claude_heute.0)) }
                    else if claude { k.claude.clone().filter(|f| !f.is_empty()).map(|f| format!("Claude ist gerade nicht bereit: {f} Der Lernzettel wartet dann.")) } else { None };
                view! {
                    <p class="leise">"Es schreibt: " <strong>{k.schreiber.name()}</strong> ". " <a href="#/admin/ki">"Ändern"</a></p>
                    <p class=if k.hefte_cloud { "warnung" } else { "leise" }>{if k.hefte_cloud { "Deine Fotos gehen zum Lesen an den Cloud-Dienst." } else { "Deine Fotos liest nur der eigene KI-Rechner. Er muss dafür an sein." }}
                        {claude.then_some(" Den abgelesenen Text bekommt Claude.")}{(claude && material > 0).then_some(" Das Material aus der Anfrage nicht: Themen damit schreibt die lokale KI.")}</p>
                    {warnung.map(|w| view! { <p class="warnung">{w}</p> })}
                }
            })}
            {schule.ohne_klasse()}
            <label for="fach">"Fach"</label>
            <select id="fach" on:change=move |ev| { fach.set(event_target_value(&ev)); auswahl.set(HashSet::new()); }>
                {fremdes_fach.map(|f| view! { <option selected=true>{f}</option> })}
                {FAECHER.iter().map(|f| view! { <option selected=fach.with_untracked(|x| x == f)>{*f}</option> }).collect_view()}
            </select>
            <label for="klasse">"Klasse"</label>
            <select id="klasse" on:change=move |ev| klasse.set(event_target_value(&ev))>
                {(5..=13).map(|k| view! { <option value=k.to_string() selected=klasse.with_untracked(|x| *x == k.to_string())>{format!("Klasse {k}")}</option> }).collect_view()}
            </select>
            <Show when=move || matches!(fach.get().as_str(), "Deutsch" | "Englisch" | "Französisch" | "Latein" | "Spanisch")>
                <label for="werk">"Lektüre (falls ihr eine lest)"</label>
                <input id="werk" placeholder="Der gute Mensch von Sezuan" bind:value=werk/>
                <p class="leise">"Damit erkennt die App die Namen der Figuren. Nachgeschlagen wird nur der Titel."</p>
            </Show>
            <label for="themen">"Themen vom Lehrer (eins pro Zeile)"</label>
            <textarea id="themen" rows="4" placeholder="Leer lassen, dann findet die App die Themen selbst" bind:value=themen></textarea>
            <p class="leise">{move || if themen.with(|t| themen_aus(t).is_empty()) { "Die App liest deine Aufschriebe und findet selbst heraus, zu welchen Themen sie gehören. Dafür schlägt sie einzelne Fachwörter bei Wikipedia nach. Ganze Sätze gehen nie ins Internet." } else { "Nur diese Themen kommen in den Lernzettel. Die App sucht dazu alles aus deinen Aufschrieben heraus und schlägt dafür einzelne Fachwörter bei Wikipedia nach. Sie sagt dir, was übrig bleibt und wozu nichts da ist." }}</p>
            <label for="liste">"Oder ein Foto der Themenliste"</label>
            <input id="liste" type="file" accept="image/*" on:change=liste_foto/>
            <p class="leise" role="status">{info}</p>
            <UmfangRegler stellung=umfang/>
            {move || seiten.wert.get().and_then(Result::ok).map(|l| l.into_iter().filter(|s| s.fach == fach.get()).collect::<Vec<_>>()).filter(|l| !l.is_empty()).map(|l| {
                let alle: HashSet<i64> = l.iter().map(|s| s.id).collect();
                view! { <details><summary>{format!("Schon abgelesene Seiten mitnehmen ({} da)", l.len())}</summary>
                    <button type="button" class="alt klein" on:click=move |_| auswahl.set(alle.clone())>"Alle auswählen"</button>
                    {l.into_iter().map(|s| { let id = s.id; view! { <label class="wahl"><input type="checkbox" prop:checked=move || auswahl.with(|a| a.contains(&id)) on:change=move |ev| { let an = event_target_checked(&ev); auswahl.update(|a| { if an { a.insert(id); } else { a.remove(&id); } }) }/>
                        <span>{format!("Seite {} ({}): {}", s.nummer, datum(s.erstellt), anfang(&s.text.unwrap_or_default()))}</span></label> } }).collect_view()}
                </details> }
            })}
            <Show when=move || !internet.get()><label class="wahl"><input type="checkbox" bind:checked=recherche/><span>"Mit Bildungsplan und Fachquellen vergleichen"<br/><span class="leise">"Zeigt Widersprüche und was laut Bildungsplan fehlt. Am Inhalt ändert das nichts."</span></span></label></Show>
            <p class="fehler" role="alert">{fehler}</p>
            <button disabled=laeuft>{move || if laeuft.get() { "Einen Moment …" } else { "Weiter zu den Fotos" }}</button>
        </form>
        <a class="knopf alt" href="#/aufschriebe">"Meine Aufschriebe ansehen"</a>
    }
}

use gemeinsam::Seite as Seite_;

fn anfang(t: &str) -> String { let z = t.lines().map(|z| z.trim_matches(['#', '*', ' ', '-'])).find(|z| !z.is_empty()).unwrap_or("(leer)"); if z.chars().count() > 50 { z.chars().take(48).chain(['…']).collect() } else { z.into() } }

fn phase_text(p: Phase) -> &'static str {
    match p { Phase::Hochladen => "Fotos fehlen", Phase::Lesen => "liest ab", Phase::Pruefen => "Text prüfen", Phase::Zuordnen => "ordnet zu", Phase::Themen => "Themen prüfen", Phase::Erstellen => "schreibt", Phase::Fertig => "fertig" }
}

fn weiter(id: i64, schritt: &'static str, g: Geladen<Vorhaben>, fehler: RwSignal<String>) {
    spawn_local(async move { match sende::<()>("POST", &format!("/api/vorhaben/{id}/{schritt}"), &()).await { Ok(()) => { fehler.set(String::new()); g.neu() } Err(e) => fehler.set(e) } });
}

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Vorhaben>(format!("/api/vorhaben/{id}"));
    let fehler = RwSignal::new(String::new());
    // Während die KI arbeitet, regelmäßig nachsehen. Beim Prüfen nicht, sonst gingen Eingaben verloren.
    let lebt = StoredValue::new(());
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(3000).await;
            if lebt.try_get_value().is_none() { break; }
            if g.wert.with_untracked(|w| matches!(w, Some(Ok(v)) if matches!(v.phase, Phase::Lesen | Phase::Zuordnen | Phase::Erstellen) || (v.phase == Phase::Fertig && v.offen))) { g.neu(); }
        }
    });
    g.zeige(move |v| {
        let leere = v.seiten.iter().filter(|s| s.fehler.is_some()).count();
        let probleme = !v.fehler.is_empty() || leere > 0;
        let kopf = format!("{}, Klasse {}", v.angaben.fach, v.angaben.klasse);
        let innen = match v.phase {
            Phase::Hochladen => view! { <Hochladen v=v.clone() g fehler/> }.into_any(),
            Phase::Pruefen => view! { <Pruefen v=v.clone() g fehler/> }.into_any(),
            Phase::Themen => view! { <Themen v=v.clone() g fehler/> }.into_any(),
            // Darunter steht, was nicht geklappt hat.
            Phase::Fertig if v.zettel.is_none() => ().into_any(),
            Phase::Fertig => view! { <div class="zettel"><h1>"Fertig"</h1><p>{if v.angaben.internet { "Der Inhalt kommt auch aus dem Internet. Vergleiche ihn mit dem, was ihr im Unterricht gemacht habt. " } else { "Prüfe die Inhalte kurz mit deinem Heft. " }}"Danach kannst du den Lernzettel freigeben."</p>
                {v.offen.then(|| view! { <p class="leise" role="status">{if v.schritt.is_empty() { "Grafiken, Tipps und Probearbeiten kommen nach und nach dazu.".to_string() } else { v.schritt.clone() }}</p> })}</div> }.into_any(),
            p => view! { <div class="zettel"><h1>{match p { Phase::Lesen => "Deine Seiten werden abgelesen", Phase::Zuordnen => "Deine Aufschriebe werden sortiert", _ => "Dein Lernzettel wird geschrieben" }}</h1>
                <p role="status">{if v.schritt.is_empty() { "Gleich geht es los …".to_string() } else { v.schritt.clone() }}</p>
                {(p == Phase::Erstellen).then(|| { let n = v.themen.iter().filter(|t| t.geht(v.angaben.internet)).count(); view! { <div class="balken"><i style=format!("width:{}%", 100 * v.kapitel.len() / n.max(1))></i></div><p class="leise">{format!("{} von {n} Themen fertig", v.kapitel.len())}</p> } })}
                <p class="leise">"Du kannst die App schließen. Es läuft im Hintergrund weiter."</p></div> }.into_any(),
        };
        view! {
            <p class="leise">{kopf}</p>
            {innen}
            {matches!(v.phase, Phase::Erstellen | Phase::Fertig).then(|| view! { <Bescheid v=v.clone()/> })}
            {v.anfrage.map(|(a, t)| view! { <div class="zettel"><h2>"Aus einer Anfrage"</h2><p>{format!("„{t}“")}</p><a class="knopf alt" href=format!("#/anfrage/{a}")>{if v.zettel.is_some() { "Zur Anfrage: freigeben und verknüpfen" } else { "Zur Anfrage" }}</a></div> })}
            {v.pfad.map(|p| view! { <div class="zettel"><h2>"Dein Lernpfad ist bereit"</h2><a class="knopf" href=format!("#/pfad/{p}")>"Lernpfad öffnen"</a></div> })}
            {v.zettel.map(|z| view! { <div class="zettel"><h2>"Dein Lernzettel"</h2><ul>{v.kapitel.iter().map(|k| view! { <li>{k.clone()}</li> }).collect_view()}</ul><a class="knopf" href=format!("#/zettel/{z}")>"Lernzettel öffnen"</a></div> })}
            {probleme.then(|| view! { <div class="zettel"><h2>"Nicht geklappt"</h2>
                {v.seiten.iter().filter_map(|s| s.fehler.clone().map(|f| format!("Seite {}: {f}", s.nummer))).chain(v.fehler.clone()).map(|f| view! { <p>{f}</p> }).collect_view()}
                <button class="alt" on:click=move |_| weiter(id, "nochmal", g, fehler)>"Noch einmal versuchen"</button></div> })}
            <p class="fehler" role="alert">{fehler}</p>
            {(v.phase != Phase::Fertig || v.offen || v.zettel.is_none()).then(|| view! { <Sicher text=if v.phase == Phase::Fertig && v.zettel.is_some() { "Rest abbrechen" } else if v.phase == Phase::Fertig { "Auftrag löschen" } else { "Erstellen abbrechen" } frage="Wirklich abbrechen?" klasse="alt weg" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/vorhaben/{id}"), &()).await { Ok(()) => gehe(&v.zettel.map_or("/neu".into(), |z| format!("/zettel/{z}"))), Err(e) => fehler.set(e) } })/> })}
        }
    })
}

/// Was beim Sortieren auffiel: Themen ohne Aufschriebe, Stellen ohne Thema, doppelt Eingetipptes.
#[component]
fn Bescheid(v: Vorhaben) -> impl IntoView {
    let netz = v.angaben.internet;
    // Ganz ohne Aufschriebe ist klar, dass alles aus dem Internet kommt.
    let leer: Vec<String> = if v.seiten.is_empty() { vec![] } else { v.themen.iter().filter(|t| t.seiten.is_empty()).map(|t| format!("„{}“", t.titel)).collect() };
    let doppelt: Vec<String> = ohne_doppelte(&v.angaben.themen).1.into_iter().map(|t| format!("„{t}“")).collect();
    if leer.is_empty() && doppelt.is_empty() && v.uebrig.is_empty() { return ().into_any(); }
    view! { <div class="zettel"><h2>"Gut zu wissen"</h2>
        {(!leer.is_empty()).then(|| view! { <p><strong>"Dazu steht nichts in deinen Aufschrieben: "</strong>{leer.join(", ")}". "{match (netz, leer.len()) { (true, 1) => "Dieses Thema kommt nur aus dem Internet.", (true, _) => "Diese Themen kommen nur aus dem Internet.", (false, 1) => "Dieses Thema fehlt deshalb im Lernzettel.", _ => "Diese Themen fehlen deshalb im Lernzettel." }}</p> })}
        {(!v.uebrig.is_empty()).then(|| view! { <p><strong>"Das passt zu keinem Thema und ist nicht im Lernzettel:"</strong></p><ul>{v.uebrig.iter().map(|(n, w)| view! { <li>{format!("Seite {n}: {w}")}</li> }).collect_view()}</ul> })}
        {(!doppelt.is_empty()).then(|| view! { <p><strong>"Stand doppelt in deiner Liste: "</strong>{doppelt.join(", ")}". Im Lernzettel kommt es nur einmal vor."</p> })}
    </div> }.into_any()
}

#[component]
fn Hochladen(v: Vorhaben, g: Geladen<Vorhaben>, fehler: RwSignal<String>) -> impl IntoView {
    let (id, netz, themen) = (v.id, v.angaben.internet, !v.themen.is_empty());
    let (da, gesamt, laeuft) = (RwSignal::new(v.seiten.len()), RwSignal::new(0usize), RwSignal::new(false));
    let gescheitert = StoredValue::new_local(Vec::<web_sys::File>::new());
    let offen = RwSignal::new(0usize);
    let lade_hoch = move |dateien: Vec<web_sys::File>| {
        if dateien.is_empty() || laeuft.get_untracked() { return; }
        laeuft.set(true);
        fehler.set(String::new());
        gesamt.set(da.get_untracked() + dateien.len());
        spawn_local(async move {
            let mut uebrig = vec![];
            for f in dateien {
                let r = match bild::verkleinere(&f, bild::HEFT).await {
                    Err(e) => { let _ = fehler.try_set(e); continue; }
                    Ok(b) => {
                        let mut r = sende_bild::<i64>(&format!("/api/vorhaben/{id}/foto"), &b).await;
                        for pause in [1000, 4000] { if r.is_ok() { break; } gloo_timers::future::TimeoutFuture::new(pause).await; r = sende_bild::<i64>(&format!("/api/vorhaben/{id}/foto"), &b).await; }
                        r
                    }
                };
                match r { Ok(_) => { let _ = da.try_update(|d| *d += 1); } Err(e) => { let _ = fehler.try_set(e); uebrig.push(f); } }
            }
            let _ = offen.try_set(uebrig.len());
            let _ = gescheitert.try_set_value(uebrig);
            let _ = laeuft.try_set(false);
        });
    };
    view! {
        <div class="zettel">
            <h1>"Fotos deiner Aufschriebe"</h1>
            <p class="leise">"So viele du willst. Die Fotos gehen verschlüsselt an deinen Server. Wer sie abliest, steht auf der Seite davor. Nach dem Ablesen werden sie gelöscht."</p>
            <label for="fotos">"Fotos aufnehmen oder auswählen"</label>
            <input id="fotos" type="file" accept="image/*" multiple disabled=laeuft on:change=move |ev| lade_hoch(bild::dateien(&ev))/>
            <p role="status">{move || if laeuft.get() { format!("Lade hoch: {} von {}", da.get(), gesamt.get()) } else { format!("{} Seiten dabei", da.get()) }}</p>
            <Show when=move || (offen.get() > 0) && !laeuft.get()><button class="alt" on:click=move |_| lade_hoch(gescheitert.try_get_value().unwrap_or_default())>{move || format!("{} Fotos erneut hochladen", offen.get())}</button></Show>
            <Show when=move || da.get() == 0><p class="leise">{match (netz, themen) { (true, true) => "Keine Aufschriebe da? Dann entsteht der Lernzettel nur aus dem Internet.", (true, false) => "Keine Aufschriebe da? Dann brich ab und gib Themen an, damit die App weiß, wonach sie suchen soll.", _ => "Keine Aufschriebe da? Dann brich ab und schalte „Informationen aus dem Internet“ ein." }}</p></Show>
            <button disabled=move || laeuft.get() || da.get() == 0 && !(netz && themen) on:click=move |_| weiter(id, "hochgeladen", g, fehler)>{move || if da.get() == 0 && netz && themen { "Ohne Fotos weiter" } else { "Alle Fotos sind da" }}</button>
        </div>
    }
}

#[component]
fn Pruefen(v: Vorhaben, g: Geladen<Vorhaben>, fehler: RwSignal<String>) -> impl IntoView {
    let id = v.id;
    let werk = v.angaben.werk.clone();
    view! {
        <div class="zettel">
            <h1>"Stimmt der Text?"</h1>
            <p>"Die KI hat deine Seiten abgelesen. Tippe auf farbige Stellen, um sie zu prüfen. Danach läuft alles von allein."</p>
            <p><span class="stelle vorschlag">"Vorschlag"</span>" "<span class="stelle mehrdeutig">"mehrere Möglichkeiten"</span>" "<span class="stelle">"unbekannt"</span></p>
            {(!werk.is_empty()).then(|| view! { <Namen werk g/> })}
            <button on:click=move |_| weiter(id, "geprueft", g, fehler)>"Text passt, weiter"</button>
        </div>
        {v.seiten.into_iter().filter(|s| s.text.is_some()).map(|s| view! { <SeitenText s/> }).collect_view()}
        <button on:click=move |_| weiter(id, "geprueft", g, fehler)>"Text passt, weiter"</button>
    }
}

#[component]
fn Namen(werk: String, g: Geladen<Vorhaben>) -> impl IntoView {
    let pfad = StoredValue::new(format!("/api/werk?titel={}", js_sys::encode_uri_component(&werk)));
    let (text, info) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    spawn_local(async move { if let Ok(l) = hole::<Vec<String>>(&pfad.get_value()).await { let _ = text.try_set(l.join("\n")); } });
    view! { <details><summary>{format!("Namen und Begriffe zu „{werk}“")}</summary>
        <p class="leise">"Fehlt eine Figur? Schreib sie dazu, eine pro Zeile."</p>
        <textarea rows="6" aria-label="Namen und Begriffe" bind:value=text></textarea>
        <button class="alt" on:click=move |_| spawn_local(async move {
            let l: Vec<String> = text.get_untracked().lines().map(String::from).collect();
            match sende::<()>("PUT", &pfad.get_value(), &l).await { Ok(()) => { info.set("Gespeichert".into()); g.neu() } Err(e) => info.set(e) }
        })>"Speichern und neu prüfen"</button><p class="leise" role="status">{info}</p>
    </details> }
}

/// Text einer Seite mit markierten Stellen; jede Änderung wird gleich gespeichert.
#[component]
fn SeitenText(s: Seite_) -> impl IntoView {
    let id = s.id;
    let seite = RwSignal::new(s.clone());
    let (gewaehlt, bearbeiten, fehler, weg) = (RwSignal::new(None::<usize>), RwSignal::new(false), RwSignal::new(String::new()), RwSignal::new(false));
    let entwurf = RwSignal::new(String::new());
    let speichere = move |text: String| spawn_local(async move {
        match sende::<Seite_>("PUT", &format!("/api/seiten/{id}"), &serde_json::json!({"text": text})).await {
            Ok(mut n) => { n.nummer = seite.with_untracked(|s| s.nummer); gewaehlt.set(None); bearbeiten.set(false); fehler.set(String::new()); seite.set(n); }
            Err(e) => fehler.set(e),
        }
    });
    let ersetze = move |st: Stelle, neu: String| seite.with_untracked(|s| { let mut t = s.text.clone().unwrap_or_default(); if t.get(st.von..st.bis).is_some() { t.replace_range(st.von..st.bis, &neu); speichere(t); } });
    let stimmt = move |wort: String, formel: bool| spawn_local(async move {
        let _ = sende::<()>("POST", "/api/stimmt", &serde_json::json!({"wort": wort, "formel": formel})).await;
        speichere(seite.with_untracked(|s| s.text.clone().unwrap_or_default()));
    });
    let alle = move |_| seite.with_untracked(|s| {
        let mut t = s.text.clone().unwrap_or_default();
        for st in s.stellen.iter().rev().filter(|x| x.art == StellenArt::Vorschlag) { if t.get(st.von..st.bis).is_some() { t.replace_range(st.von..st.bis, &st.vorschlaege[0]); } }
        speichere(t);
    });
    view! { <Show when=move || !weg.get()><div class="zettel">
        <h2>{move || format!("Seite {}", seite.with(|s| s.nummer))}</h2>
        {move || if bearbeiten.get() { view! {
            <textarea rows="14" aria-label="Text der Seite" bind:value=entwurf></textarea>
            <button on:click=move |_| speichere(entwurf.get_untracked())>"Speichern"</button>
            <button class="alt" on:click=move |_| bearbeiten.set(false)>"Abbrechen"</button>
        }.into_any() } else {
            let s = seite.get();
            let t = s.text.clone().unwrap_or_default();
            let (mut teile, mut pos) = (vec![], 0);
            for (i, st) in s.stellen.iter().enumerate() {
                let (Some(vorher), Some(wort)) = (t.get(pos..st.von), t.get(st.von..st.bis)) else { continue };
                teile.push(vorher.to_string().into_any());
                let k = match st.art { StellenArt::Vorschlag => "stelle vorschlag", StellenArt::Mehrdeutig => "stelle mehrdeutig", StellenArt::Unbekannt => "stelle" };
                teile.push(view! { <button class=k on:click=move |_| gewaehlt.update(|g| *g = if *g == Some(i) { None } else { Some(i) })>{wort.to_string()}</button> }.into_any());
                if gewaehlt.get() == Some(i) {
                    let (st, w) = (st.clone(), wort.to_string());
                    let (formel, sw) = (st.formel, w.clone());
                    teile.push(view! { <span class="chips">
                        {st.vorschlaege.iter().map(|x| { let (st, x) = (st.clone(), x.clone()); let x2 = x.clone(); view! { <button on:click=move |_| ersetze(st.clone(), x.clone())>{format!("→ {x2}")}</button> } }).collect_view()}
                        <button class="alt" on:click=move |_| stimmt(sw.clone(), formel)>"Stimmt so"</button>
                    </span> }.into_any());
                }
                pos = st.bis;
            }
            teile.push(t[pos..].to_string().into_any());
            let vorschlaege = s.stellen.iter().filter(|x| x.art == StellenArt::Vorschlag).count();
            view! {
                <div class="abschrift">{teile}</div>
                {(!s.korrekturen.is_empty()).then(|| view! { <p class="leise">"Automatisch berichtigt: "{s.korrekturen.iter().map(|(a, b)| format!("{a} → {b}")).collect::<Vec<_>>().join(", ")}</p> })}
                {(vorschlaege > 0).then(|| view! { <button class="alt klein" on:click=alle>{format!("Alle {vorschlaege} Vorschläge übernehmen")}</button> })}
                <button class="alt klein" on:click=move |_| { entwurf.set(seite.with_untracked(|s| s.text.clone().unwrap_or_default())); bearbeiten.set(true); }>"Text bearbeiten"</button>
                <Sicher text="Seite löschen" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/seiten/{id}"), &()).await { Ok(()) => weg.set(true), Err(e) => fehler.set(e) } })/>
            }.into_any()
        }}
        <p class="fehler" role="alert">{fehler}</p>
    </div></Show> }
}

#[component]
fn Themen(v: Vorhaben, g: Geladen<Vorhaben>, fehler: RwSignal<String>) -> impl IntoView {
    let id = v.id;
    let themen = RwSignal::new(v.themen.iter().cloned().enumerate().collect::<Vec<(usize, Thema)>>());
    let naechste = StoredValue::new(v.themen.len());
    let seiten: Vec<(i64, u32, String)> = v.seiten.iter().filter_map(|s| s.text.as_ref().map(|t| (s.id, s.nummer, t.clone()))).collect();
    let nummern: Vec<(i64, u32)> = seiten.iter().map(|s| (s.0, s.1)).collect();
    let (n1, n2) = (StoredValue::new(nummern), seiten.clone());
    let nichts = v.themen.iter().all(|t| t.seiten.is_empty());
    let ohne = move || themen.with(|t| { let hat: HashSet<i64> = t.iter().flat_map(|t| t.1.seiten.clone()).collect(); n1.with_value(|n| n.iter().filter(|s| !hat.contains(&s.0)).map(|s| s.1.to_string()).collect::<Vec<_>>()) });
    let (hat_seiten, netz) = (!seiten.is_empty(), v.angaben.internet);
    let los = move |_| spawn_local(async move {
        let t: Vec<Thema> = themen.get_untracked().into_iter().map(|t| t.1).collect();
        match sende::<()>("POST", &format!("/api/vorhaben/{id}/themen"), &t).await { Ok(()) => { fehler.set(String::new()); g.neu() } Err(e) => fehler.set(e) }
    });
    view! {
        <div class="zettel"><h1>"Passen die Themen?"</h1>
            {(nichts && hat_seiten).then(|| view! { <p class="warnung">{if v.themen.is_empty() { "Die App konnte zu deinen Aufschrieben kein Thema finden. Trag es hier selbst ein." } else { "Zu deinen Themen hat die App in deinen Aufschrieben nichts gefunden. Ordne die Seiten selbst zu, oder ändere die Themen." }}</p> })}
            <p>"Jedes Thema wird ein Abschnitt in deinem Lernzettel. Tippe auf Seitenzahlen, um sie zuzuordnen."</p>
            {move || { let o = ohne(); (!o.is_empty()).then(|| view! { <p class="warnung">{format!("Noch keinem Thema zugeordnet: Seite {}", o.join(", "))}</p> }) }}
        </div>
        <For each={move || themen.get().into_iter().map(|t| t.0).collect::<Vec<_>>()} key=|k| *k children=move |k| {
            let finde = move |t: &Vec<(usize, Thema)>| t.iter().position(|x| x.0 == k);
            let titel = themen.with_untracked(|t| finde(t).map(|i| t[i].1.titel.clone()).unwrap_or_default());
            let hat = move |s: i64| themen.with(|t| finde(t).is_some_and(|i| t[i].1.seiten.contains(&s)));
            let leer = move || themen.with(|t| finde(t).is_some_and(|i| t[i].1.seiten.is_empty()));
            view! { <div class="zettel">
                <label for=format!("t{k}")>"Thema"</label>
                <input id=format!("t{k}") value=titel on:input=move |ev| themen.update(|t| if let Some(i) = finde(t) { t[i].1.titel = event_target_value(&ev) })/>
                <div class="chips">{n1.get_value().into_iter().map(|(s, n)| view! {
                    <button class=move || if hat(s) { "" } else { "alt" } aria-pressed=move || hat(s).to_string() on:click=move |_| themen.update(|t| if let Some(i) = finde(t) { let x = &mut t[i].1.seiten; if x.contains(&s) { x.retain(|y| *y != s) } else { x.push(s); x.sort() } })>{format!("Seite {n}")}</button>
                }).collect_view()}</div>
                <Show when=leer><p class="warnung">{if netz { "Keine passenden Aufschriebe. Dieser Abschnitt entsteht nur aus dem Internet." } else { "Keine passenden Aufschriebe. Ordne Seiten zu, sonst fehlt dieses Thema im Lernzettel." }}</p></Show>
                <button class="alt klein weg" on:click=move |_| themen.update(|t| t.retain(|x| x.0 != k))>"Thema entfernen"</button>
            </div> }
        }/>
        <button class="alt" on:click=move |_| { let k = naechste.get_value(); naechste.set_value(k + 1); themen.update(|t| t.push((k, Thema::default()))); }>"Thema hinzufügen"</button>
        <button disabled=move || themen.with(|t| !t.iter().any(|t| !t.1.titel.trim().is_empty())) on:click=los>{move || match themen.with(|t| t.iter().filter(|t| !t.1.titel.trim().is_empty()).count()) { 1 => "Lernzettel erstellen".to_string(), n => format!("Lernzettel mit {n} Themen erstellen") }}</button>
        {hat_seiten.then(|| view! { <div class="zettel"><h2>"Zum Nachsehen"</h2>{n2.into_iter().map(|(_, n, t)| view! { <details><summary>{format!("Seite {n}: {}", anfang(&t))}</summary><div class="abschrift">{t}</div></details> }).collect_view()}</div> })}
    }
}

#[component]
pub fn Aufschriebe() -> impl IntoView {
    lade::<Vec<Seite_>>("/api/seiten").zeige(|alle| {
        if alle.is_empty() { return view! { <div class="zettel"><h1>"Aufschriebe"</h1><p>"Hier sammelt sich der abgelesene Text deiner Hefte, nach Fächern geordnet. Nur du siehst ihn."</p></div> }.into_any(); }
        let mut faecher: Vec<String> = alle.iter().map(|s| s.fach.clone()).collect();
        faecher.dedup();
        view! { <h1>"Aufschriebe"</h1><p class="leise">"Nur du siehst diese Texte."</p>
            {faecher.into_iter().map(|f| view! { <details class="zettel"><summary>{format!("{f} ({} Seiten)", alle.iter().filter(|s| s.fach == f).count())}</summary>{alle.iter().filter(|s| s.fach == f).map(|s| view! { <SeitenText s=s.clone()/> }).collect_view()}</details> }).collect_view()}
        }.into_any()
    })
}
