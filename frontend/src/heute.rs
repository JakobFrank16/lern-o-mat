//! „Heute“: alle Arbeiten mit Datum und was heute dran ist, quer durch alle Fächer. Dazu das Fehlerheft und die Note nach der echten Arbeit.
use crate::{erstellen::FAECHER, glas::Symbol, konto::Sicher, netz::*, plan::minuten_text};
use chrono::Datelike;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

const MONATE: [&str; 12] = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];

pub fn in_tagen(t: i64) -> String { match t { 0 => "heute".into(), 1 => "morgen".into(), 2 => "übermorgen".into(), t if t > 0 => format!("in {t} Tagen"), -1 => "gestern".into(), t => format!("vor {} Tagen", -t) } }

fn kalenderblatt(d: chrono::NaiveDate) -> impl IntoView { view! { <span class="kalenderblatt" aria-hidden="true"><small>{MONATE[d.month0() as usize]}</small><b>{d.day()}</b></span> } }

/// Zusammenfassung oben im Bereich „Lernen“.
#[component]
pub fn Karte() -> impl IntoView {
    lade::<Heute>("/api/heute").zeige(|h| {
        let dinge = h.schritte.len() + usize::from(h.fehler > 0) + usize::from(h.vokabeln > 0);
        let naechste = h.termine.first().map(|t| format!("{} {}", t.fach, in_tagen((t.datum - heute()).num_days())));
        let nachtragen = h.vorbei.iter().any(offen);
        let unten = [Some(if dinge > 0 { minuten_text(h.minuten) } else { "Alles erledigt".into() }), naechste, nachtragen.then(|| "Wie lief deine Arbeit?".into())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        view! { <a class="zettel weiter-karte heute-karte" href="#/heute"><Symbol name="kalender"/><span><strong>{match dinge { 0 => "Heute".to_string(), 1 => "Heute ist 1 Sache dran".into(), n => format!("Heute sind {n} Sachen dran") }}</strong><small>{unten}</small></span><Symbol name="vor"/></a> }
    })
}

/// Vergangene Arbeit, zu der noch keine Note da ist. Nach drei Wochen fragt die App nicht mehr.
fn offen(t: &Termin) -> bool { t.note.is_empty() && t.dran.is_empty() && (heute() - t.datum).num_days() <= 21 }

#[component]
pub fn Seite() -> impl IntoView {
    let g = lade::<Heute>("/api/heute");
    let neu = RwSignal::new(false);
    let danach = Callback::new(move |()| { neu.set(false); g.neu() });
    view! { <h1>"Heute"</h1>
        {g.zeige(move |h| {
            let leer = h.schritte.is_empty() && h.fehler == 0 && h.vokabeln == 0;
            view! {
                <div class="zettel"><h2>{if leer { "Dein Tag".to_string() } else { format!("Dein Tag · {}", minuten_text(h.minuten)) }}</h2>
                    {leer.then(|| view! { <p>{if h.termine.is_empty() { "Für heute ist nichts geplant. Trag deine nächste Arbeit ein oder plane einen Lernpfad." } else { "Für heute ist alles erledigt ✓" }}</p> })}
                    {h.schritte.into_iter().enumerate().map(|(i, s)| view! { <a class="zeile tagesplan" href=format!("#/pfad/{}", s.pfad)><b class="nummer">{i + 1}</b>
                        <span class="breit"><strong>{s.titel}</strong><br/><span class="leise">{s.was.join(" · ")}</span></span>
                        <span class="rechts"><span class="schild">{format!("{} Min.", s.minuten)}</span>{s.tage.map(|t| view! { <small class="leise">{format!("Arbeit {}", in_tagen(t))}</small> })}</span></a> }).collect_view()}
                    {(h.fehler > 0).then(|| view! { <a class="zeile tagesplan" href="#/fehler"><b class="nummer"><Symbol name="kreislauf"/></b><span class="breit"><strong>"Fehlerheft"</strong><br/><span class="leise">{if h.fehler == 1 { "1 Aufgabe hat noch nicht gestimmt".to_string() } else { format!("{} Aufgaben haben noch nicht gestimmt", h.fehler) }}</span></span><span class="schild">{format!("{} Min.", minuten_fehler(h.fehler))}</span></a> })}
                    {(h.vokabeln > 0).then(|| view! { <a class="zeile tagesplan" href="#/vokabeln"><b class="nummer"><Symbol name="sprechen"/></b><span class="breit"><strong>"Vokabeln"</strong><br/><span class="leise">{if h.vokabeln == 1 { "1 Wort ist dran".to_string() } else { format!("{} Wörter sind dran", h.vokabeln) }}</span></span><span class="schild">{format!("{} Min.", minuten_vokabeln(h.vokabeln))}</span></a> })}
                </div>
                {h.vorbei.iter().filter(|t| offen(t)).cloned().map(|t| view! { <div class="zettel"><h2>{format!("Wie lief es in {}?", t.fach)}</h2><p class="leise">{format!("{}, {}", t.titel, in_tagen((t.datum - heute()).num_days()))}</p><Danach t fertig=danach/></div> }).collect_view()}
                <div class="zettel"><h2>"Deine Arbeiten"</h2>
                    {h.termine.is_empty().then(|| view! { <p class="leise">"Trag ein, wann du was schreibst. Dann siehst du hier, was zuerst dran ist."</p> })}
                    {h.termine.into_iter().map(|t| view! { <Zeile t danach/> }).collect_view()}
                    {eintragen(neu, danach)}
                </div>
            }
        })}
        <p class="leise">"Das siehst nur du. "<a href="#/profil">"Ans Lernen erinnern lassen"</a></p>
    }
}

fn eintragen(neu: RwSignal<bool>, danach: Callback<()>) -> impl IntoView {
    move || if neu.get() { view! { <Formular t=None fertig=danach/> }.into_any() } else { view! { <button type="button" class="alt" on:click=move |_| neu.set(true)>"Arbeit eintragen"</button> }.into_any() }
}

/// Seite „Arbeiten“ neben den Fächern: was noch kommt, was schon war und die Probearbeiten zum Üben.
#[component]
pub fn Arbeiten() -> impl IntoView {
    let g = lade::<Heute>("/api/heute");
    let (neu, auf) = (RwSignal::new(false), RwSignal::new(None::<i64>));
    let danach = Callback::new(move |()| { neu.set(false); auf.set(None); g.neu(); crate::faecher::auffrischen() });
    view! { <h1>"Arbeiten"</h1>
        {g.zeige(move |h| view! {
            {h.vorbei.iter().filter(|t| offen(t)).cloned().map(|t| view! { <div class="zettel"><h2>{format!("Wie lief es in {}?", t.fach)}</h2><p class="leise">{format!("{}, {}", t.titel, in_tagen((t.datum - heute()).num_days()))}</p><Danach t fertig=danach/></div> }).collect_view()}
            <div class="zettel"><h2>"Kommen noch"</h2>
                {h.termine.is_empty().then(|| view! { <p class="leise">"Trag ein, wann du was schreibst. Dann steht dieses Fach bei dir ganz oben."</p> })}
                {h.termine.into_iter().map(|t| view! { <Zeile t danach planen=true/> }).collect_view()}
                {eintragen(neu, danach)}
            </div>
            <a class="zettel weiter-karte" href="#/arbeiten"><Symbol name="aufgaben"/><span><strong>"Probearbeiten"</strong><small>"Üben wie in der Schule, jederzeit"</small></span><Symbol name="vor"/></a>
            {(!h.vorbei.is_empty()).then(|| view! { <div class="zettel"><h2>"Geschrieben"</h2>{geschrieben(h.vorbei, auf, danach)}</div> })}
        })}
        <p class="leise">"Das siehst nur du. "<a href="#/profil">"Ans Lernen erinnern lassen"</a></p>
    }
}

#[component]
fn Zeile(t: Termin, danach: Callback<()>, /// Ohne Lernpfad führt die Zeile zum Planen, ändern lässt sie sich mit dem Stift.
    #[prop(optional)] planen: bool) -> impl IntoView {
    let auf = RwSignal::new(false);
    let tage = (t.datum - heute()).num_days();
    let innen = view! { {kalenderblatt(t.datum)}<span class="breit"><strong>{format!("{}: {}", t.fach, t.titel)}</strong><br/><span class="leise">{format!("{} · {}", tag_text(t.datum), in_tagen(tage))}</span>
        {t.fortschritt.map(|p| view! { <span class="balken" role="img" aria-label=format!("{p} Prozent gelernt")><i style=format!("width:{p}%")></i></span> })}</span> };
    match t.pfad {
        Some(p) => view! { <a class="zeile termin" href=format!("#/pfad/{p}")>{innen}<Symbol name="vor"/></a> }.into_any(),
        None if planen => { let t = StoredValue::new(t); view! { <div class="zeile termin">{innen}<a class="knopf klein" href=t.with_value(|t| crate::faecher::adresse(&t.fach, "pfad", 0))>"Planen"</a>
                <button type="button" class="rund" aria-label="Arbeit ändern" aria-expanded=move || auf.get().to_string() on:click=move |_| auf.update(|a| *a = !*a)><Symbol name="stift"/></button></div>
            {move || auf.get().then(|| view! { <Formular t=Some(t.get_value()) fertig=danach/> })} }.into_any() }
        None => { let t = StoredValue::new(t); view! { <button type="button" class="zeile termin" aria-expanded=move || auf.get().to_string() on:click=move |_| auf.update(|a| *a = !*a)>{innen}<Symbol name="stift"/></button>
            {move || auf.get().then(|| view! { <Formular t=Some(t.get_value()) fertig=danach/> })} }.into_any() }
    }
}

/// Eine Arbeit eintragen oder ändern, die nicht aus einem Lernpfad kommt.
#[component]
fn Formular(t: Option<Termin>, fertig: Callback<()>) -> impl IntoView {
    let id = t.as_ref().map(|t| t.id);
    let (fach, titel) = (RwSignal::new(t.as_ref().map_or(FAECHER[0].to_string(), |t| t.fach.clone())), RwSignal::new(t.as_ref().map(|t| t.titel.clone()).unwrap_or_default()));
    let (datum, fehler) = (RwSignal::new(t.as_ref().map(|t| t.datum.to_string()).unwrap_or_default()), RwSignal::new(String::new()));
    let (note, dran) = (StoredValue::new(t.as_ref().map(|t| t.note.clone()).unwrap_or_default()), StoredValue::new(t.as_ref().map(|t| t.dran.clone()).unwrap_or_default()));
    let speichern = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Ok(d) = datum.get_untracked().parse() else { fehler.set("Wähle ein Datum.".into()); return };
        let n = TerminNeu { fach: fach.get_untracked(), titel: titel.get_untracked(), datum: d, note: note.get_value(), dran: dran.get_value() };
        spawn_local(async move {
            let r = match id { Some(id) => sende::<serde_json::Value>("PUT", &format!("/api/termine/{id}"), &n).await, None => sende("POST", "/api/termine", &n).await };
            match r { Ok(_) => fertig.run(()), Err(e) => { let _ = fehler.try_set(e); } }
        });
    };
    let weg = move |()| if let Some(id) = id { spawn_local(async move { match sende::<()>("DELETE", &format!("/api/termine/{id}"), &()).await { Ok(()) => fertig.run(()), Err(e) => { let _ = fehler.try_set(e); } } }) };
    view! { <form class="termin-form" on:submit=speichern>
        <label class="feld"><span>"Fach"</span><select on:change=move |ev| fach.set(event_target_value(&ev))>{FAECHER.iter().map(|f| view! { <option selected=move || fach.with_untracked(|x| x == f)>{*f}</option> }).collect_view()}</select></label>
        <label class="feld"><span>"Datum"</span><input type="date" required min=heute().to_string() prop:value=datum on:input=move |ev| datum.set(event_target_value(&ev))/></label>
        <label class="feld"><span>"Worum geht es?"</span><input maxlength="80" placeholder="Klassenarbeit" prop:value=titel on:input=move |ev| titel.set(event_target_value(&ev))/></label>
        <p class="fehler" role="alert">{fehler}</p>
        <div class="leiste"><button class="klein">"Speichern"</button>{if id.is_some() { view! { <Sicher text="Löschen" tu=weg/> }.into_any() } else { view! { <button type="button" class="alt klein" on:click=move |_| fertig.run(())>"Abbrechen"</button> }.into_any() }}</div>
    </form> }
}

/// Nach der echten Arbeit: Note und was drankam.
#[component]
fn Danach(t: Termin, fertig: Callback<()>) -> impl IntoView {
    let (note, dran, fehler) = (RwSignal::new(t.note.clone()), RwSignal::new(t.dran.clone()), RwSignal::new(String::new()));
    let (id, da) = (t.id, StoredValue::new(t));
    let speichern = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let n = da.with_value(|t| TerminNeu { fach: t.fach.clone(), titel: t.titel.clone(), datum: t.datum, note: note.get_untracked(), dran: dran.get_untracked() });
        spawn_local(async move { match sende::<()>("PUT", &format!("/api/termine/{id}"), &n).await { Ok(()) => fertig.run(()), Err(e) => { let _ = fehler.try_set(e); } } });
    };
    let weg = move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/termine/{id}"), &()).await { Ok(()) => fertig.run(()), Err(e) => { let _ = fehler.try_set(e); } } });
    view! { <form class="termin-form" on:submit=speichern>
        <label class="feld kurz"><span>"Deine Note"</span><input maxlength=NOTE_LAENGE placeholder="2+" prop:value=note on:input=move |ev| note.set(event_target_value(&ev))/></label>
        <label class="feld ganz"><span>"Was kam dran? Was hat gefehlt?"</span><textarea rows="2" maxlength=DRAN_LAENGE prop:value=dran on:input=move |ev| dran.set(event_target_value(&ev))></textarea></label>
        <p class="fehler" role="alert">{fehler}</p>
        <div class="leiste"><button class="klein" disabled=move || note.with(|n| n.trim().is_empty()) && dran.with(|d| d.trim().is_empty())>"Speichern"</button><Sicher text="Löschen" tu=weg/></div>
    </form> }
}

/// Für den Fortschritt: geschriebene Arbeiten mit Note, daneben die letzte Probearbeit.
#[component]
pub fn Geschrieben() -> impl IntoView {
    let g = lade::<Heute>("/api/heute");
    let auf = RwSignal::new(None::<i64>);
    let danach = Callback::new(move |()| { auf.set(None); g.neu() });
    move || g.wert.get().and_then(Result::ok).map(|h| h.vorbei).filter(|v| !v.is_empty()).map(|v| view! { <div class="zettel"><h2>"Arbeiten in der Schule"</h2>{geschrieben(v, auf, danach)}</div> })
}

/// Geschriebene Arbeiten zum Aufklappen. `auf`: welche gerade offen ist.
fn geschrieben(v: Vec<Termin>, auf: RwSignal<Option<i64>>, danach: Callback<()>) -> impl IntoView {
    v.into_iter().map(|t| { let (id, t2) = (t.id, StoredValue::new(t.clone())); view! {
            <button type="button" class="zeile termin" aria-expanded=move || (auf.get() == Some(id)).to_string() on:click=move |_| auf.update(|a| *a = if *a == Some(id) { None } else { Some(id) })>
                {kalenderblatt(t.datum)}<span class="breit"><strong>{format!("{}: {}", t.fach, t.titel)}</strong>{(!t.dran.is_empty()).then(|| view! { <br/><span class="leise">{t.dran.clone()}</span> })}</span>
                <span class="rechts">{if t.note.is_empty() { view! { <span class="schild">"Note eintragen"</span> }.into_any() } else { view! { <span class="schild gut">{format!("Note {}", t.note)}</span> }.into_any() }}{t.probe.clone().map(|p| view! { <small class="leise">{format!("Probearbeit {p}")}</small> })}</span></button>
            {move || (auf.get() == Some(id)).then(|| view! { <Danach t=t2.get_value() fertig=danach/> })} } }).collect_view()
}

// ── Fehlerheft ────────────────────────────────────────────────────────────

#[component]
pub fn Fehlerheft(/// Nur dieses Fach, leer für alle.
    #[prop(into)] fach: String) -> impl IntoView {
    let fehler = RwSignal::new(String::new());
    let ueben = move |zettel: Option<i64>| spawn_local(async move { match sende::<Runde>("POST", "/api/fehlerheft", &zettel).await { Ok(r) => gehe(&format!("/quizrunde/{}", r.id)), Err(e) => { let _ = fehler.try_set(e); } } });
    let nur = StoredValue::new(fach);
    view! { <h1>{nur.with_value(|f| if f.is_empty() { "Fehlerheft".to_string() } else { format!("Fehlerheft: {f}") })}</h1>
        <p class="leise">"Hier sammeln sich Aufgaben, die noch nicht gestimmt haben. Stimmt eine an zwei verschiedenen Tagen, ist sie wieder weg."</p>
        <p class="fehler" role="alert">{fehler}</p>
        {lade::<Vec<HeftEintrag>>("/api/fehlerheft").zeige(move |mut l| {
            nur.with_value(|f| if !f.is_empty() { l.retain(|e| e.fach == *f) });
            if l.is_empty() { return view! { <div class="zettel"><h2>"Kein offener Fehler ✓"</h2><p>"Stimmt im Quiz, im Lernpfad oder in einer Probearbeit etwas nicht, findest du es hier wieder."</p><a class="knopf" href="#/quiz">"Quiz starten"</a></div> }.into_any(); }
            let offen = l.iter().filter(|e| !e.heute).count();
            l.sort_by(|a, b| (&a.fach, a.zettel).cmp(&(&b.fach, b.zettel)));
            let mehrere = l.first().map(|e| e.zettel) != l.last().map(|e| e.zettel);
            // Der Server mischt entweder alle Lernzettel oder nimmt genau einen.
            let (alle, einer) = (nur.with_value(String::is_empty) || !mehrere, (!mehrere).then(|| l[0].zettel));
            view! {
                {if offen > 0 && !alle { ().into_any() } else if offen > 0 { view! { <button type="button" class="haupt" on:click=move |_| ueben(einer)>{if offen == 1 { "1 Aufgabe jetzt üben".to_string() } else { format!("{} Aufgaben jetzt üben", offen.min(FEHLER_JE_RUNDE)) }}</button> }.into_any() } else { view! { <p class="box">"Für heute hast du alle geübt. Morgen zählt es wieder."</p> }.into_any() }}
                {l.chunk_by(|a, b| a.zettel == b.zettel).map(|z| { let id = z[0].zettel; view! { <div class="zettel"><h2>{z[0].titel.clone()}</h2><p class="leise">{z[0].fach.clone()}</p>
                    {z.iter().cloned().map(|e| { let (a, punkt) = (e.aufgabe, if e.gut == 0 { "lage-punkt ueben" } else { "lage-punkt unterwegs" }); view! { <details class="antwort-zeile"><summary><span class=punkt></span><span>{a.text.clone()}<br/><small class="leise">{format!("{} · {}{}", e.thema, if e.mal == 1 { "1-mal falsch".to_string() } else { format!("{}-mal falsch", e.mal) }, if e.gut > 0 { ", einmal schon richtig" } else { "" })}</small></span></summary>
                        {(!a.material.is_empty()).then(|| view! { <p class="material abschrift">{a.material.clone()}</p> })}
                        {(a.form != Form::Frei).then(|| view! { <p class="leise">"Richtig ist"</p><p class="box abschrift loesung">{a.loesungstext()}</p> })}
                        {(!a.loesung.is_empty()).then(|| view! { <div class="box loesung"><strong>{if a.form == Form::Frei { "So könnte die Antwort lauten" } else { "Darum" }}</strong><p class="abschrift">{a.loesung.clone()}</p></div> })}</details> } }).collect_view()}
                    {mehrere.then(|| view! { <button type="button" class="alt klein" on:click=move |_| ueben(Some(id))>"Nur diese üben"</button> })}</div> } }).collect_view()}
            }.into_any()
        })}
    }
}
