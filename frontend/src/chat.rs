//! Chat mit der KI: Gespräche und die Ansicht eines Gesprächs.
use crate::{bild, figur::Denkt, gestaltung::wort, glas::Symbol, konto::Sicher, netz::*, zettel::GrafikBild};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, prelude::{Closure, wasm_bindgen}};

#[wasm_bindgen]
extern "C" {
    /// Kann die KI auf diesem Gerät laufen? „klein“ (Handy, zu wenig Speicher), „fehlt“, „neu“ (erst laden), „bereit“ oder „abgestuerzt“. Siehe geraet-ki.js.
    #[wasm_bindgen(js_name = lomKiStand)]
    fn geraet_stand() -> String;
    #[wasm_bindgen(js_name = lomKiGroesse)]
    fn geraet_groesse() -> String;
    #[wasm_bindgen(js_name = lomKiFrage)]
    fn geraet_frage(gespraech: &str, melde: &Closure<dyn FnMut(String, String)>) -> js_sys::Promise;
}

/// Kleiner als bei Heftseiten, damit mehrere Bilder ins Modell passen.
const KANTE: f64 = 1400.0;

/// Beginnt ein Gespräch, auf Wunsch zu einem Lernzettel oder einer eigenen Probearbeit, und öffnet es.
pub fn beginne(zettel: Option<i64>, probe: Option<i64>, fehler: RwSignal<String>) {
    spawn_local(async move {
        match sende::<i64>("POST", "/api/chats", &NeuerChat { zettel, probe }).await { Ok(id) => gehe(&format!("/chat/{id}")), Err(e) => { let _ = fehler.try_set(e); } }
    });
}

/// Sagt ehrlich, wohin die Fragen gehen.
#[component]
fn WerAntwortet() -> impl IntoView {
    let h = lade::<KiHinweis>("/api/ki/hinweis");
    move || h.wert.get().and_then(Result::ok).map(|h| view! { <p class="leise">{match h.cloud {
        Some(c) if h.zuerst_eigener => format!("Deine Fragen beantwortet dein eigener KI-Rechner. Ist er aus, gehen sie an den KI-Dienst {c}, ohne deinen Namen und deine E-Mail-Adresse. Schreib nichts Privates hinein, auch nicht über andere."),
        Some(c) => format!("Deine Fragen beantwortet der KI-Dienst {c}. Dein Name und deine E-Mail-Adresse gehen nicht mit. Schreib nichts Privates hinein, auch nicht über andere."),
        None => "Deine Fragen beantwortet der eigene KI-Rechner. Sie gehen an keinen anderen Dienst.".into(),
    }}</p> })
}

#[component]
pub fn Liste() -> impl IntoView {
    let (fehler, wahl, info) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    let gespraeche = lade::<Vec<ChatKurz>>("/api/chats");
    view! {
        <div class="zettel">
            <div class="kopf"><h1>{move || wort("seite-chat")}</h1>
                <button type="button" class="rund" class:an=info aria-label="Infos zum Chat" aria-controls="chat-info" aria-expanded=move || info.get().to_string() on:click=move |_| info.update(|i| *i = !*i)><Symbol name="info"/></button></div>
            <div id="chat-info" class="box" hidden=move || !info.get()>
                <p class="leise">"Deine Gespräche siehst nur du. Bilder werden nach 24 Stunden gelöscht. Die KI kann sich irren."</p>
                <WerAntwortet/>
                <p class="leise">"Geht es gerade nicht weiter? Wähle unten einen Lernzettel, schreib deine Frage und tippe auf „Ohne PC“. Am PC oder Laptop antwortet dann eine kleine KI direkt im Browser, am Handy siehst du die passenden Stellen."</p>
                <p class="leise">"Tippe bei einem Gespräch auf die drei Punkte, um es anzupinnen, umzubenennen oder zu löschen."</p>
            </div>
            <p>"Stell Fragen zu einem Thema oder schick ein Foto von einer Aufgabe. Du kannst dir auch etwas zeichnen lassen, zum Beispiel: „Zeichne eine Mindmap zu …“."</p>
            <label for="worum">"Worum geht es?"</label>
            <select id="worum" on:change=move |ev| wahl.set(event_target_value(&ev))>
                <option value="">"Etwas anderes"</option>
                {move || zettel.wert.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|z| view! { <option value=z.id.to_string()>{format!("{}: {} ({})", z.fach, z.titel, zeitpunkt(z.erstellt))}</option> }).collect_view()}
            </select>
            <p class="fehler" role="alert">{fehler}</p>
            <button on:click=move |_| beginne(wahl.get_untracked().parse().ok(), None, fehler)>{move || wort("gespraech")}</button>
        </div>
        <Gespraeche liste=gespraeche/>
    }
}

/// Alle Gespräche. Nur ein Menü ist zugleich offen und nur ein Gespräch im Umbenennen.
#[component]
fn Gespraeche(liste: Geladen<Vec<ChatKurz>>) -> impl IntoView {
    let (offen, name, fehler) = (RwSignal::new(None::<i64>), RwSignal::new(None::<i64>), RwSignal::new(String::new()));
    let zu = move || if offen.try_get_untracked().flatten().is_some() { offen.set(None) };
    // Tippen woanders oder Escape schließt das Menü.
    let tippen = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if !ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|e| matches!(e.closest(".gespraech.offen .rund, .menue"), Ok(Some(_)))) { zu() }
    });
    let taste = window_event_listener(leptos::ev::keydown, move |ev| if ev.key() == "Escape" { zu() });
    on_cleanup(move || { tippen.remove(); taste.remove(); });
    liste.zeige(move |l| (!l.is_empty()).then(|| view! { <div class="zettel"><h2>"Deine Gespräche"</h2>
        <p class="fehler" role="alert">{fehler}</p>
        {l.into_iter().map(|c| view! { <Gespraech c liste offen name fehler/> }).collect_view()}
    </div> }))
}

/// Ein Gespräch in der Liste. Hinter den drei Punkten: Anpinnen, Umbenennen und Löschen.
#[component]
fn Gespraech(c: ChatKurz, liste: Geladen<Vec<ChatKurz>>, offen: RwSignal<Option<i64>>, name: RwSignal<Option<i64>>, fehler: RwSignal<String>) -> impl IntoView {
    let ChatKurz { id, titel, am, oben } = c;
    let titel = StoredValue::new(titel);
    let (feld, menue) = (NodeRef::<leptos::html::Input>::new(), NodeRef::<leptos::html::Div>::new());
    let (sicher, hoch) = (RwSignal::new(false), RwSignal::new(false));
    let auf = Memo::new(move |_| offen.get() == Some(id));
    Effect::new(move |_| {
        if !auf.get() { sicher.set(false); return; }
        // Ganz unten läge das Menü sonst hinter der Tab-Leiste: Dort klappt es nach oben auf.
        if let Some(m) = menue.get() && let Some(z) = m.parent_element() {
            let platz = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0) - 90.0 - z.get_bounding_client_rect().bottom();
            hoch.set(f64::from(m.offset_height()) > platz);
        }
    });
    Effect::new(move |_| if name.get() == Some(id) && let Some(f) = feld.get() { f.set_value(&titel.get_value()); let _ = f.focus(); f.select(); });
    let schicke = move |art: &'static str, daten: ChatAendern| {
        fehler.set(String::new());
        spawn_local(async move {
            let r = sende::<()>(art, &format!("/api/chats/{id}"), &daten).await;
            let _ = offen.try_set(None);
            match r { Ok(()) => { let _ = name.try_set(None); liste.neu(); } Err(e) => { let _ = fehler.try_set(e); } }
        });
    };
    move || if name.get() == Some(id) {
        let neu = RwSignal::new(titel.get_value());
        view! { <form class="umbenennen" on:submit=move |ev| { ev.prevent_default(); schicke("PUT", ChatAendern { titel: Some(neu.get_untracked()), oben: None }) }>
            <input node_ref=feld aria-label="Name des Gesprächs" maxlength=CHAT_TITEL.to_string() enterkeyhint="done" bind:value=neu on:keydown=move |ev| if ev.key() == "Escape" { name.set(None) }/>
            <button class="klein" disabled=move || neu.with(|t| t.trim().is_empty())>"Speichern"</button>
            <button type="button" class="alt klein" on:click=move |_| name.set(None)>"Abbrechen"</button>
        </form> }.into_any()
    } else { view! { <div class="gespraech" class:offen=auf>
        <a class="zeile" href=format!("#/chat/{id}")><span>{titel.get_value()}<br/><span class="leise">{oben.then(|| view! { <Symbol name="nadel"/>"Angepinnt · " })}{datum(am)}</span></span></a>
        <button type="button" class="rund" aria-label=format!("Mehr zu „{}“", titel.get_value()) aria-expanded=move || auf.get().to_string() on:click=move |_| offen.set((!auf.get_untracked()).then_some(id))><Symbol name="mehr"/></button>
        {move || auf.get().then(|| view! { <div class="menue" class:hoch=hoch node_ref=menue role="group" aria-label="Gespräch bearbeiten">
            <button type="button" on:click=move |_| schicke("PUT", ChatAendern { titel: None, oben: Some(!oben) })>{if oben { "Nicht mehr anpinnen" } else { "Anpinnen" }}<Symbol name="nadel"/></button>
            <button type="button" on:click=move |_| { offen.set(None); name.set(Some(id)) }>"Umbenennen"<Symbol name="stift"/></button>
            <button type="button" class="weg" on:click=move |_| if sicher.get_untracked() { schicke("DELETE", ChatAendern::default()) } else { sicher.set(true) }>{move || if sicher.get() { "Wirklich löschen?" } else { "Löschen" }}<Symbol name="tonne"/></button>
        </div> })}
    </div> }.into_any() }
}

/// **fett** innerhalb einer Zeile.
fn zeile(t: &str) -> impl IntoView + use<> {
    // Eine ganz *kursive* Zeile zeigen wir ohne die Sternchen.
    let t = t.strip_prefix('*').and_then(|x| x.strip_suffix('*')).filter(|x| !x.contains('*')).unwrap_or(t);
    let teile: Vec<String> = t.split("**").map(String::from).collect();
    // Ohne schließende Sternchen bleibt alles normal.
    let ganz = teile.len() % 2 == 1;
    teile.into_iter().enumerate().map(|(i, t)| if i % 2 == 1 && ganz { view! { <strong>{t}</strong> }.into_any() } else { t.into_any() }).collect_view()
}

/// Zeigt Absätze, Aufzählungen und Überschriften; HTML bleibt Text.
fn antwort_text(t: &str) -> impl IntoView + use<> {
    t.lines().map(str::trim).filter(|z| !z.is_empty() && *z != "---").map(|z| {
        if let Some(p) = z.strip_prefix("- ").or_else(|| z.strip_prefix("* ")).or_else(|| z.strip_prefix("• ")) { view! { <p class="punkt">{zeile(p)}</p> }.into_any() }
        else if z.starts_with('#') { view! { <p><strong>{z.trim_start_matches('#').trim().replace("**", "")}</strong></p> }.into_any() }
        else { view! { <p>{zeile(z)}</p> }.into_any() }
    }).collect_view()
}

/// Damit die Frage noch da ist, wenn das Handy die Seite nach dem Wechsel in die andere App neu lädt. Nur auf dem Gerät.
const OFFENE_FRAGE: &str = "eigene-ki";
pub fn vergiss_offene_frage() { merke(OFFENE_FRAGE, ""); }

/// Woran die KI auf dem Gerät gerade ist.
#[derive(Clone, PartialEq)]
enum Geraet { Ruht, Laedt(String), Schreibt(String) }

/// Antwort ohne den KI-Rechner: von der kleinen KI auf dem Gerät oder, eingeklappt, über eine andere App.
#[component]
fn OhnePc(frage: RwSignal<Option<String>>, lage: RwSignal<Geraet>, #[prop(into)] stoff: Signal<String>, #[prop(into)] mit_zettel: Signal<bool>, #[prop(into)] starte: Callback<()>, #[prop(into)] fertig: Signal<String>, kopiert: RwSignal<bool>, andere_offen: RwSignal<bool>,
    #[prop(into)] kopiere: Callback<()>, #[prop(into)] uebernimm: Callback<String>, fehler: RwSignal<String>) -> impl IntoView {
    let (von_hand, antwort) = (RwSignal::new(false), RwSignal::new(String::new()));
    let schliesse = move || { frage.set(None); von_hand.set(false); antwort.set(String::new()); };
    let einfuegen = move |_| {
        fehler.set(String::new());
        // Noch während des Tippens, sonst verbietet Safari das Lesen.
        let inhalt = window().navigator().clipboard().read_text();
        spawn_local(async move {
            match wasm_bindgen_futures::JsFuture::from(inhalt).await.ok().and_then(|t| t.as_string()).filter(|t| !t.trim().is_empty()) {
                Some(t) if fertig.try_get_untracked().is_some_and(|f| f.trim() == t.replace("\r\n", "\n").trim()) => { let _ = fehler.try_set("Das ist noch deine Frage. Kopiere erst die Antwort deiner KI.".into()); }
                Some(t) => { uebernimm.try_run(t); }
                // Nicht erlaubt oder leer: von Hand einfügen.
                None => { let _ = von_hand.try_set(true); }
            }
        });
    };
    // Nicht bei jedem neuen Wort neu zeichnen, sonst fängt Lomi immer wieder von vorn an.
    let schritt = Memo::new(move |_| match lage.get() { Geraet::Schreibt(t) if !t.is_empty() => Geraet::Schreibt("…".into()), l => l });
    let hier = move || {
        if !mit_zettel.get() { return view! { <p>"Die KI auf deinem Gerät braucht einen Lernzettel, sonst erfindet sie zu viel. Beginne unter „Alle Gespräche“ ein Gespräch zu einem Lernzettel."</p> }.into_any(); }
        match schritt.get() {
            Geraet::Laedt(p) => view! { <p role="status">{format!("KI wird geladen: {p} %")}</p><progress max="100" value=p></progress><p class="leise">"Lass die Seite so lange offen."</p> }.into_any(),
            // Den Text selbst erst zeigen, wenn er mit dem Lernzettel verglichen ist.
            Geraet::Schreibt(t) => view! { <Denkt text=if t.is_empty() { "Lomi liest deinen Lernzettel" } else { "Lomi schreibt" }/> }.into_any(),
            Geraet::Ruht => {
                let stand = geraet_stand();
                if matches!(stand.as_str(), "klein" | "fehlt") {
                    let stellen = frage.get().map(|f| stoff.with(|s| geraet::fundstellen(s, &f, 4))).unwrap_or_default();
                    return if stellen.is_empty() { view! { <p>{geraet::NICHTS_GEFUNDEN}</p> }.into_any() } else { view! {
                        <p><strong>"Das steht in deinem Lernzettel:"</strong></p>
                        <div class="stellen">{stellen.into_iter().map(|s| view! { <p class="punkt">{s}</p> }).collect_view()}</div>
                        <p class="leise">{if stand == "klein" { "Für eine KI hat dieses Gerät zu wenig Speicher. Am PC oder Laptop antwortet sie hier direkt." } else { "Dieser Browser kann die KI nicht ausführen. Nimm am PC Chrome oder Edge, dann antwortet sie hier direkt." }}</p>
                    }.into_any() };
                }
                view! {
                    {(stand == "abgestuerzt").then(|| view! { <p>"Beim letzten Mal ist die Seite dabei abgestürzt. Wahrscheinlich war der Speicher zu knapp. Schließe andere Apps und versuch es noch einmal, oder nimm unten eine andere App."</p> })}
                    {(stand != "bereit").then(|| view! { <p>{format!("Eine kleine KI antwortet direkt auf deinem Gerät, ohne Konto. Beim ersten Mal lädt sie {} von Hugging Face. Nimm dafür WLAN.", geraet_groesse())}</p> })}
                    <button type="button" class="klein" on:click=move |_| starte.run(())>{if stand == "bereit" { "Hier antworten" } else { "KI laden und antworten" }}</button>
                }.into_any()
            }
        }
    };
    let offen = Memo::new(move |_| frage.with(Option::is_some));
    move || offen.get().then(|| view! { <div class="eigene" role="group" aria-label="Ohne PC fragen">
        {hier}
        <details open=andere_offen.get_untracked()>
            <summary>"Lieber Gemini oder ChatGPT nehmen"</summary>
            <div class="dienste"><button type="button" class="alt klein" on:click=move |_| kopiere.run(())>{move || if kopiert.get() { "1. Frage kopiert ✓" } else { "1. Frage kopieren" }}</button></div>
            <p>"2. Öffne deine KI und füge die Frage ein:"</p>
            <div class="dienste">
                {EIGENE_KI.iter().map(|(name, url)| view! { <a class="knopf alt klein" href=*url target="_blank" rel="noopener noreferrer">{*name}</a> }).collect_view()}
            </div>
            <p>"3. Kopiere dort die Antwort und komm zurück."</p>
            {move || von_hand.get().then(|| view! {
                <textarea rows="3" aria-label="Antwort deiner KI" placeholder="Füge die Antwort hier ein …" prop:value=antwort on:input=move |ev| antwort.set(event_target_value(&ev))></textarea>
            })}
            <div class="dienste">
                {move || if von_hand.get() { view! { <button type="button" class="klein" disabled=move || antwort.with(|a| a.trim().is_empty()) on:click=move |_| uebernimm.run(antwort.get_untracked())>"Antwort speichern"</button> }.into_any() }
                    else { view! { <button type="button" class="alt klein" on:click=einfuegen>"Antwort einfügen"</button> }.into_any() }}
            </div>
            <p class="leise">"Kopiert werden Frage, Schulart, Klasse und Lernzettel, keine Bilder. Du nutzt dort dein eigenes Konto. Unter 18? Frag vorher deine Eltern."</p>
        </details>
        {move || (lage.get() == Geraet::Ruht).then(|| view! { <button type="button" class="alt klein" on:click=move |_| schliesse()>"Schließen"</button> })}
    </div> })
}

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Chat>(format!("/api/chats/{id}"));
    let (text, fehler) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    let (bilder, laedt) = (RwSignal::new(Vec::<i64>::new()), RwSignal::new(0usize));
    let offen = Memo::new(move |_| g.wert.with(|w| matches!(w, Some(Ok(c)) if c.nachrichten.last().is_some_and(|n| matches!(n.stand, AntwortStand::Wartet | AntwortStand::Laeuft)))));
    let zahl = Memo::new(move |_| g.wert.with(|w| match w { Some(Ok(c)) => c.nachrichten.iter().filter(|n| !n.text.is_empty()).count(), _ => 0 }));
    let ende = NodeRef::<leptos::html::Div>::new();
    // Wie weit die offene Antwort ist. Der Verlauf wird erst neu gezeichnet, wenn sie fertig ist, sonst fängt Lomi mittendrin von vorn an.
    let verlauf = RwSignal::new(None::<(AntwortStand, String)>);
    // Kommt die Antwort sehr schnell, wäre Lomi sonst nur ein Aufblitzen.
    let haelt = RwSignal::new(false);
    let live = Memo::new(move |_| verlauf.with(|l| match l { Some((AntwortStand::Laeuft, t)) => t.clone(), _ => String::new() }));
    let grund = Memo::new(move |_| verlauf.with(|l| matches!(l, Some((AntwortStand::Wartet, t)) if !t.is_empty())));
    // Mitscrollen, außer jemand liest gerade weiter oben.
    let unten = move || ende.get_untracked().is_none_or(|e| e.get_bounding_client_rect().bottom() < window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0) + 260.0);
    Effect::new(move |_| if !live.with(String::is_empty) && unten() {
        request_animation_frame(move || if let Some(Some(e)) = ende.try_get_untracked() { e.scroll_into_view_with_bool(false) });
    });
    Effect::new(move |vorher: Option<usize>| { let n = zahl.get(); if n > 0 && (vorher.unwrap_or(0) == 0 || unten()) {
        set_timeout(move || if let Some(Some(e)) = ende.try_get_untracked() { e.scroll_into_view_with_bool(false) }, std::time::Duration::from_millis(60));
    } n });
    // Mit dem Grund wächst die Blase, und der Knopf „Ohne PC antworten“ kommt dazu.
    Effect::new(move |_| if grund.get() && unten() {
        set_timeout(move || if let Some(Some(e)) = ende.try_get_untracked() { e.scroll_into_view_with_bool(false) }, std::time::Duration::from_millis(60));
    });
    let lebt = StoredValue::new(());
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(250).await;
            if lebt.try_get_value().is_none() { break; }
            if offen.try_get_untracked() != Some(true) || haelt.try_get_untracked() != Some(false) { continue; }
            // Nur die laufende Antwort holen; der ganze Verlauf kommt, wenn sie fertig ist.
            let Ok(n) = hole::<Nachricht>(&format!("/api/chats/{id}/letzte")).await else { gloo_timers::future::TimeoutFuture::new(2000).await; continue };
            if !matches!(n.stand, AntwortStand::Wartet | AntwortStand::Laeuft) { g.neu(); continue; }
            let wartet = n.stand == AntwortStand::Wartet;
            let _ = verlauf.try_set(Some((n.stand, n.text)));
            if wartet { gloo_timers::future::TimeoutFuture::new(750).await; }
        }
    });
    let nimm = move |dateien: Vec<web_sys::File>| {
        if dateien.is_empty() { return; }
        fehler.set(String::new());
        let platz = 4usize.saturating_sub(bilder.with_untracked(Vec::len) + laedt.get_untracked());
        if dateien.len() > platz { fehler.set("Höchstens 4 Bilder auf einmal.".into()); }
        let dateien: Vec<_> = dateien.into_iter().take(platz).collect();
        laedt.update(|l| *l += dateien.len());
        spawn_local(async move {
            for f in dateien {
                let r = match bild::verkleinere(&f, KANTE).await { Ok(b) => sende_bild::<i64>(&format!("/api/chats/{id}/bild"), &b).await, Err(e) => Err(e) };
                match r { Ok(b) => { let _ = bilder.try_update(|x| x.push(b)); } Err(e) => { let _ = fehler.try_set(e); } }
                let _ = laedt.try_update(|l| *l -= 1);
            }
        });
    };
    let profil = lade::<Profil>("/api/profil");
    let stoff = lade::<String>(format!("/api/chats/{id}/stoff"));
    let mit_zettel = Signal::derive(move || stoff.wert.with(|w| matches!(w, Some(Ok(t)) if !t.trim().is_empty())));
    let zetteltext = Signal::derive(move || stoff.wert.get().and_then(Result::ok).unwrap_or_default());
    let gemerkte = gemerkt(OFFENE_FRAGE).and_then(|g| g.strip_prefix(&format!("{id}:")).map(String::from));
    // Nur für die gemerkte Frage aufgeklappt, die nächste beginnt wieder zugeklappt.
    let andere_offen = RwSignal::new(gemerkte.is_some());
    let (eigene, kopiert, lage) = (RwSignal::new(gemerkte), RwSignal::new(false), RwSignal::new(Geraet::Ruht));
    Effect::new(move |vorher: Option<bool>| {
        let da = eigene.with(Option::is_some);
        if !da && vorher == Some(true) { vergiss_offene_frage(); andere_offen.set(false); }
        da
    });
    let fertig = Signal::derive(move || {
        let Some(frage) = eigene.get() else { return String::new() };
        let p = profil.wert.get().and_then(Result::ok).unwrap_or_default();
        let (zettel, probe) = g.wert.with(|w| match w { Some(Ok(c)) => (c.zettel.as_ref().map(|z| z.1.clone()), c.probe.is_some()), _ => (None, false) });
        frage_fuer_eigene_ki(&p, zettel.as_deref(), &stoff.wert.get().and_then(Result::ok).unwrap_or_default(), probe, &frage)
    });
    let kopiere = move |()| {
        if let Some(f) = eigene.get_untracked() { merke(OFFENE_FRAGE, &format!("{id}:{f}")); }
        // Noch während des Tippens, sonst verbietet Safari das Kopieren.
        let kopie = window().navigator().clipboard().write_text(&fertig.get_untracked());
        spawn_local(async move {
            if wasm_bindgen_futures::JsFuture::from(kopie).await.is_ok() { let _ = kopiert.try_set(true); } else { let _ = fehler.try_set("Kopieren hat nicht geklappt.".into()); }
        });
    };
    // Speichert auch, wenn die Person das Gespräch inzwischen verlassen hat.
    let speichere = move |e: Eingefuegt| async move {
        let frage = e.frage.clone();
        match sende::<()>("POST", &format!("/api/chats/{id}/einfuegen"), &e).await {
            Ok(()) => { let _ = eigene.try_set(None); let _ = text.try_update(|t| if t.trim() == frage.trim() { t.clear() }); g.neu(); }
            Err(e) => { let _ = fehler.try_set(e); }
        }
    };
    let uebernimm = move |antwort: String| if let Some(frage) = eigene.get_untracked() { spawn_local(speichere(Eingefuegt { frage, antwort, geraet: false })); };
    let starte = move |()| {
        let (Some(frage), Some(Ok(stoff))) = (eigene.get_untracked(), stoff.wert.get_untracked()) else { return };
        if lage.get_untracked() != Geraet::Ruht { return; }
        // Nur bei einer Nachfrage („Erklär das genauer“) gehen die letzte Frage und ihre Antwort mit. Sonst verwirrt sie das.
        let vorher: Vec<(bool, String)> = if !geraet::ist_nachfrage(&frage) { vec![] } else { g.wert.with_untracked(|w| match w {
            Some(Ok(c)) => { let v: Vec<_> = c.nachrichten.iter().filter(|n| n.stand == AntwortStand::Fertig).collect(); v[v.len().saturating_sub(2)..].iter().map(|n| (n.von_ki, geraet::ohne_stellen(&n.text).chars().take(500).collect())).collect() }
            _ => vec![],
        }) };
        // Nur ein ganzes Paar: Das Modell erwartet Frage und Antwort im Wechsel.
        let vorher = if matches!(&vorher[..], [(false, _), (true, _)]) { vorher } else { vec![] };
        let suche = vorher.iter().map(|v| v.1.as_str()).take(1).chain([frage.as_str()]).collect::<Vec<_>>().join(" ");
        let rolle = |r: &str, t: &str| serde_json::json!({"role": r, "content": t});
        // Passt nichts, würde die KI nur etwas erfinden.
        let Some(stellen) = geraet::stellen(&stoff, &suche) else { fehler.set(geraet::NICHTS_GEFUNDEN.into()); return };
        let mut gespraech = vec![rolle("system", geraet::AUFTRAG)];
        gespraech.extend(vorher.iter().map(|(ki, t)| rolle(if *ki { "assistant" } else { "user" }, t)));
        gespraech.push(rolle("user", &format!("Lernzettel:\n{stellen}\n\nFrage: {}", frage.chars().take(800).collect::<String>())));
        fehler.set(String::new());
        lage.set(Geraet::Schreibt(String::new()));
        spawn_local(async move {
            let melde = Closure::<dyn FnMut(String, String)>::new(move |art: String, t: String| { let _ = lage.try_set(if art == "laden" { Geraet::Laedt(t) } else { Geraet::Schreibt(t) }); });
            let r = wasm_bindgen_futures::JsFuture::from(geraet_frage(&serde_json::Value::Array(gespraech).to_string(), &melde)).await;
            match r.map(|t| t.as_string().unwrap_or_default()) {
                Ok(antwort) if !antwort.is_empty() => speichere(Eingefuegt { antwort: geraet::geprueft(&antwort, &stoff, &suche), frage, geraet: true }).await,
                Ok(_) => { let _ = fehler.try_set("Die KI hat nichts geantwortet. Frag noch einmal.".into()); }
                Err(e) => { let _ = fehler.try_set(e.as_string().unwrap_or_else(|| "Die KI auf deinem Gerät hat nicht geklappt.".into())); }
            }
            let _ = lage.try_set(Geraet::Ruht);
        });
    };
    let ohne_pc = move |t: String| {
        if lage.get_untracked() != Geraet::Ruht { return; }
        fehler.set(String::new());
        kopiert.set(false);
        eigene.set(Some(t));
        // Schon einmal geladen: gleich antworten.
        if mit_zettel.get_untracked() && geraet_stand() == "bereit" { starte(()); }
    };
    let sendet = RwSignal::new(false);
    let kann = move || !sendet.get() && !offen.get() && laedt.get() == 0 && (!text.with(|t| t.trim().is_empty()) || !bilder.with(Vec::is_empty));
    let los = move || {
        if !untrack(kann) { return; }
        sendet.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<()>("POST", &format!("/api/chats/{id}"), &NeueNachricht { text: text.get_untracked(), bilder: bilder.get_untracked() }).await {
                Ok(()) => {
                    let _ = (verlauf.try_set(None), haelt.try_set(true));
                    set_timeout(move || { let _ = haelt.try_set(false); }, std::time::Duration::from_millis(1500));
                    let _ = text.try_set(String::new()); let _ = bilder.try_set(vec![]);
                    g.neu();
                }
                Err(e) => { let _ = fehler.try_set(e); }
            }
            let _ = sendet.try_set(false);
        });
    };
    view! {
        {g.zeige(move |c| view! {
            <div class="chat">
                <p class="leise"><a href="#/chat">"Alle Gespräche"</a>{c.zettel.map(|(z, t)| view! { " · Lernzettel: " <a href=format!("#/zettel/{z}")>{t}</a> })}{c.probe.map(|(b, t)| view! { " · Probearbeit: " <a href=format!("#/probe/{b}")>{t}</a> })}</p>
                {c.nachrichten.is_empty().then(|| view! { <div class="blase ki"><p>"Hallo! Was möchtest du wissen? Du kannst auch ein Foto schicken oder dir eine Grafik wünschen."</p></div> })}
                {let letzte = c.nachrichten.last().map(|n| n.id);
                let gefragt = StoredValue::new(c.nachrichten.iter().rev().find(|n| !n.von_ki).map(|n| n.text.clone()).unwrap_or_default()); c.nachrichten.into_iter().map(|n| {
                    let zeichnen = n.von_ki && n.stand == AntwortStand::Fertig && n.grafik.is_none() && Some(n.id) == letzte;
                    let klasse = if n.von_ki { "blase ki" } else { "blase ich" };
                    let offene = matches!(n.stand, AntwortStand::Wartet | AntwortStand::Laeuft);
                    let anfang = (n.stand, n.text.clone());
                    let jetzt = Memo::new(move |_| verlauf.get().unwrap_or_else(|| anfang.clone()));
                    let wartet = Memo::new(move |_| !haelt.get() && jetzt.with(|j| j.0 == AntwortStand::Wartet));
                    let innen = match n.stand {
                        AntwortStand::Wartet | AntwortStand::Laeuft => {
                            let denkt = Memo::new(move |_| jetzt.with(|(s, t)| *s == AntwortStand::Wartet || t.is_empty()));
                            let spruch = Signal::derive(move || if !wartet.get() { "Lomi denkt nach".to_string() } else { jetzt.with(|(_, t)| if t.is_empty() { "Gleich bist du dran".into() } else { format!("{t} Die Antwort kommt automatisch, sobald es weitergeht.") }) });
                            view! { {move || if denkt.get() { view! { <Denkt text=spruch/> }.into_any() } else { (move || jetzt.with(|j| antwort_text(&j.1))).into_any() }} }.into_any()
                        }
                        AntwortStand::Fehler => view! { <p class="fehler">{n.text}</p> }.into_any(),
                        AntwortStand::Fertig if n.von_ki => antwort_text(&n.text).into_any(),
                        AntwortStand::Fertig => view! { <p class="abschrift">{n.text}</p> }.into_any(),
                    };
                    view! { <div class=klasse>
                        {(!n.bilder.is_empty()).then(|| view! { <div class="bilder">{n.bilder.iter().map(|b| view! { <img src=adresse(&format!("/api/chatbild/{b}")) alt="Dein Bild"/> }).collect_view()}</div> })}
                        {innen}
                        {n.grafik.map(|g| view! { <GrafikBild g/><p class="leise">"Von der KI gezeichnet. Prüfe, ob alles stimmt."</p> })}
                        {move || (offene && wartet.get() && !gefragt.with_value(String::is_empty)).then(|| view! { <button class="alt klein" disabled=move || stoff.wert.with(Option::is_none) on:click=move |_| ohne_pc(gefragt.get_value())>"Ohne PC antworten"</button> })}
                        {match n.herkunft {
                            Herkunft::Eingefuegt if n.von_ki => Some("Aus einer anderen App eingefügt. Prüfe, ob alles stimmt."),
                            Herkunft::Geraet if n.von_ki => Some("Von der kleinen KI auf deinem Gerät. Sie macht öfter Fehler: Vergleiche mit dem Lernzettel."),
                            _ => None,
                        }.map(|t| view! { <p class="leise">{t}</p> })}
                        {zeichnen.then(|| view! { <button class="alt klein" on:click=move |_| { text.set("Zeichne dazu eine passende Grafik.".into()); los() }>"Als Grafik zeigen"</button> })}
                    </div> }
                }).collect_view()}
            </div>
        })}
        <Sicher text="Gespräch löschen" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/chats/{id}"), &()).await { Ok(()) => gehe("/chat"), Err(e) => fehler.set(e) } })/>
        <div node_ref=ende></div>
        <form class="schreiben glas" on:submit=move |ev| { ev.prevent_default(); los() }>
            <textarea rows="1" aria-label="Deine Frage" placeholder="Schreib deine Frage …" maxlength="4000" prop:value=text on:input=move |ev| text.set(event_target_value(&ev))
                on:keydown=move |ev| if ev.key() == "Enter" && !ev.shift_key() && !ev.is_composing() && window().match_media("(pointer:fine)").ok().flatten().is_some_and(|m| m.matches()) { ev.prevent_default(); los() }
                on:paste=move |ev: web_sys::ClipboardEvent| {
                    let Some(d) = ev.clipboard_data() else { return };
                    let v: Vec<_> = d.files().map(|l| (0..l.length()).filter_map(|i| l.get(i)).filter(|f| f.type_().starts_with("image/")).collect()).unwrap_or_default();
                    if !v.is_empty() { ev.prevent_default(); nimm(v) }
                }></textarea>
            {move || (!bilder.with(Vec::is_empty) || laedt.get() > 0).then(|| view! { <div class="bilder">
                {bilder.get().into_iter().map(|b| view! { <button type="button" class="bildweg" aria-label="Bild entfernen" on:click=move |_| bilder.update(|x| x.retain(|y| *y != b))><img src=adresse(&format!("/api/chatbild/{b}")) alt=""/><span aria-hidden="true">"✕"</span></button> }).collect_view()}
                {(laedt.get() > 0).then(|| view! { <span class="leise" role="status">"Bild wird geladen …"</span> })}
            </div> })}
            <p class="fehler" role="alert">{fehler}</p>
            <OhnePc frage=eigene lage stoff=zetteltext mit_zettel starte fertig kopiert andere_offen kopiere uebernimm fehler/>
            <div class="leiste">
                <label class="knopf alt klein">"Foto"<input type="file" accept="image/*" capture="environment" on:change=move |ev| nimm(bild::dateien(&ev))/></label>
                <label class="knopf alt klein">"Bild"<input type="file" accept="image/*" multiple on:change=move |ev| nimm(bild::dateien(&ev))/></label>
                <button type="button" class="alt klein" disabled=move || offen.get() || text.with(|t| t.trim().is_empty()) || stoff.wert.with(Option::is_none) on:click=move |_| ohne_pc(text.get_untracked())>"Ohne PC"</button>
                <button class="klein" disabled=move || !kann()>"Senden"</button>
            </div>
        </form>
    }
}
