//! Vokabel- und Rechentrainer. Beide prüfen sofort in der App und kommen ohne KI aus.
use crate::{abfrage::Konfetti, figur::Figur, glas::{Symbol, kann_sprechen, sag, tick}, konto::Sicher, netz::*};
use gemeinsam::rechnen::{self, Rechenantwort, Rechenaufgabe, Rechenstand, Rechenstufe, Rechenthema};
use gemeinsam::vokabeln::{self, Richtung, SPRACHEN, Treffer, Vokabel, VokabelAntwort, VokabelKarte, VokabelListe, VokabelText};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::VecDeque;

pub fn zufall() -> u64 { (js_sys::Math::random() * 9e15) as u64 }

/// Was zu einem Lernzettel passt: Rechenthemen oder der Vokabeltrainer.
#[component]
pub fn Dazu(z: ZettelKurz) -> impl IntoView {
    let themen = rechnen::passende(&z.fach, &format!("{} {}", z.titel, z.kapitel.join(" ")));
    let sprache = SPRACHEN.contains(&z.fach.as_str());
    (sprache || !themen.is_empty()).then(|| view! { <div class="zettel"><h2>{if sprache { "Vokabeln" } else { "Rechnen üben" }}</h2>
        {if sprache { view! { <p class="leise">"Leg dir eine Liste an und übe in beide Richtungen."</p><a class="knopf alt" href="#/vokabeln">"Zum Vokabeltrainer"</a> }.into_any() } else {
            view! { <p class="leise">"Immer neue Zahlen, erst vorgerechnet, dann allein."</p>{themen.into_iter().map(|t| view! { <a class="zeile" href=format!("#/rechnen/{}", t.kuerzel)><span><strong>{t.name}</strong><br/><span class="leise">{t.regel}</span></span><Symbol name="vor"/></a> }).collect_view()} }.into_any() }}</div> })
}

// ── Vokabellisten ─────────────────────────────────────────────────────────

/// Kürzel der Sprache für die Stimme. Latein spricht kein Gerät.
fn stimme(fach: &str) -> &'static str { match fach { "Englisch" => "en", "Französisch" => "fr", "Spanisch" => "es", _ => "" } }
fn auf(r: Richtung, fach: &str) -> String { match r { Richtung::Deutsch => "Auf Deutsch".into(), Richtung::Fremd => format!("Auf {fach}") } }

#[component]
pub fn Vokabeln() -> impl IntoView {
    view! { <h1>"Vokabeln"</h1>
        {lade::<Vec<VokabelListe>>("/api/vokabeln").zeige(|l| view! {
            {l.is_empty().then(|| view! { <div class="zettel"><p>"Leg dir eine Liste an: das fremde Wort, dann =, dann das deutsche. Du übst erst das Erkennen, dann das Schreiben. Was nicht klappt, kommt öfter dran."</p></div> })}
            <a class="knopf" href="#/vokabeln/neu">"Neue Liste"</a>
            {l.chunk_by(|a, b| a.fach == b.fach).map(|f| view! { <h2 class="fach">{f[0].fach.clone()}</h2><div class="raster">{f.iter().map(|l| { let n = l.vokabeln.len(); view! { <a class="zettel" href=format!("#/vokabeln/{}", l.id)><h3>{l.titel.clone()}</h3>
                <div class="balken" role="img" aria-label=format!("{} von {n} sitzen", l.sitzt)><i style=format!("width:{}%", 100 * l.sitzt as usize / n.max(1))></i></div>
                <p class="leise">{format!("{} von {n} sitzen · {}", l.sitzt, if l.faellig == 0 { "heute fertig ✓".to_string() } else { format!("{} zum Üben", l.faellig) })}</p></a> } }).collect_view()}</div> }).collect_view()}
        })}
    }
}

#[component]
pub fn VokabelNeu(fach: String) -> impl IntoView { view! { <h1>"Neue Vokabelliste"</h1><div class="zettel"><VokabelForm da=None sprache=fach fertig=Callback::new(|id: i64| ersetze(&format!("/vokabeln/{id}")))/></div> } }

/// Titel, Sprache und die Vokabeln als Text. Aus einem Lernzettel lassen sich die Begriffe holen und dann verbessern.
#[component]
fn VokabelForm(da: Option<VokabelListe>, /// Was bei einer neuen Liste schon gewählt ist.
    #[prop(optional)] sprache: String, fertig: Callback<i64>) -> impl IntoView {
    let id = da.as_ref().map(|d| d.id);
    let (titel, fach) = (RwSignal::new(da.as_ref().map(|d| d.titel.clone()).unwrap_or_default()), RwSignal::new(da.as_ref().map(|d| d.fach.clone()).or(SPRACHEN.contains(&sprache.as_str()).then_some(sprache)).unwrap_or(SPRACHEN[0].into())));
    let (text, fehler) = (RwSignal::new(da.as_ref().map(|d| vokabeln::als_text(&d.vokabeln)).unwrap_or_default()), RwSignal::new(String::new()));
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    let hole_begriffe = move |z: i64| spawn_local(async move { match hole::<Zettel>(&format!("/api/zettel/{z}")).await {
        Ok(z) => {
            let zeilen: Vec<String> = z.kapitel.iter().flat_map(|k| &k.inhalt.begriffe).filter_map(|b| { let (w, t) = stichwort(b); Some(format!("{} = {t}", w?).replace("**", "")) }).collect();
            if zeilen.is_empty() { let _ = fehler.try_set("In diesem Lernzettel stehen keine Begriffe mit Übersetzung.".into()); return; }
            let _ = text.try_update(|t| { if !t.trim().is_empty() && !t.ends_with('\n') { t.push('\n'); } t.push_str(&zeilen.join("\n")); });
            let _ = titel.try_update(|t| if t.is_empty() { *t = z.kurz.titel });
        }
        Err(e) => { let _ = fehler.try_set(e); }
    } });
    let speichern = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let t = VokabelText { titel: titel.get_untracked(), fach: fach.get_untracked(), text: text.get_untracked() };
        spawn_local(async move {
            let r = match id { Some(i) => sende::<()>("PUT", &format!("/api/vokabeln/{i}"), &t).await.map(|()| i), None => sende::<i64>("POST", "/api/vokabeln", &t).await };
            match r { Ok(i) => fertig.run(i), Err(e) => { let _ = fehler.try_set(e); } }
        });
    };
    let gelesen = Memo::new(move |_| text.with(|t| vokabeln::lies(t)));
    view! { <form class="vokabel-form" on:submit=speichern>
        <label class="feld"><span>"Sprache"</span><select on:change=move |ev| fach.set(event_target_value(&ev))>{SPRACHEN.map(|s| view! { <option selected=move || fach.with_untracked(|f| f == s)>{s}</option> })}</select></label>
        <label class="feld"><span>"Name"</span><input maxlength="80" placeholder="Unit 3" prop:value=titel on:input=move |ev| titel.set(event_target_value(&ev))/></label>
        <label class="feld"><span>"Vokabeln, jede in einer eigenen Zeile"</span><textarea rows="9" autocapitalize="none" spellcheck="false" placeholder="house = Haus\nto run = rennen, laufen" prop:value=text on:input=move |ev| text.set(event_target_value(&ev))></textarea></label>
        <p class="leise" role="status">{move || gelesen.with(|(v, n)| match (v.len(), n.first()) { (0, None) => "Mehrere Lösungen trennst du mit Komma. Was in Klammern steht, muss man nicht schreiben.".to_string(), (k, None) => format!("{k} Vokabeln erkannt"), (k, Some(z)) => format!("{k} Vokabeln erkannt. Diese Zeile verstehe ich nicht: „{z}“") })}</p>
        {move || zettel.wert.get().and_then(Result::ok).map(|l| l.into_iter().filter(|z| z.lesen && fach.with(|f| *f == z.fach)).collect::<Vec<_>>()).filter(|l| !l.is_empty()).map(|l| view! { <details><summary>"Begriffe aus einem Lernzettel holen"</summary>
            {l.into_iter().map(|z| { let id = z.id; view! { <button type="button" class="alt klein" on:click=move |_| hole_begriffe(id)>{z.titel}</button> } }).collect_view()}<p class="leise">"Schau danach drüber: Manchmal steht dort eine Erklärung statt einer Übersetzung."</p></details> })}
        <p class="fehler" role="alert">{fehler}</p>
        <button disabled=move || gelesen.with(|g| g.0.is_empty() || !g.1.is_empty())>"Speichern"</button>
    </form> }
}

#[component]
pub fn VokabelSeite(id: i64) -> impl IntoView {
    let g = lade::<VokabelListe>(format!("/api/vokabeln/{id}"));
    let (aendern, fehler) = (RwSignal::new(false), RwSignal::new(String::new()));
    let weg = move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/vokabeln/{id}"), &()).await { Ok(()) => ersetze("/vokabeln"), Err(e) => { let _ = fehler.try_set(e); } } });
    g.zeige(move |l| {
        let sprache = stimme(&l.fach);
        let (n, spricht) = (l.vokabeln.len(), kann_sprechen(sprache));
        let da = StoredValue::new(l.clone());
        view! {
            <p class="leise">{l.fach.clone()}</p><h1>{l.titel.clone()}</h1>
            <p class="fehler" role="alert">{fehler}</p>
            {move || if aendern.get() { view! { <div class="zettel"><VokabelForm da=Some(da.get_value()) fertig=Callback::new(move |_| { aendern.set(false); g.neu(); })/><button type="button" class="alt" on:click=move |_| aendern.set(false)>"Abbrechen"</button></div> }.into_any() } else { let l = da.get_value(); view! {
                <div class="zettel"><div class="balken" role="img" aria-label=format!("{} von {n} sitzen", l.sitzt)><i style=format!("width:{}%", 100 * l.sitzt as usize / n.max(1))></i></div>
                    <p class="leise">{format!("{} von {n} sitzen in beide Richtungen", l.sitzt)}</p>
                    <a class="knopf haupt" href=format!("#/vokabel-ueben/{id}")>{if l.faellig == 0 { "Trotzdem üben".to_string() } else { format!("{} jetzt üben", l.faellig) }}</a>
                    {spricht.then(|| view! { <a class="knopf alt" href=format!("#/vokabel-ueben/{id}/hoeren")>"Hören und schreiben"</a> })}</div>
                <div class="zettel"><h2>{format!("{n} Vokabeln")}</h2><dl class="vokabeln">{l.vokabeln.into_iter().map(|v| { let wort = v.fremd.clone(); view! { <div><dt>{spricht.then(|| view! { <button type="button" class="rund" aria-label=format!("{} anhören", v.fremd) on:click=move |_| sag(&wort, sprache)><Symbol name="ton"/></button> })}{v.fremd.clone()}</dt><dd>{v.deutsch}</dd></div> } }).collect_view()}</dl>
                    <div class="leiste"><button type="button" class="alt klein" on:click=move |_| aendern.set(true)>"Ändern"</button><Sicher text="Liste löschen" tu=weg/></div></div> }.into_any() }}
        }
    })
}

/// Zeichen, die auf einer deutschen Tastatur fehlen.
fn sonderzeichen(fach: &str) -> &'static [&'static str] { match fach { "Französisch" => &["é", "è", "ê", "à", "â", "ç", "î", "ô", "ù", "û", "œ"], "Spanisch" => &["á", "é", "í", "ó", "ú", "ñ"], _ => &[] } }

/// Eine Runde über den ganzen Bildschirm. Falsches kommt am Ende noch einmal, bis es einmal stimmt.
#[component]
pub fn VokabelUeben(id: i64, hoeren: bool) -> impl IntoView {
    let liste = lade::<VokabelListe>(format!("/api/vokabeln/{id}"));
    let runde = RwSignal::new(None::<Vec<VokabelKarte>>);
    spawn_local(async move { if let Ok(r) = hole::<Vec<VokabelKarte>>(&format!("/api/vokabeln/{id}/runde")).await { let _ = runde.try_set(Some(r)); } });
    liste.zeige(move |l| {
        let l = StoredValue::new(l);
        move || runde.get().map(|r| {
            let l = l.get_value();
            let mut w = Wuerfel(zufall());
            // Nichts fällig oder nach Gehör: quer durch die Liste.
            let mut karten = if r.is_empty() || hoeren { let mut v = l.vokabeln.clone(); w.mische(&mut v); v.into_iter().take(10).map(|vokabel| VokabelKarte { vokabel, richtung: if hoeren || w.bis(2) == 0 { Richtung::Fremd } else { Richtung::Deutsch }, neu: false }).collect() } else { r };
            w.mische(&mut karten);
            view! { <Runde_ id fach=l.fach karten hoeren/> }
        })
    })
}

#[component]
fn Runde_(id: i64, fach: String, karten: Vec<VokabelKarte>, hoeren: bool) -> impl IntoView {
    let (gesamt, sprache) = (karten.len(), stimme(&fach));
    let spricht = kann_sprechen(sprache);
    let schlange = RwSignal::new(karten.into_iter().map(|k| (k, true)).collect::<VecDeque<_>>());
    let (geschafft, sofort, fehler) = (RwSignal::new(0usize), RwSignal::new(0usize), RwSignal::new(String::new()));
    let falsche = RwSignal::new(Vec::<Vokabel>::new());
    let nr = RwSignal::new(0u32);
    let fach = StoredValue::new(fach);
    let zurueck = move |_| ersetze(&format!("/vokabeln/{id}"));
    view! { <div class="lernraum assistent quiz vokabel-runde">
        <div class="assistent-kopf"><button type="button" class="glas rund" aria-label="Beenden" on:click=zurueck><Symbol name="zu"/></button>
            <div class="fortschritt" role="progressbar" aria-label="Fortschritt" aria-valuemin="0" aria-valuemax=gesamt aria-valuenow=geschafft><i style=move || format!("width:{}%", 100 * geschafft.get() / gesamt.max(1))></i></div>
            <span class="quiz-zahl">{move || format!("{}/{gesamt}", geschafft.get())}</span></div>
        <For each=move || [nr.get()] key=|n| *n children=move |_| {
            let Some((k, erstes)) = schlange.with_untracked(|s| s.front().cloned()) else { return view! {
                <div class="assistent-mitte"><div class="schritt training-ende">{(sofort.get_untracked() * 4 >= gesamt * 3).then(|| view! { <Konfetti/> })}<Figur pose="jubelt"/><h1>"Runde geschafft!"</h1><p>{format!("{} von {gesamt} wusstest du sofort.", sofort.get_untracked())}</p>
                    {falsche.with_untracked(|f| (!f.is_empty()).then(|| view! { <div class="zettel"><h2>"Diese kommen bald wieder"</h2><dl class="vokabeln">{f.iter().map(|v| view! { <div><dt>{v.fremd.clone()}</dt><dd>{v.deutsch.clone()}</dd></div> }).collect_view()}</dl></div> }))}</div></div>
                <div class="assistent-fuss"><button type="button" class="haupt" on:click=zurueck>"Fertig"</button></div> }.into_any() };
            let (wert, erg) = (RwSignal::new(String::new()), RwSignal::new(None::<Treffer>));
            let (feld, weiter_knopf) = (NodeRef::<leptos::html::Input>::new(), NodeRef::<leptos::html::Button>::new());
            Effect::new(move |_| if let Some(f) = feld.get() { let _ = f.focus(); });
            Effect::new(move |_| if let Some(k) = weiter_knopf.get() { let _ = k.focus(); });
            let v = k.vokabel.clone();
            let (frage, loesung) = match k.richtung { Richtung::Deutsch => (v.fremd.clone(), v.deutsch.clone()), Richtung::Fremd => (v.deutsch.clone(), v.fremd.clone()) };
            let ton = StoredValue::new(v.fremd.clone());
            if hoeren { sag(&v.fremd, sprache); }
            let karte = StoredValue::new(k.clone());
            let pruefe = move |antwort: String| {
                if erg.with_untracked(Option::is_some) { return; }
                let k = karte.get_value();
                let t = vokabeln::pruefe(&k.vokabel, k.richtung, &antwort);
                erg.set(Some(t));
                if t == Treffer::Richtig { tick(); if erstes { sofort.update(|s| *s += 1); } } else if erstes { falsche.update(|f| f.push(k.vokabel.clone())); }
                if spricht { sag(&k.vokabel.fremd, sprache); }
                spawn_local(async move { if let Err(e) = sende::<()>("POST", &format!("/api/vokabeln/{id}/antwort"), &VokabelAntwort { fremd: k.vokabel.fremd, richtung: k.richtung, antwort }).await { let _ = fehler.try_set(e); } });
            };
            let weiter = move |_| {
                let gut = erg.get_untracked() == Some(Treffer::Richtig);
                schlange.update(|s| if let Some((k, _)) = s.pop_front() && !gut { s.push_back((k, false)); });
                if gut { geschafft.update(|g| *g += 1); }
                nr.update(|n| *n += 1);
                window().scroll_to_with_x_and_y(0.0, 0.0);
            };
            let zeichen = if k.richtung == Richtung::Fremd { fach.with_value(|f| sonderzeichen(f)) } else { &[] };
            let (nach_gehoer, aufgeloest) = (hoeren, format!("{} = {}", v.fremd, v.deutsch));
            view! {
                <div class="assistent-mitte"><form class="schritt vokabel-karte" on:submit=move |ev| { ev.prevent_default(); if wert.with_untracked(|w| !w.trim().is_empty()) { pruefe(wert.get_untracked()); } }>
                    <p class="leise frage-kopf"><span class="schild">{if nach_gehoer { "Schreib, was du hörst".to_string() } else { fach.with_value(|f| auf(k.richtung, f)) }}</span>{k.neu.then_some("Neues Wort")}{(!erstes).then_some("Noch einmal")}</p>
                    {if nach_gehoer { view! { <button type="button" class="ton-gross" aria-label="Noch einmal anhören" on:click=move |_| ton.with_value(|t| sag(t, sprache))><Symbol name="ton"/></button> }.into_any() } else { view! { <h1>{frage}{(spricht && k.richtung == Richtung::Deutsch).then(|| view! { <button type="button" class="rund" aria-label="Anhören" on:click=move |_| ton.with_value(|t| sag(t, sprache))><Symbol name="ton"/></button> })}</h1> }.into_any() }}
                    <input node_ref=feld aria-label="Deine Antwort" placeholder="Deine Antwort" autocapitalize="none" autocomplete="off" spellcheck="false" readonly=move || erg.with(Option::is_some) prop:value=wert on:input=move |ev| wert.set(event_target_value(&ev))/>
                    {(!zeichen.is_empty()).then(|| view! { <div class="sonderzeichen" role="group" aria-label="Sonderzeichen">{zeichen.iter().map(|z| view! { <button type="button" disabled=move || erg.with(Option::is_some) on:click=move |_| { wert.update(|w| w.push_str(z)); if let Some(f) = feld.get_untracked() { let _ = f.focus(); } }>{*z}</button> }).collect_view()}</div> })}
                    {move || erg.get().map(|t| view! { <div class="box" role="status">{match t { Treffer::Richtig => view! { <p>{aufgeloest.clone()}</p> }.into_any(), _ => view! { <p class="leise">{if t == Treffer::Fast { "Fast! Genau heißt es" } else { "Richtig ist" }}</p><p class="vokabel-loesung">{loesung.clone()}</p>{nach_gehoer.then(|| view! { <p class="leise">{aufgeloest.clone()}</p> })} }.into_any() }}</div> })}
                </form></div>
                <div class="assistent-fuss"><p class="fehler" role="alert">{fehler}</p>{move || match erg.get() {
                    None => view! { <div class="quiz-knoepfe"><button type="button" class="alt" on:click=move |_| pruefe(String::new())>"Weiß ich nicht"</button><button type="button" class="haupt" disabled=move || wert.with(|w| w.trim().is_empty()) on:click=move |_| pruefe(wert.get_untracked())>"Prüfen"</button></div> }.into_any(),
                    Some(t) => { let (klasse, symbol, text) = match t { Treffer::Richtig => ("gut", "haken", "Richtig!"), Treffer::Fast => ("halb", "kurve", "Fast!"), Treffer::Falsch => ("schlecht", "kreislauf", "Kommt noch einmal") }; view! { <div class=format!("rueck {klasse}")><strong><Symbol name=symbol/>{text}</strong><button type="button" class="haupt" node_ref=weiter_knopf on:click=weiter>"Weiter"</button></div> }.into_any() }
                }}</div>
            }.into_any()
        }/>
    </div> }
}

// ── Rechnen ───────────────────────────────────────────────────────────────

fn stand_text(s: Option<&Rechenstand>) -> (&'static str, String) {
    match s { None => ("neu", "Neu".into()), Some(s) if s.sitzt() => ("sitzt", "Sitzt".into()), Some(s) => ("unterwegs", s.stufe.name().into()) }
}

#[component]
pub fn Rechenthemen() -> impl IntoView {
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    view! { <h1>"Rechnen"</h1><p class="leise">"Zu jedem Thema gibt es immer neue Aufgaben. Erst siehst du den Weg, dann füllst du Lücken, dann rechnest du allein."</p>
        {lade::<Vec<Rechenstand>>("/api/rechnen").zeige(move |l| {
            let l = StoredValue::new(l);
            let zeile = move |t: &'static Rechenthema| { let (klasse, text) = l.with_value(|l| stand_text(l.iter().find(|s| s.thema == t.kuerzel))); view! { <a class="zeile" href=format!("#/rechnen/{}", t.kuerzel)><span><strong>{t.name}</strong></span><span class="rechen-stand"><span class=format!("lage-punkt {klasse}")></span>{text}</span></a> } };
            view! {
                {move || zettel.wert.get().and_then(Result::ok).map(|z| { let mut p: Vec<&'static Rechenthema> = vec![]; for z in z { for t in rechnen::passende(&z.fach, &format!("{} {}", z.titel, z.kapitel.join(" "))) { if !p.iter().any(|x| x.kuerzel == t.kuerzel) { p.push(t); } } } p }).filter(|p| !p.is_empty())
                    .map(|p| view! { <div class="zettel"><h2>"Passt zu deinen Lernzetteln"</h2>{p.into_iter().map(zeile).collect_view()}</div> })}
                {rechnen::THEMEN.chunk_by(|a, b| a.fach == b.fach).map(|f| view! { <div class="zettel"><h2>{f[0].fach}</h2>{f.iter().map(zeile).collect_view()}</div> }).collect_view()}
            }
        })}
    }
}

#[component]
pub fn Rechnen(kuerzel: String) -> impl IntoView {
    let Some(t) = rechnen::thema(&kuerzel) else { return view! { <div class="zettel"><p>"Dieses Thema gibt es nicht."</p><a class="knopf" href="#/rechnen">"Alle Themen"</a></div> }.into_any() };
    lade::<Vec<Rechenstand>>("/api/rechnen").zeige(move |l| {
        let s = l.into_iter().find(|s| s.thema == t.kuerzel).unwrap_or_else(|| Rechenstand { thema: t.kuerzel.into(), ..Default::default() });
        view! { <Trainer t s/> }
    }).into_any()
}

/// Eine Zeile Rechenweg mit eingesetzten Zahlen.
fn zeile_voll(s: &rechnen::Rechenschritt) -> impl IntoView + use<> {
    let teile: Vec<String> = s.zeile.split("[[]]").map(String::from).collect();
    let werte: Vec<String> = s.werte.iter().map(|w| rechnen::zahl(*w)).collect();
    let euro: Vec<bool> = teile.iter().skip(1).map(|t| t.starts_with(" €")).collect();
    teile.into_iter().enumerate().map(|(i, t)| view! { {t}{werte.get(i).map(|w| if euro.get(i) == Some(&true) { rechnen::geld(&format!("{w} €")).trim_end_matches(" €").to_string() } else { w.clone() }).map(|w| view! { <b>{w}</b> })} }).collect_view()
}

fn ergebnis_text(a: &Rechenaufgabe) -> String { format!("{} {}", a.ergebnis_text, a.einheit).trim_end().to_string() }

#[component]
fn Trainer(t: &'static Rechenthema, s: Rechenstand) -> impl IntoView {
    let (stand, stufe, nr) = (RwSignal::new(s.clone()), RwSignal::new(s.stufe), RwSignal::new(0u32));
    let (fehler, davor) = (RwSignal::new(String::new()), StoredValue::new(false));
    let melde = move |stimmt: bool| {
        let a = Rechenantwort { thema: t.kuerzel.into(), stufe: Some(stufe.get_untracked()), stimmt, fehler_davor: davor.get_value() };
        davor.set_value(!stimmt);
        // Gleich hier weiterrechnen: Wer schnell weitertippt, soll nicht auf den Server warten.
        stand.update(|s| *s = s.clone().auf(a.stufe).nach(a.stimmt, a.fehler_davor));
        spawn_local(async move { match sende::<Rechenstand>("POST", "/api/rechnen", &a).await { Ok(_) => { let _ = fehler.try_set(String::new()); } Err(e) => { let _ = fehler.try_set(e); } } });
    };
    let weiter = move || { stufe.set(stand.with_untracked(|s| s.stufe)); nr.update(|n| *n += 1); window().scroll_to_with_x_and_y(0.0, 0.0); };
    view! { <div class="lernraum assistent rechnen">
        <div class="assistent-kopf"><button type="button" class="glas rund" aria-label="Schließen" on:click=move |_| zurueck_um(-1)><Symbol name="zu"/></button>
            <div class="stufen" role="group" aria-label="Stufe">{Rechenstufe::ALLE.map(|x| view! { <button type="button" class:an=move || stufe.get() == x aria-pressed=move || (stufe.get() == x).to_string() on:click=move |_| if stufe.get_untracked() != x { davor.set_value(false); stufe.set(x); nr.update(|n| *n += 1); }>{x.name()}</button> })}</div></div>
        <For each=move || [nr.get()] key=|n| *n children=move |_| { let a = t.aufgabe(zufall()); match stufe.get_untracked() {
            Rechenstufe::Vormachen => view! { <Vormachen t a melde=Callback::new(melde) weiter=Callback::new(move |()| { stufe.set(Rechenstufe::Luecken); nr.update(|n| *n += 1); })/> }.into_any(),
            x => view! { <Selbst t a luecken=x == Rechenstufe::Luecken stand melde=Callback::new(melde) weiter=Callback::new(move |()| weiter())/> }.into_any(),
        } }/>
        <p class="fehler" role="alert">{fehler}</p>
    </div> }
}

/// Der Weg erscheint Schritt für Schritt.
#[component]
fn Vormachen(t: &'static Rechenthema, a: Rechenaufgabe, melde: Callback<bool>, weiter: Callback<()>) -> impl IntoView {
    let (n, da) = (a.schritte.len(), RwSignal::new(1usize));
    let ergebnis = ergebnis_text(&a);
    view! { <div class="assistent-mitte"><div class="schritt"><p class="leise">{t.name}</p><h1>{a.text.clone()}</h1><p class="box regel">{t.regel}</p>
        <ol class="rechenweg">{a.schritte.iter().enumerate().map(|(i, s)| { let (was, z) = (s.was.clone(), StoredValue::new(s.clone())); view! { <Show when=move || { da.get() > i }><li><small>{was.clone()}</small><span>{z.with_value(zeile_voll)}</span></li></Show> } }).collect_view()}</ol>
        <Show when=move || { da.get() >= n }><p class="ergebnis-zeile" role="status">{format!("Ergebnis: {ergebnis}")}</p></Show></div></div>
        <div class="assistent-fuss">{move || if da.get() < n { view! { <button type="button" class="haupt" on:click=move |_| da.update(|d| *d += 1)>"Nächster Schritt"</button> }.into_any() } else { view! { <button type="button" class="haupt" on:click=move |_| { melde.run(true); weiter.run(()); }>"Jetzt du"</button> }.into_any() }}</div> }
}

/// Mit Lücken im Weg oder ganz allein.
#[component]
fn Selbst(t: &'static Rechenthema, a: Rechenaufgabe, luecken: bool, stand: RwSignal<Rechenstand>, melde: Callback<bool>, weiter: Callback<()>) -> impl IntoView {
    let soll: Vec<f64> = if luecken { a.schritte.iter().flat_map(|s| s.werte.clone()).collect() } else { vec![a.ergebnis] };
    let felder: Vec<RwSignal<String>> = soll.iter().map(|_| RwSignal::new(String::new())).collect();
    let (erg, aufgabe, tipp) = (RwSignal::new(None::<Vec<bool>>), StoredValue::new(a.clone()), RwSignal::new(false));
    let (soll, felder) = (StoredValue::new(soll), StoredValue::new(felder));
    let leer = move || felder.with_value(|f| f.iter().any(|f| f.with(|w| w.trim().is_empty())));
    let pruefe = move || {
        if erg.with_untracked(Option::is_some) { return; }
        let ok: Vec<bool> = aufgabe.with_value(|a| soll.with_value(|s| felder.with_value(|f| s.iter().zip(f).map(|(s, f)| f.with_untracked(|w| if luecken { rechnen::zahl_stimmt(w, *s, a.gerundet) } else { a.stimmt(w) })).collect())));
        let alles = ok.iter().all(|x| *x);
        if alles { tick(); }
        erg.set(Some(ok));
        melde.run(alles);
    };
    let eingabe = move |i: usize, name: String| { let wert = felder.with_value(|f| f[i]); let gut = move || erg.with(|e| e.as_ref().map(|e| e[i])); view! {
        <input class="zahl-feld" class:gut=move || gut() == Some(true) class:schlecht=move || gut() == Some(false) type="text" inputmode="text" autocomplete="off" aria-label=name readonly=move || erg.with(Option::is_some) prop:value=wert on:input=move |ev| wert.set(event_target_value(&ev))/>
        {move || (luecken && gut() == Some(false)).then(|| view! { <b class="richtig-ist">{soll.with_value(|s| rechnen::zahl(s[i]))}</b> })} } };
    let mut k = 0;
    let weg = luecken.then(|| view! { <ol class="rechenweg">{a.schritte.iter().map(|s| {
        let teile: Vec<String> = s.zeile.split("[[]]").map(String::from).collect();
        let n = teile.len() - 1;
        view! { <li><small>{s.was.clone()}</small><span>{teile.into_iter().enumerate().map(|(i, t)| view! { {t}{(i < n).then(|| { k += 1; eingabe(k - 1, format!("{}, Lücke {}", s.was, i + 1)) })} }).collect_view()}</span></li> }
    }).collect_view()}</ol> });
    let (einheit, bruch) = (a.einheit.clone(), a.ergebnis_text.contains('/'));
    view! { <div class="assistent-mitte"><form class="schritt" on:submit=move |ev| { ev.prevent_default(); if !leer() { pruefe(); } }>
        <p class="leise">{t.name}{move || stand.with(|s| if s.sitzt() { Some(" · Sitzt ✓".to_string()) } else { (s.reihe > 0).then(|| format!(" · {} richtig in Folge", s.reihe)) })}</p><h1>{a.text.clone()}</h1>
        {weg}
        {(!luecken).then(|| view! { <label class="feld ergebnis-feld"><span>{if bruch { "Dein Ergebnis als Bruch, zum Beispiel 3/4" } else { "Dein Ergebnis" }}</span><span>{eingabe(0, "Dein Ergebnis".into())}<b>{einheit}</b></span></label> })}
        {move || tipp.get().then(|| view! { <p class="box regel">{t.regel}</p> })}
        {move || erg.with(|e| e.as_ref().is_some_and(|e| !e.iter().all(|x| *x))).then(|| aufgabe.with_value(|a| view! { <div class="box loesung"><strong>{format!("Richtig ist {}", ergebnis_text(a))}</strong>{(!luecken).then(|| view! { <ol class="rechenweg">{a.schritte.iter().map(|s| view! { <li><small>{s.was.clone()}</small><span>{zeile_voll(s)}</span></li> }).collect_view()}</ol> })}</div> }))}
        // Damit die Eingabetaste prüft.
        <button class="unsichtbar" tabindex="-1" aria-hidden="true"></button>
    </form></div>
    <div class="assistent-fuss">{move || match erg.get() {
        None => view! { <div class="quiz-knoepfe"><button type="button" class="alt" disabled=tipp on:click=move |_| tipp.set(true)>"Tipp"</button><button type="button" class="haupt" disabled=leer on:click=move |_| pruefe()>"Prüfen"</button></div> }.into_any(),
        Some(e) => { let gut = e.iter().all(|x| *x); view! { <div class="rueck" class:gut=gut class:schlecht=!gut><strong role="status"><Symbol name=if gut { "haken" } else { "kreislauf" }/>{if gut { "Richtig!" } else { "Noch nicht richtig" }}</strong><button type="button" class="haupt" on:click=move |_| weiter.run(())>"Nächste Aufgabe"</button></div> }.into_any() }
    }}</div> }
}
