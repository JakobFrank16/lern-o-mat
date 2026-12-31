//! Quiz: zusammenstellen, beantworten mit sofortiger Rückmeldung, auswerten.
use crate::{abfrage::{FrageHilfe, Konfetti}, aufgabe::{Aufgeloest, Auftrag, Eingabe, Erwartung, abgabe}, figur::Figur, glas::{Symbol, tick}, netz::*, stand::{Kreis, Raete, lage_klasse, themen_ergebnis}};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

// ── Vorher ────────────────────────────────────────────────────────────────

/// Welche Aufgaben die Stufen bringen, passend zu `STUFEN`.
const STUFEN_TEXT: [&str; 4] = ["Wird leichter oder schwerer, je nachdem, wie es läuft", "Grundlagen und Begriffe", "Zusammenhänge verstehen und anwenden", "Übertragen, begründen und rechnen"];

/// `zettel` und `thema` sind schon gewählt, wenn jemand von dort kommt; 0 heißt nichts.
#[component]
pub fn Neu(zettel: i64, thema: i64) -> impl IntoView {
    let (wahl, themen) = (RwSignal::new(if zettel > 0 { vec![zettel] } else { vec![] }), RwSignal::new(if thema > 0 { vec![thema] } else { vec![] }));
    let gemerkt_zahl = |n: &str| gemerkt(n).and_then(|w| w.parse::<u32>().ok());
    let (anzahl, stufe) = (RwSignal::new(gemerkt_zahl("quiz-anzahl").filter(|n| FRAGEN_IM_QUIZ.contains(n)).unwrap_or(10)), RwSignal::new(gemerkt_zahl("quiz-stufe").unwrap_or(0).min(3) as u8));
    let (laeuft, fehler) = (RwSignal::new(false), RwSignal::new(String::new()));
    let (liste, stand) = (lade::<Vec<ZettelKurz>>("/api/zettel"), lade::<Lernstand>("/api/lernstand"));
    let los = move |_| {
        laeuft.set(true);
        merke("quiz-anzahl", &anzahl.get_untracked().to_string());
        merke("quiz-stufe", &stufe.get_untracked().to_string());
        let n = NeueRunde { zettel: wahl.get_untracked(), kapitel: themen.get_untracked(), anzahl: anzahl.get_untracked(), stufe: stufe.get_untracked() };
        spawn_local(async move { match sende::<Runde>("POST", "/api/runden", &n).await { Ok(r) => ersetze(&format!("/quizrunde/{}", r.id)), Err(e) => { let _ = fehler.try_set(e); let _ = laeuft.try_set(false); } } });
    };
    // Themen eines einzelnen Lernzettels lassen sich eingrenzen.
    let seine = Memo::new(move |_| match wahl.get()[..] { [z] => stand.wert.with(|s| s.as_ref().and_then(|s| s.as_ref().ok()).map(|s| s.themen.iter().filter(|t| t.zettel == z).cloned().collect::<Vec<_>>())).unwrap_or_default(), _ => vec![] });
    view! { <div class="lernraum assistent">
        <div class="assistent-kopf"><button type="button" class="glas rund" aria-label="Schließen" on:click=move |_| zurueck_um(-1)><Symbol name="zu"/></button></div>
        <div class="assistent-mitte"><div class="schritt">
            <h1>"Teste dein Wissen"</h1>
            <p class="leise">"Die Fragen kommen nur aus deinen Lernzetteln. Nach jeder Antwort siehst du sofort, ob sie stimmt."</p>
            {move || stand.wert.with(|s| s.as_ref().and_then(|s| s.as_ref().ok()).and_then(|s| s.offen)).map(|id| view! { <a class="zettel weiter-karte" href=format!("#/quizrunde/{id}")><Symbol name="kreislauf"/><span><strong>"Angefangenes Quiz fortsetzen"</strong><small>"Ein neues Quiz ersetzt es."</small></span><Symbol name="vor"/></a> })}
            <h2>"Welche Lernzettel?"</h2>
            {liste.zeige(move |l| { let l: Vec<_> = l.into_iter().filter(|z| z.quiz).collect(); if l.is_empty() { return view! { <div class="zettel"><p>"Noch gibt es keinen Lernzettel mit Fragen für dich."</p></div> }.into_any(); }
                let mut faecher: Vec<String> = l.iter().map(|z| z.fach.clone()).collect();
                faecher.dedup();
                faecher.into_iter().map(|f| view! { <h3>{f.clone()}</h3><div class="themen">{l.iter().filter(|z| z.fach == f).map(|z| { let id = z.id; let an = move || wahl.with(|w| w.contains(&id)); view! {
                    <button type="button" class="thema" class:an=an aria-pressed=move || an().to_string() on:click=move |_| { themen.set(vec![]); wahl.update(|w| if w.contains(&id) { w.retain(|x| *x != id) } else { w.push(id) }) }>{move || an().then(|| view! { <Symbol name="haken"/> })}<span>{z.titel.clone()}{crate::zettel::wann(z.erstellt)}</span></button> } }).collect_view()}</div> }).collect_view().into_any() })}
            {move || { let t = seine.get(); (t.len() > 1).then(|| view! { <h2>"Welche Themen?"</h2><div class="themen">
                <button type="button" class="thema" class:an=move || themen.with(Vec::is_empty) on:click=move |_| themen.set(vec![])>"Alle"</button>
                {t.into_iter().map(|t| { let id = t.kapitel; let an = move || themen.with(|w| w.contains(&id)); view! { <button type="button" class="thema" class:an=an aria-pressed=move || an().to_string() on:click=move |_| themen.update(|w| if w.contains(&id) { w.retain(|x| *x != id) } else { w.push(id) })>
                    {t.thema}{(t.lage != Lage::Neu).then(|| view! { <span class=format!("lage-punkt {}", lage_klasse(t.lage)) role="img" aria-label=t.lage.name()></span> })}</button> } }).collect_view()}</div> }) }}
            <h2>"Wie viele Fragen?"</h2>
            <div class="anzahl-wahl" role="group" aria-label="Anzahl der Fragen">{FRAGEN_IM_QUIZ.map(|n| view! { <button type="button" class:an=move || anzahl.get() == n aria-pressed=move || (anzahl.get() == n).to_string() on:click=move |_| anzahl.set(n)>{n}</button> })}</div>
            <h2>"Wie schwer?"</h2>
            <div class="zeilen-wahl">{(0..4u8).map(|s| view! { <button type="button" class="zeile-wahl stufe-wahl" class:an=move || stufe.get() == s aria-pressed=move || (stufe.get() == s).to_string() on:click=move |_| stufe.set(s)><strong>{STUFEN[usize::from(s)]}</strong><span>{STUFEN_TEXT[usize::from(s)]}</span></button> }).collect_view()}</div>
        </div></div>
        <div class="assistent-fuss"><p class="fehler" role="alert">{fehler}</p><button type="button" class="haupt" disabled=move || laeuft.get() || wahl.with(Vec::is_empty) on:click=los>{move || if wahl.with(Vec::is_empty) { "Wähle einen Lernzettel" } else { "Los geht’s" }}</button></div>
    </div> }
}

// ── Während des Quiz ──────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct Lauf { id: i64, r: RwSignal<Runde>, hier: RwSignal<usize>, fehler: RwSignal<String> }

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    lade::<Runde>(format!("/api/runden/{id}")).zeige(move |r| {
        let hier = r.fragen.iter().position(|f| f.stand == FragenStand::Offen).unwrap_or(r.fragen.len());
        let l = Lauf { id, r: RwSignal::new(r), hier: RwSignal::new(hier), fehler: RwSignal::new(String::new()) };
        // Liest die KI noch eine freie Antwort, ab und zu nachsehen.
        let wartet = Memo::new(move |_| l.r.with(|r| r.fragen.iter().any(|f| f.stand == FragenStand::Wartet)));
        Effect::new(move |_| if wartet.get() { spawn_local(async move { while wartet.try_get_untracked() == Some(true) {
            gloo_timers::future::TimeoutFuture::new(1800).await;
            if let Ok(n) = hole::<Runde>(&format!("/api/runden/{id}")).await { let _ = l.r.try_update(|r| if n.fragen.len() >= r.fragen.len() { *r = n }); }
        } }) });
        let fertig = Memo::new(move |_| l.r.with(|r| r.fertig && l.hier.get() >= r.fragen.len()));
        move || if fertig.get() { view! { <Ende l/> }.into_any() } else { view! { <Spiel l/> }.into_any() }
    })
}

#[component]
fn Spiel(l: Lauf) -> impl IntoView {
    let anteil = move || l.r.with(|r| 100 * r.fragen.iter().filter(|f| f.stand != FragenStand::Offen).count() / (r.anzahl.max(1) as usize));
    let serie = move || l.r.with(|r| r.fragen.iter().take(l.hier.get() + 1).rev().skip_while(|f| f.stand == FragenStand::Offen).take_while(|f| f.punkte.is_some_and(|p| p >= f64::from(f.aufgabe.punkte))).count());
    view! { <div class="lernraum assistent quiz">
        <div class="assistent-kopf">
            <button type="button" class="glas rund" aria-label="Quiz unterbrechen" on:click=move |_| gehe("/lernen")><Symbol name="zu"/></button>
            <div class="fortschritt" role="progressbar" aria-label="Fortschritt im Quiz" aria-valuemin="0" aria-valuemax="100" aria-valuenow=anteil><i style=move || format!("width:{}%", anteil())></i></div>
            <span class="quiz-zahl">{move || format!("{}/{}", (l.hier.get() + 1).min(l.r.with(|r| r.anzahl as usize)), l.r.with(|r| r.anzahl))}</span>
        </div>
        {move || (serie() >= 3).then(|| view! { <p class="serie" role="status">{format!("{} richtig in Folge!", serie())}</p> })}
        <For each=move || [l.hier.get()] key=|i| *i children=move |i| l.r.with_untracked(|r| r.fragen.get(i).cloned()).map(|f| view! { <EineFrage l i f/> })/>
    </div> }
}

#[component]
fn EineFrage(l: Lauf, i: usize, f: RundenFrage) -> impl IntoView {
    let (wert, laeuft, tipp) = (RwSignal::new(f.antwort.clone()), RwSignal::new(false), RwSignal::new(false));
    let a = StoredValue::new(f.aufgabe.clone());
    let jetzt = Memo::new(move |_| l.r.with(|r| r.fragen.get(i).cloned()));
    let offen = Memo::new(move |_| jetzt.with(|f| f.as_ref().is_some_and(|f| f.stand == FragenStand::Offen)));
    let schicke = move |antwort: String| {
        if laeuft.get_untracked() || !offen.get_untracked() { return; }
        laeuft.set(true);
        l.fehler.set(String::new());
        spawn_local(async move {
            match sende::<Runde>("POST", &format!("/api/runden/{}/antwort", l.id), &QuizAntwort { stelle: i, antwort }).await {
                Ok(r) => { if r.fragen.get(i).is_some_and(|f| f.punkte.is_some_and(|p| p >= f64::from(f.aufgabe.punkte))) { tick(); } let _ = l.r.try_set(r); }
                Err(e) => { let _ = l.fehler.try_set(e); }
            }
            let _ = laeuft.try_set(false);
        });
    };
    let pruefe = move || schicke(a.with_value(|a| abgabe(a, &wert.get_untracked())));
    let unvollstaendig = move || wert.with(|w| a.with_value(|a| !matches!(a.form, Form::Ordnen { .. }) && unfertig(a, w)));
    let weiter = move |_| { l.fehler.set(String::new()); l.hier.set(i + 1); window().scroll_to_with_x_and_y(0.0, 0.0); };
    let einzeln = matches!(f.aufgabe.form, Form::Auswahl { mehrere: false, .. });
    let sofort = Callback::new(move |()| pruefe());
    let (kopf, quelle, hat_tipp) = (format!("{} · {}", f.aufgabe.thema, STUFEN[usize::from(f.aufgabe.stufe.min(3))]), f.quelle, f.aufgabe.tipp.clone());
    let auftrag = f.aufgabe.clone();
    view! {
        <div class="assistent-mitte"><div class="schritt frage-karte" on:keydown=move |ev| {
            // Eingabetaste prüft, außer im mehrzeiligen Feld.
            let feld = ev.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlInputElement>(t).ok()).is_some();
            if ev.key() == "Enter" && feld && !unvollstaendig() { ev.prevent_default(); pruefe(); }
        }>
            <p class="leise frage-kopf"><span class="schild">{f.aufgabe.art().name()}</span>{kopf}</p>
            <Auftrag a=auftrag/>
            {move || if offen.get() {
                if einzeln { view! { <Eingabe a=a.get_value() name="Antwort".to_string() wert sofort/> }.into_any() } else { view! { <Eingabe a=a.get_value() name="Antwort".to_string() wert/> }.into_any() }
            } else { jetzt.get().map(|f| view! { <Aufloesung l i f/> }).into_any() }}
            {quelle.map(|q| view! { <FrageHilfe frage=q gewaehlt=Signal::derive(move || jetzt.with(|f| f.as_ref().and_then(|f| Some(f.punkte? > 0.0))))/> })}
            {(!hat_tipp.is_empty()).then(|| view! { <Show when=move || offen.get()>{ let t = hat_tipp.clone(); move || if tipp.get() { view! { <p class="box">{t.clone()}</p> }.into_any() } else { view! { <button type="button" class="alt klein" on:click=move |_| tipp.set(true)>"Tipp zeigen"</button> }.into_any() } }</Show> })}
        </div></div>
        <div class="assistent-fuss">
            <p class="fehler" role="alert">{l.fehler}</p>
            {move || if offen.get() { view! { <div class="quiz-knoepfe">
                <button type="button" class="alt" disabled=laeuft on:click=move |_| schicke(String::new())>"Weiß ich nicht"</button>
                {(!einzeln).then(|| view! { <button type="button" class="haupt" disabled=move || laeuft.get() || unvollstaendig() on:click=move |_| pruefe()>{move || if laeuft.get() { "Einen Moment …" } else { "Prüfen" }}</button> })}
            </div> }.into_any() } else {
                let f = jetzt.get().unwrap_or_default();
                let voll = f64::from(f.aufgabe.punkte);
                let (klasse, text) = match f.punkte { None => ("liest", if f.stand == FragenStand::Wartet { "Die KI liest deine Antwort …".to_string() } else { "Beantwortet".into() }), Some(p) if p >= voll => ("gut", ["Richtig!", "Stark!", "Genau!", "Perfekt!"][i % 4].into()), Some(p) if p > 0.0 => ("halb", format!("Fast! {} von {} Punkten", punkte_text(p), f.aufgabe.punkte)), _ => ("schlecht", "Noch nicht richtig".into()) };
                let letzte = l.r.with(|r| i + 1 >= r.fragen.len());
                view! { <div class=format!("rueck {klasse}")>
                    {(klasse == "gut").then(|| view! { <span class="funken rueck-funken" aria-hidden="true">{(0..12).map(|i| view! { <i style=format!("--w:{}deg", i * 30)></i> }).collect_view()}</span> })}
                    <strong role="status"><Symbol name=match klasse { "gut" => "haken", "liest" => "uhr", "halb" => "kurve", _ => "kreislauf" }/>{text}</strong>
                    <button type="button" class="haupt" on:click=weiter>{if letzte { "Zum Ergebnis" } else { "Weiter" }}</button></div> }.into_any()
            }}
        </div>
    }
}

/// Eine beantwortete Frage mit Lösung und Erklärung.
#[component]
fn Aufloesung(l: Lauf, i: usize, f: RundenFrage) -> impl IntoView {
    let a = f.aufgabe.clone();
    let frei = a.form == Form::Frei;
    let r = f.rueckmeldung.clone();
    let warte_frei = f.stand == FragenStand::Wartet;
    view! { <div class="aufloesung">
        <Aufgeloest a=a.clone() antwort=f.antwort.clone() teile=r.teile.clone()/>
        {(!r.gut.is_empty()).then(|| view! { <p class="lob"><Symbol name="haken"/><span>{r.gut.clone()}</span></p> })}
        {(!r.fehlt.is_empty()).then(|| view! { <p class="luecke-text"><Symbol name="kurve"/><span>{r.fehlt.clone()}</span></p> })}
        {(!r.tipp.is_empty()).then(|| view! { <p class="leise">{format!("Tipp: {}", r.tipp)}</p> })}
        {if warte_frei { view! { <Selbst l i a=a.clone()/> }.into_any() } else if frei { view! { <Erwartung a=a.clone() erfuellt=r.erfuellt.clone()/> }.into_any() } else { ().into_any() }}
        {(!a.loesung.is_empty()).then(|| view! { <div class="box loesung"><strong>{if frei { "So könnte die Antwort lauten" } else { "Darum" }}</strong><p class="abschrift">{a.loesung.clone()}</p></div> })}
        {f.selbst.then(|| view! { <p class="leise">"Von dir selbst eingeschätzt."</p> })}
        <crate::melden::Melden ort=MeldeOrt::Quiz { runde: l.id, stelle: i }/>
    </div> }
}

/// Während die KI liest oder wenn sie nicht da ist: selbst mit dem Erwartungshorizont vergleichen.
#[component]
fn Selbst(l: Lauf, i: usize, a: Aufgabe) -> impl IntoView {
    let punkte = if a.erwartung.is_empty() { vec!["Meine Antwort stimmt mit der Lösung überein.".to_string()] } else { a.erwartung.clone() };
    let an = RwSignal::new(vec![false; punkte.len()]);
    let auf = RwSignal::new(false);
    // Antwortet die KI nach einer Weile nicht, den eigenen Vergleich von selbst anbieten.
    set_timeout(move || { let _ = auf.try_set(true); }, std::time::Duration::from_secs(25));
    let fertig = move |_| spawn_local(async move { match sende::<Runde>("POST", &format!("/api/runden/{}/selbst", l.id), &Einschaetzung { stelle: i, erfuellt: an.get_untracked() }).await { Ok(r) => { let _ = l.r.try_set(r); } Err(e) => { let _ = l.fehler.try_set(e); } } });
    let punkte = StoredValue::new(punkte);
    move || if auf.get() { view! { <div class="box"><p><strong>"Was steht in deiner Antwort?"</strong></p>
        {punkte.get_value().into_iter().enumerate().map(|(n, p)| view! { <label class="wahl"><input type="checkbox" prop:checked=move || an.with(|a| a[n]) on:change=move |ev| an.update(|a| a[n] = event_target_checked(&ev))/><span>{p}</span></label> }).collect_view()}
        <button type="button" class="klein" on:click=fertig>"So bewerten"</button></div> }.into_any()
    } else { view! { <p class="leise">"Du kannst schon weitermachen, das Ergebnis kommt nach. "<button type="button" class="verweis" on:click=move |_| auf.set(true)>"Lieber selbst vergleichen"</button></p> }.into_any() }
}

// ── Danach ────────────────────────────────────────────────────────────────

#[component]
fn Ende(l: Lauf) -> impl IntoView {
    let laeuft = RwSignal::new(false);
    let nochmal = move |_| { laeuft.set(true); spawn_local(async move { match sende::<Runde>("POST", &format!("/api/runden/{}/fehler", l.id), &()).await { Ok(r) => gehe(&format!("/quizrunde/{}", r.id)), Err(e) => { let _ = l.fehler.try_set(e); let _ = laeuft.try_set(false); } } }) };
    move || {
        let r = l.r.get();
        let Some(e) = r.auswertung.clone() else { return view! { <p class="leise">"Lädt …"</p> }.into_any() };
        let wartet = r.fragen.iter().filter(|f| f.stand == FragenStand::Wartet).count();
        let (titel, pose) = match e.prozent { 100 => ("Alles richtig!", "jubelt"), 75.. => ("Stark gemacht!", "jubelt"), 50.. => ("Gut, du bist auf dem Weg!", "winkt"), _ => ("Dranbleiben lohnt sich!", "ruht") };
        let neu = match r.zettel[..] { [z] => format!("#/quiz/{z}"), _ => "#/quiz".into() };
        view! { <div class="lernraum quiz-ende">
            {(e.prozent >= 75 && wartet == 0).then(|| view! { <Konfetti/> })}
            <header class="ende-kopf"><Figur pose/><div><p class="leise">{r.titel.clone()}</p><h1>{titel}</h1></div></header>
            <div class="zettel ende-zahlen"><Kreis prozent=e.prozent unten=format!("{} von {} Punkten", punkte_text(e.punkte), e.moeglich)/>
                <dl><div class="sitzt"><dt>"Richtig"</dt><dd>{e.richtig}</dd></div><div class="ueben"><dt>"Nicht ganz oder falsch"</dt><dd>{e.falsch}</dd></div></dl></div>
            {(wartet > 0).then(|| view! { <p class="warnung" role="status">{if wartet == 1 { "Eine freie Antwort liest die KI noch. Das Ergebnis ändert sich gleich.".to_string() } else { format!("{wartet} freie Antworten liest die KI noch. Das Ergebnis ändert sich gleich.") }}</p> })}
            <p class="fehler" role="alert">{l.fehler}</p>
            {(e.falsch > 0).then(|| view! { <button type="button" class="haupt" disabled=laeuft on:click=nochmal>{format!("Nur die {} falschen noch einmal üben", e.falsch).replace("die 1 falschen", "die eine falsche")}</button> })}
            <a class={ if e.falsch > 0 { "knopf alt" } else { "knopf haupt" } } href=neu>"Neues Quiz"</a>
            <div class="zettel"><h2>"Nach Themen"</h2>{themen_ergebnis(&e.themen)}</div>
            <Raete rat=e.rat.clone() titel="Hier hast du noch Lücken"/>
            {(e.arten.len() > 1).then(|| view! { <div class="zettel"><h2>"Nach Aufgabenarten"</h2>{e.arten.iter().map(|a| view! { <div class=format!("themen-zeile {}", lage_klasse(lage(Some(a.koennen), 9)))><div><span>{a.art.name()}</span><small>{format!("{} %", a.koennen)}</small></div><span class="balken" aria-hidden="true"><i style=format!("width:{}%", a.koennen)></i></span></div> }).collect_view()}</div> })}
            <div class="zettel"><h2>"Deine Antworten"</h2>{r.fragen.iter().enumerate().map(|(i, f)| {
                let voll = f64::from(f.aufgabe.punkte);
                let klasse = match f.punkte { Some(p) if p >= voll => "sitzt", Some(p) if p > 0.0 => "unterwegs", None => "neu", _ => "ueben" };
                let f = f.clone();
                view! { <details class="antwort-zeile"><summary><span class=format!("lage-punkt {klasse}")></span><span>{f.aufgabe.text.clone()}</span></summary>{(!f.aufgabe.material.is_empty()).then(|| view! { <p class="material abschrift">{f.aufgabe.material.clone()}</p> })}<Aufloesung l i f/></details> }
            }).collect_view()}</div>
            <a class="knopf alt" href="#/lernen">"Fertig"</a>
        </div> }.into_any()
    }
}
