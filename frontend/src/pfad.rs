//! Startseite mit den Lernpfaden, neuer Pfad und der geführte Weg durch einen Pfad.
use crate::{glas::{Lesewerkzeug, Symbol}, abfrage::{Abfrage, Konfetti, finde}, erstellen::{FAECHER, Regler, UmfangRegler, themen_aus, umfang_aus}, konto::{SchulFelder, Sicher}, netz::*, zettel::{note_schild, schritt}};
use chrono::{Datelike, NaiveDate};
use gemeinsam::lernpfad::{FrageRef, SchrittRef};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::HashMap;

fn tag_text(d: NaiveDate) -> String {
    let w = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"][d.weekday().num_days_from_monday() as usize];
    format!("{w} {}.{}.", d.day(), d.month())
}

/// Wie weit links die Stationen stehen, in Prozent.
const BOGEN: [i32; 6] = [50, 72, 78, 50, 28, 22];

/// Der Weg hinter den Stationen eines Kapitels. Anfang und Ende liegen in der Mitte, so schließen die Stücke aneinander an.
fn linie(x: &[i32]) -> impl IntoView + use<> {
    let punkte: Vec<_> = [(50, 0)].into_iter().chain(x.iter().enumerate().map(|(i, x)| (*x, i as i32 * 112 + 36))).chain([(50, x.len() as i32 * 112)]).collect();
    let mut d = "M50 0".to_string();
    for p in punkte.windows(2) { let m = (p[0].1 + p[1].1) / 2; d += &format!(" C{} {m} {} {m} {} {}", p[0].0, p[1].0, p[1].0, p[1].1); }
    view! { <svg aria-hidden="true" viewBox=format!("0 0 100 {}", x.len() * 112) preserveAspectRatio="none"><path d=d vector-effect="non-scaling-stroke"/></svg> }
}

fn sterne(n: u8) -> impl IntoView {
    view! { <span class="sterne" role="img" aria-label=format!("{n} von 3 Sternen")>{(1..=3).map(|i| view! { <i class:voll=i <= n>"★"</i> }).collect_view()}</span> }
}

/// Fester Farbton je Fach für den Deckel der Kurskarte.
fn farbton(fach: &str) -> u32 { fach.chars().fold(200, |h, c| (h * 31 + c as u32) % 360) }

fn noch(tage: i64) -> String {
    match tage { 0 => "Die Arbeit ist heute. Viel Erfolg!".into(), 1 => "Morgen ist die Arbeit".into(), t if t > 1 => format!("Noch {t} Tage"), _ => "Die Arbeit ist vorbei".into() }
}

#[component]
pub fn Uebersicht(admin: bool) -> impl IntoView {
    lade::<Vec<PfadKurz>>("/api/pfade").zeige(move |alle| {
        let leer = alle.is_empty();
        view! {
            <h1>"Lernen"</h1>
            {leer.then(|| view! { <div class="zettel"><p>"Schreibst du bald eine Arbeit? Gib Datum und Zielnote an, und du bekommst für jeden Tag eine passende Etappe."</p></div> })}
            <div class="raster">{alle.into_iter().map(|p| view! {
                <a class="zettel" href=format!("#/pfad/{}", p.id)>
                    <h2>{p.titel}</h2>
                    <p>{format!("{} · Ziel: Note {}", noch(p.tage), p.ziel)}</p>
                    <div class="balken" role="img" aria-label=format!("{} Prozent geschafft", p.fortschritt)><i style=format!("width:{}%", p.fortschritt)></i></div>
                    <p class="leise">{if p.tage <= 0 { format!("{} % geschafft", p.fortschritt) } else if p.heute_offen == 0 { "Für heute alles erledigt ✓".into() } else { if p.heute_offen == 1 { "Heute noch 1 Schritt".into() } else { format!("Heute noch {} Schritte", p.heute_offen) } }}</p>
                    {(p.sterne_moeglich > 0).then(|| view! { <p class="leise"><span class="stern">"★"</span>{format!(" {} von {} Sternen", p.sterne, p.sterne_moeglich)}</p> })}
                </a>
            }).collect_view()}</div>
            <a class="knopf" href="#/neuer-pfad">"Neuer Lernpfad"</a>
            <div class="reihe-kopf"><h2>"Deine Lernzettel"</h2><a href="#/zettel">"Alle"</a></div>
            {lade::<Vec<ZettelKurz>>("/api/zettel").zeige(move |l| if l.is_empty() { view! { <p class="leise">{if admin { "Noch keine Lernzettel. Tippe oben auf das Plus." } else { "Noch keine Lernzettel für dich freigegeben." }}</p> }.into_any() } else { view! {
                <div class="kurse">{l.into_iter().map(|z| view! { <a class="kurs" style=format!("--farbe:{}", farbton(&z.fach)) href=format!("#/zettel/{}", z.id)>
                    <span class="deckel"><span class="glas klar"><Symbol name="lernen"/>{z.fach.clone()}</span></span>
                    <strong>{z.titel}</strong><span class="leise">{if z.kapitel.len() == 1 { "1 Thema".to_string() } else { format!("{} Themen", z.kapitel.len()) }}</span>
                </a> }).collect_view()}</div> }.into_any() })}
        }
    })
}

#[component]
pub fn Neu(admin: bool) -> impl IntoView {
    // Ohne Lernzettel beginnen: Der Stoff kommt aus dem Internet. Erstellen darf nur der Admin.
    let (quelle, umfang) = (RwSignal::new(0usize), RwSignal::new(1usize));
    let internet = Memo::new(move |_| quelle.get() == 1);
    let (fach, klasse, themen) = (RwSignal::new(gemerkt("fach").unwrap_or_else(|| "Deutsch".into())), RwSignal::new(gemerkt("klasse").unwrap_or_else(|| "10".into())), RwSignal::new(String::new()));
    let (titel, datum, ziel, auswahl) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new("2".to_string()), RwSignal::new(Vec::<i64>::new()));
    let (fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(false));
    let schule = SchulFelder::gemerkt();
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Ok(d) = datum.get_untracked().parse::<NaiveDate>() else { fehler.set("Wähle das Datum der Arbeit.".into()); return };
        if internet.get_untracked() {
            let (land, schulart) = schule.schule();
            let a = NeuesVorhaben {
                fach: fach.get_untracked(), klasse: klasse.get_untracked().parse().unwrap_or(10), werk: String::new(), umfang: umfang_aus(umfang.get_untracked()), themen: themen_aus(&themen.get_untracked()),
                automatisch: true, seiten: vec![], internet: true, recherche: true, land, schulart, pfad: Some(PfadWunsch { titel: titel.get_untracked(), datum: d, ziel: ziel.get_untracked().parse().unwrap_or(2) }),
            };
            if a.themen.is_empty() { fehler.set("Gib mindestens ein Thema an. Dann weiß die App, wonach sie suchen soll.".into()); return; }
            laeuft.set(true);
            spawn_local(async move { match sende::<Vorhaben>("POST", "/api/vorhaben", &a).await { Ok(v) => gehe(&format!("/vorhaben/{}", v.id)), Err(e) => { fehler.set(e); laeuft.set(false); } } });
            return;
        }
        if auswahl.with_untracked(Vec::is_empty) { fehler.set("Wähle mindestens einen Lernzettel.".into()); return; }
        laeuft.set(true);
        spawn_local(async move {
            let p = NeuerPfad { titel: titel.get_untracked(), datum: d, ziel: ziel.get_untracked().parse().unwrap_or(2), zettel: auswahl.get_untracked() };
            match sende::<i64>("POST", "/api/pfade", &p).await { Ok(id) => gehe(&format!("/pfad/{id}")), Err(e) => { fehler.set(e); laeuft.set(false); } }
        });
    };
    let morgen = heute().succ_opt().unwrap_or_default().to_string();
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    view! {
        <form class="zettel" on:submit=los>
            <h1>"Neuer Lernpfad"</h1>
            <label for="titel">"Welche Arbeit?"</label>
            <input id="titel" placeholder="Deutsch: Der gute Mensch von Sezuan" maxlength="80" bind:value=titel/>
            <label for="datum">"Wann schreibst du?"</label>
            <input id="datum" type="date" min=morgen required bind:value=datum/>
            <label for="ziel">"Zielnote"</label>
            <select id="ziel" prop:value=ziel on:change=move |ev| ziel.set(event_target_value(&ev))>
                <option value="1">"1: alles, auch das Schwere"</option>
                <option value="2" selected>"2: alles, etwas weniger Wiederholung"</option>
                <option value="3">"3: Grundlagen und Zusammenhänge"</option>
                <option value="4">"4: das Nötigste"</option>
            </select>
            <h3>"Womit lernst du?"</h3>
            {admin.then(|| view! { <Regler stellung=quelle stufen=&["Meine Lernzettel", "Internet"] name="Womit du lernst"/> })}
            <Show when=move || internet.get()>
                <p class="leise">"Die App sucht zu deinen Themen im Bildungsplan und auf Fachseiten, schreibt einen Lernzettel und macht daraus deinen Lernpfad. Das dauert je Thema etwa 5 Minuten und läuft im Hintergrund weiter."</p>
                {schule.ohne_klasse()}
                <label for="pfach">"Fach"</label>
                <select id="pfach" on:change=move |ev| fach.set(event_target_value(&ev))>{FAECHER.iter().map(|f| view! { <option selected=fach.with_untracked(|x| x == f)>{*f}</option> }).collect_view()}</select>
                <label for="pklasse">"Klasse"</label>
                <select id="pklasse" on:change=move |ev| klasse.set(event_target_value(&ev))>{(5..=13).map(|k| view! { <option value=k.to_string() selected=klasse.with_untracked(|x| *x == k.to_string())>{format!("Klasse {k}")}</option> }).collect_view()}</select>
                <label for="pthemen">"Themen (eins pro Zeile, Pflicht)"</label>
                <textarea id="pthemen" rows="4" required placeholder="Merkmale des epischen Theaters" bind:value=themen></textarea>
                <UmfangRegler stellung=umfang/>
            </Show>
            <div hidden=internet>
            {zettel.zeige(move |mut l| { l.retain(|z| z.lesen && z.quiz); if l.is_empty() { view! { <p>"Es gibt noch keine Lernzettel mit Quiz."</p> }.into_any() } else { l.into_iter().map(|z| {
                let id = z.id;
                view! { <label class="wahl"><input type="checkbox" on:change=move |ev| { let an = event_target_checked(&ev); auswahl.update(|a| { a.retain(|x| *x != id); if an { a.push(id) } }) }/><span>{format!("{}: {}", z.fach, z.titel)}</span></label> }
            }).collect_view().into_any() } })}
            </div>
            <p class="fehler" role="alert">{fehler}</p>
            <button disabled=laeuft>"Lernpfad erstellen"</button>
        </form>
    }
}

/// Was gerade zu sehen ist: Übersicht, eine Station oder deren Fragen.
#[derive(Clone, Copy, PartialEq)]
enum Ansicht { Weg, Wiederholen, Erklaeren { noch_mal: bool }, Fragen, Geschafft { sterne: u8 } }

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Pfad>(format!("/api/pfade/{id}"));
    let inhalte = RwSignal::new(HashMap::<i64, Zettel>::new());
    let (ansicht, fehler) = (RwSignal::new(Ansicht::Weg), RwSignal::new(String::new()));
    // Station, die noch einmal gemacht wird; sonst die, die dran ist.
    let nochmal = RwSignal::new(None::<SchrittRef>);
    let zeige = move |a: Ansicht| { fehler.set(String::new()); ansicht.set(a); window().scroll_to_with_x_and_y(0.0, 0.0); };
    Effect::new(move |_| {
        let Some(Some(Ok(p))) = g.wert.try_get() else { return };
        spawn_local(async move {
            for z in p.zettel.iter().map(|z| z.id) {
                if inhalte.try_with_untracked(|i| i.contains_key(&z)) != Some(false) { continue; }
                match hole::<Zettel>(&format!("/api/zettel/{z}")).await { Ok(x) => { let _ = inhalte.try_update(|i| i.insert(z, x)); } Err(e) => { let _ = fehler.try_set(e); } }
            }
        });
    });
    let fragen = move |l: &[FrageRef]| inhalte.with_untracked(|i| l.iter().filter_map(|f| Some((f.zettel, i.values().find_map(|z| finde(z, *f))?))).collect::<Vec<_>>());
    let bereit = move |p: &Pfad| inhalte.with(|i| p.zettel.iter().all(|z| i.contains_key(&z.id)));
    // Nach einer Runde den neuen Stand holen und erst dann die nächste Ansicht zeigen.
    let danach = move |a: Ansicht| spawn_local(async move {
        match hole::<Pfad>(&format!("/api/pfade/{id}")).await { Ok(p) => { let _ = g.wert.try_set(Some(Ok(p))); zeige(a); } Err(e) => { zeige(Ansicht::Weg); fehler.set(e); } }
    });
    let zurueck = Callback::new(move |()| { nochmal.set(None); zeige(Ansicht::Weg); g.neu(); });
    g.zeige(move |p| {
        let dran = p.stationen.iter().find(|s| s.stand == StationsStand::Dran).cloned();
        let aktiv = match nochmal.get() { Some(x) => p.stationen.iter().find(|s| s.schritt == x).cloned(), None => dran.clone() };
        let platz = aktiv.as_ref().and_then(|a| p.stationen.iter().position(|s| s.schritt == a.schritt)).unwrap_or(0) + 1;
        let nummer = p.stationen.iter().filter(|s| s.stand == StationsStand::Geschafft).count();
        let gesamt = p.stationen.len();
        match (ansicht.get(), aktiv) {
            (Ansicht::Wiederholen, _) if !p.wiederholen.is_empty() => {
                let fertig = Callback::new(move |_| danach(Ansicht::Weg));
                return view! { <p class="leise">"Wiederholen, was du schon gelernt hast"</p><Abfrage fragen=fragen(&p.wiederholen) wiederholen=true merken=true stumm=true fertig zurueck/> }.into_any();
            }
            (Ansicht::Erklaeren { noch_mal }, Some(s)) => {
                if !bereit(&p) { return view! { <p class="leise">"Lädt …"</p> }.into_any(); }
                let text = inhalte.with_untracked(|i| i.get(&s.zettel).and_then(|z| z.kapitel.iter().find(|k| k.id == s.schritt.zettel)).map(|k| schritt(&k.inhalt, s.schritt.schritt as usize, None)));
                let (n, zettel) = (s.fragen.len() + s.auffrischen.len(), s.zettel);
                let schritt_ref = s.schritt;
                let weiter = move |_| if n > 0 { zeige(Ansicht::Fragen) } else { spawn_local(async move {
                    match sende::<u8>("POST", &format!("/api/pfade/{id}/station"), &StationsErgebnis { schritt: schritt_ref, richtig: 0, gesamt: 0 }).await { Ok(sterne) => danach(Ansicht::Geschafft { sterne }), Err(e) => fehler.set(e) }
                }) };
                return view! { <div class="zettel">
                    <p class="leise">{format!("Station {platz} von {gesamt} · {}", s.kapitel)}</p>
                    {noch_mal.then(|| view! { <p class="warnung">"Das sitzt noch nicht ganz. Lies die Erklärung noch einmal in Ruhe und versuche es dann erneut. Auch alte Themen kommen wieder dran."</p> })}
                    <div class="erklaerung lesetext">{text}</div>
                    <p class="fehler" role="alert">{fehler}</p>
                    <button on:click=weiter>{match n { 0 => "Verstanden".to_string(), 1 => "Verstanden, 1 Frage dazu".into(), n => format!("Verstanden, {n} Fragen dazu") }}</button>
                    <button class="alt" on:click=move |_| crate::chat::beginne(Some(zettel), None, fehler)>"Ich verstehe das nicht: KI fragen"</button>
                    <button class="alt klein" on:click=move |_| { nochmal.set(None); zeige(Ansicht::Weg) }>"Zurück zum Weg"</button>
                </div><Lesewerkzeug/> }.into_any();
            }
            (Ansicht::Fragen, Some(s)) => {
                let schritt = s.schritt;
                let mut gemischt = fragen(&[s.fragen.clone(), s.auffrischen.clone()].concat());
                mische(&mut gemischt);
                let fertig = Callback::new(move |(richtig, gesamt)| spawn_local(async move {
                    match sende::<u8>("POST", &format!("/api/pfade/{id}/station"), &StationsErgebnis { schritt, richtig, gesamt }).await {
                        Ok(0) => danach(Ansicht::Erklaeren { noch_mal: true }),
                        Ok(sterne) => danach(Ansicht::Geschafft { sterne }),
                        Err(e) => { zeige(Ansicht::Weg); fehler.set(e); }
                    }
                }));
                return view! { <p class="leise">{format!("Station {platz} von {gesamt} · {}", s.kapitel)}</p><Abfrage fragen=gemischt frueher=s.auffrischen.clone() wiederholen=true merken=true stumm=true fertig zurueck/> }.into_any();
            }
            (Ansicht::Geschafft { sterne: neu }, _) => {
                let naechste = dran.as_ref().map(|s| (s.heute, s.kapitel.clone()));
                return view! { <div class="zettel">
                    <h1>"Station geschafft ✓"</h1>
                    {(neu == 3).then(|| view! { <Konfetti/> })}
                    <div class="gross">{sterne(neu)}</div>
                    <p>{match neu { 3 => "Alles beim ersten Mal richtig. Stark!", 2 => "Fast alles richtig. Sehr gut!", _ => "Geschafft! Mach die Station später noch einmal, dann bekommst du mehr Sterne." }}</p>
                    <p>{format!("{nummer} von {gesamt} Stationen hast du verstanden.")}</p>
                    <div class="balken"><i style=format!("width:{}%", 100 * nummer / gesamt.max(1))></i></div>
                    {match naechste {
                        Some((heute, k)) => view! {
                            {(!heute).then(|| view! { <p>"Für heute reicht es. Du kannst aber weitermachen, wenn du magst."</p> })}
                            <button on:click=move |_| { nochmal.set(None); zeige(Ansicht::Erklaeren { noch_mal: false }) }>{format!("Nächste Station: {k}")}</button>
                        }.into_any(),
                        None => view! { <p>"Du bist durch den ganzen Stoff durch. Jetzt kannst du eine Probearbeit schreiben."</p> }.into_any(),
                    }}
                    <button class="alt" on:click=move |_| { nochmal.set(None); zeige(Ansicht::Weg) }>"Zum Weg"</button>
                </div> }.into_any();
            }
            _ => {}
        }

        let k = p.kurz.clone();
        let geladen = { let p = p.clone(); Memo::new(move |_| bereit(&p)) };
        let w = p.wiederholen.len();
        let naechstes = if w > 0 { view! {
            <h2>"Zuerst: Wiederholen"</h2>
            <p>{if w == 1 { "Eine Frage zu dem, was du schon gelernt hast. Danach geht es mit Neuem weiter.".to_string() } else { format!("{w} Fragen zu dem, was du schon gelernt hast. Danach geht es mit Neuem weiter.") }}</p>
            <button disabled=move || !geladen.get() on:click=move |_| zeige(Ansicht::Wiederholen)>"Los geht’s"</button>
        }.into_any() } else if let Some(s) = &dran { let heute = s.heute; view! {
            <h2>{if heute { "Als Nächstes" } else { "Für heute alles erledigt ✓" }}</h2>
            <p>{format!("Station {} von {gesamt}: {}", nummer + 1, s.kapitel)}</p>
            <button class:alt=!heute disabled=move || !geladen.get() on:click=move |_| zeige(Ansicht::Erklaeren { noch_mal: false })>{if heute { "Los geht’s" } else { "Trotzdem weitermachen" }}</button>
        }.into_any() } else { view! {
            <h2>"Du hast alle Stationen geschafft ✓"</h2>
            <p>"Bis zur Arbeit wiederholst du, was fällig ist."</p>
        }.into_any() };

        // Je Kapitel ein Stück Weg, das sich schlängelt.
        let mut weg = vec![];
        let mut nr = 0;
        for teil in p.stationen.chunk_by(|a, b| a.schritt.zettel == b.schritt.zettel) {
            let x: Vec<i32> = (0..teil.len()).map(|i| BOGEN[(nr + i) % BOGEN.len()]).collect();
            let knoten = teil.iter().zip(&x).map(|(s, x)| {
                nr += 1;
                let (schritt, stand) = (s.schritt, s.stand);
                // Erst wiederholen, dann Neues. Geschafftes geht immer.
                let zu = stand == StationsStand::Gesperrt || (stand == StationsStand::Dran && w != 0);
                let (klasse, zeichen, text) = match stand {
                    StationsStand::Geschafft => ("geschafft", "✓", format!("geschafft, {} von 3 Sternen, noch einmal machen", s.sterne)),
                    StationsStand::Dran => ("dran", "▶", "jetzt dran".into()),
                    StationsStand::Gesperrt => ("gesperrt", "🔒", "gesperrt".to_string()),
                };
                view! { <li class=klasse style=format!("left:{x}%")>
                    <button class="knoten" aria-label=format!("Station {nr}: {text}") disabled=move || zu || !geladen.get()
                        on:click=move |_| { nochmal.set((stand == StationsStand::Geschafft).then_some(schritt)); zeige(Ansicht::Erklaeren { noch_mal: false }) }>{zeichen}</button>
                    {if stand == StationsStand::Geschafft { sterne(s.sterne).into_any() } else { view! { <span class="leise">{if stand == StationsStand::Dran { "Los!".to_string() } else { format!("Station {nr}") }}</span> }.into_any() }}
                </li> }
            }).collect_view();
            weg.push(view! { <h3 class="abschnitt">{teil[0].kapitel.clone()}</h3><ol class="weg" style=format!("height:{}px", teil.len() * 112)>{linie(&x)}{knoten}</ol> });
        }
        let starte = move |_| spawn_local(async move {
            match sende::<Bearbeitung>("POST", &format!("/api/pfade/{id}/probe"), &()).await { Ok(b) => gehe(&format!("/probe/{}", b.id)), Err(e) => fehler.set(e) }
        });
        let x = p.probe.clone();
        let ziel_text = match (x.geschrieben, x.note) { (true, Some(n)) => format!("Deine letzte Note: {}", note_schild(Some(n)).trim_start_matches("Note ")), (true, None) => "Geschrieben ✓".into(), _ => String::new() };
        let probe = if !x.bereit { view! { <p class="leise">"Die Probearbeit wird noch geschrieben."</p> }.into_any() }
            else if x.frei { view! { <button class="alt" on:click=starte>{if x.geschrieben { "Probearbeit ✓ noch einmal" } else { "Probearbeit schreiben" }}</button> }.into_any() }
            else { view! { <p>"🔒 Öffnet sich nach der letzten Station, spätestens am Tag vor der Arbeit."</p> }.into_any() };
        view! {
            <div class="zettel">
                <h1>{k.titel}</h1>
                <p>{format!("{} · {} · Ziel: Note {}", noch(k.tage), tag_text(k.datum), k.ziel)}</p>
                <div class="balken" role="img" aria-label=format!("{} Prozent geschafft", k.fortschritt)><i style=format!("width:{}%", k.fortschritt)></i></div>
                <p class="leise">{format!("{} % geschafft · ", k.fortschritt)}<span class="stern">"★"</span>{format!(" {} von {} Sternen", k.sterne, k.sterne_moeglich)}</p>
            </div>
            <p class="fehler" role="alert">{fehler}</p>
            <div class="zettel">{naechstes}</div>
            <div class="zettel">
                <h2>"Dein Weg"</h2>
                <p class="leise">"Die nächste Station öffnet sich, wenn du die vorige verstanden hast. In jeder Station kommen auch alte Themen dran."</p>
                {weg}
                <h3 class="abschnitt">"Ziel: Probearbeit"</h3>
                <p class="leise">"Über alle Themen, mit leichten, mittleren und schweren Aufgaben."</p>
                {(!ziel_text.is_empty()).then(|| view! { <p><strong>{ziel_text}</strong></p> })}
                {probe}
            </div>
            {(p.tage.len() > 1).then(|| view! { <div class="zettel">
                <h2>"Dein Plan"</h2>
                <div class="tage" tabindex="0" role="list">{p.tage.iter().enumerate().map(|(i, t)| view! { <div role="listitem" class:heute=i == 0>
                    <strong>{if i == 0 { "Heute".into() } else { tag_text(t.tag) }}</strong><br/>
                    {(t.fragen > 0).then(|| view! { {format!("{} Fragen", t.fragen)}<br/> })}
                    {(t.lesen > 0).then(|| view! { {if t.lesen == 1 { "1 Station".to_string() } else { format!("{} Stationen", t.lesen) }}<br/> })}
                    {(t.probearbeiten > 0).then_some("1 Arbeit")}
                    {(t.lesen + t.fragen + t.probearbeiten == 0).then_some("frei")}
                </div> }).collect_view()}</div>
                <p class="leise">"Verpasste Tage und falsche Antworten verteilt der Plan von selbst neu."</p>
            </div> })}
            <div class="zettel">
                <h2>"Zum Nachschlagen"</h2>
                {p.zettel.into_iter().map(|z| view! { <a class="zeile" href=format!("#/zettel/{}", z.id)><span>{z.titel}</span></a> }).collect_view()}
                <Sicher text="Lernpfad löschen" klasse="alt weg" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/pfade/{id}"), &()).await { Ok(()) => gehe("/"), Err(e) => fehler.set(e) } })/>
            </div>
        }.into_any()
    })
}
