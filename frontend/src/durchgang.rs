//! Lernen in einer Station: ein Durchgang über den ganzen Bildschirm. Erst ein Konzept, dann gleich üben, am Ende die Fehler noch einmal.
//! Ob es stimmt, zeigt die App sofort. Der Server hält jede Antwort fest, deshalb geht es nach einer Pause genau dort weiter.
use crate::{aufgabe::{Aufgeloest, Eingabe, abgabe}, figur::{Figur, Spricht}, glas::{Symbol, tick}, netz::*, pfad::Lauf, zettel::{AufgabenBild, GrafikBild, MusterBild}};
use gemeinsam::lernpfad::SchrittRef;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq)]
enum Bild { Stueck(usize), Halbzeit, Fehlerrunde, Ende }

/// Ein laufender Durchgang. `bild` trägt eine Nummer, damit auch dasselbe Stück beim zweiten Mal neu erscheint.
#[derive(Clone, Copy)]
struct Spiel {
    l: Lauf,
    ort: StationsOrt,
    d: RwSignal<Durchgang>,
    bild: RwSignal<(u32, Bild)>,
    serie: RwSignal<u32>,
    seit: StoredValue<f64>,
    warten: StoredValue<VecDeque<StueckAntwort>>,
    fehlerrunde: StoredValue<bool>,
    halbzeit: StoredValue<bool>,
}

impl Spiel {
    fn neu(l: Lauf, ort: StationsOrt, d: Durchgang) -> Self {
        let halb = 2 * d.erledigt() as usize >= d.stuecke.len();
        // Sind nur noch Fehler übrig, weiß die Person schon, was kommt.
        let nur_fehler = d.naechstes().is_none();
        let s = Self { l, ort, d: RwSignal::new(d), bild: RwSignal::new((0, Bild::Ende)), serie: RwSignal::new(0), seit: StoredValue::new(0.0), warten: StoredValue::new(VecDeque::new()), fehlerrunde: StoredValue::new(nur_fehler), halbzeit: StoredValue::new(halb) };
        s.weiter(None);
        s
    }
    fn zeige(self, b: Bild) {
        self.seit.set_value(js_sys::Date::now());
        self.bild.update(|x| *x = (x.0 + 1, b));
        window().scroll_to_with_x_and_y(0.0, 0.0);
    }
    /// Das nächste neue Stück, danach die Fehler reihum, dann das Ende.
    fn weiter(self, nach: Option<usize>) {
        let (neu, fehler, halb) = self.d.with_untracked(|d| (d.naechstes(), d.naechster_fehler(nach), d.stuecke.len() >= 10 && 2 * d.erledigt() as usize >= d.stuecke.len()));
        match (neu, fehler) {
            (Some(_), _) if halb && !self.halbzeit.get_value() => { self.halbzeit.set_value(true); self.zeige(Bild::Halbzeit); }
            (Some(n), _) => self.zeige(Bild::Stueck(n)),
            (None, Some(n)) if self.fehlerrunde.get_value() => self.zeige(Bild::Stueck(n)),
            (None, Some(_)) => { self.fehlerrunde.set_value(true); self.zeige(Bild::Fehlerrunde); }
            (None, None) => self.ende(),
        }
    }
    fn antworte(self, stelle: usize, antwort: String) -> Geprueft {
        let g = self.d.try_update(|d| d.antworte(stelle, &antwort)).flatten().unwrap_or_default();
        let aufgabe = self.d.with_untracked(|d| d.stuecke.get(stelle).is_some_and(|s| s.uebung.is_some()));
        if aufgabe { self.serie.update(|s| *s = if g.stimmt() { *s + 1 } else { 0 }); }
        let sekunden = ((js_sys::Date::now() - self.seit.get_value()) / 1000.0).round().clamp(1.0, 180.0) as u32;
        self.warten.update_value(|w| w.push_back(StueckAntwort { einheit: self.ort.einheit, art: self.ort.art, stelle, antwort, sekunden }));
        if self.warten.with_value(VecDeque::len) == 1 { self.sende_alle(); }
        g
    }
    /// Schickt die Antworten der Reihe nach, damit keine die andere überholt. Ohne Netz versucht die App es eine Weile weiter.
    fn sende_alle(self) {
        let Self { l, warten, .. } = self;
        spawn_local(async move {
            let mut versuch = 0;
            while let Some(Some(a)) = warten.try_with_value(|w| w.front().cloned()) {
                match sende::<()>("POST", &format!("/api/pfade/{}/antwort", l.id), &a).await {
                    Err(e) if versuch < 5 => { versuch += 1; let _ = l.fehler.try_set(if e.starts_with("Keine Verbindung") { "Keine Verbindung. Mach ruhig weiter, ich sende deine Antworten gleich noch einmal.".into() } else { e }); gloo_timers::future::TimeoutFuture::new(1500 * versuch).await; continue; }
                    r => { if r.is_ok() { let _ = l.fehler.try_set(String::new()); } versuch = 0; }
                }
                let _ = warten.try_update_value(VecDeque::pop_front);
            }
        });
    }
    fn ende(self) {
        self.zeige(Bild::Ende);
        spawn_local(async move {
            while self.warten.try_with_value(|w| !w.is_empty()) == Some(true) { gloo_timers::future::TimeoutFuture::new(50).await; }
            if self.bild.try_get_untracked().is_some() { self.l.melde(self.ort); }
        });
    }
}

/// `kopf`: wo im Pfad man gerade ist.
#[component]
pub fn Durchgang_(l: Lauf, ort: StationsOrt, kopf: String) -> impl IntoView {
    let spiel = RwSignal::new(None::<Spiel>);
    spawn_local(async move {
        let r = sende::<Durchgang>("POST", &format!("/api/pfade/{}/durchgang", l.id), &ort).await;
        // Inzwischen kann die Person schon wieder auf dem Weg sein.
        match r { Ok(d) => if spiel.try_get_untracked().is_some() { spiel.set(Some(Spiel::neu(l, ort, d))) }, Err(e) => { let _ = l.fehler.try_set(e); } }
    });
    let anteil = move || spiel.get().map_or(0, |s| s.d.with(|d| 100 * d.geschafft() as usize / d.stuecke.len().max(1)));
    let serie = move || spiel.get().map_or(0, |s| s.serie.get());
    view! { <div class="lernraum assistent durchgang">
        <div class="assistent-kopf">
            <button type="button" class="glas rund" aria-label="Unterbrechen. Dein Stand bleibt gespeichert." on:click=move |_| l.zum_weg()><Symbol name="zu"/></button>
            <div class="dg-stand">
                {move || (serie() >= 2).then(|| view! { <p class="dg-serie" role="status"><Symbol name="blitz"/>{format!("{} richtig in Folge", serie())}</p> })}
                <div class="fortschritt" role="progressbar" aria-label="Fortschritt" aria-valuemin="0" aria-valuemax="100" aria-valuenow=anteil><i style=move || format!("width:{}%", anteil().max(3))></i></div>
            </div>
        </div>
        {move || match spiel.get().filter(|_| l.bereit()) {
            None => view! { <div class="dg-warte"><Figur pose="denkt"/><p class="leise" role="status">{kopf.clone()}</p></div> }.into_any(),
            Some(s) => view! { <For each=move || [s.bild.get()] key=|b| b.0 children=move |(_, b)| match b {
                Bild::Stueck(i) => s.d.with_untracked(|d| d.stuecke.get(i).cloned()).map(|x| match x.uebung {
                    None => view! { <Konzept s stelle=i r=x.schritt/> }.into_any(),
                    Some(u) => view! { <Ueben s stelle=i u r=x.schritt/> }.into_any(),
                }).into_any(),
                Bild::Halbzeit => view! { <Zwischen pose="jubelt" titel="Du lernst richtig!".to_string() text="Jede Aufgabe macht dich besser. Weiter so!"><button type="button" class="dg-knopf" on:click=move |_| s.weiter(None)>"Weiter"</button></Zwischen> }.into_any(),
                Bild::Fehlerrunde => { let n = s.d.with_untracked(|d| d.fehler().len()); view! { <Zwischen pose="zeigt" titel="Komm, wir schauen uns die Fehler an.".to_string() text=if n == 1 { "Eine Aufgabe kommt noch einmal. Stimmt sie, hast du es geschafft." } else { "Diese Aufgaben kommen noch einmal. Stimmen alle, hast du es geschafft." }>
                    <button type="button" class="dg-knopf" on:click=move |_| s.weiter(None)>"Weiter"</button><button type="button" class="dg-knopf blass" on:click=move |_| s.ende()>"Später"</button></Zwischen> }.into_any() }
                Bild::Ende => view! { <div class="dg-warte"><Figur pose="jubelt"/><p class="leise" role="status">"Einen Moment …"</p></div> }.into_any(),
            }/> }.into_any(),
        }}
        <p class="fehler dg-fehler" role="alert">{l.fehler}</p>
    </div> }
}

/// Kurze Pause zwischendurch mit großer Figur.
#[component]
fn Zwischen(pose: &'static str, titel: String, text: &'static str, children: Children) -> impl IntoView {
    view! { <div class="assistent-mitte dg-zwischen"><div class="schritt"><Figur pose/><div class="sprechblase oben-spitze"><h1>{titel}</h1><p>{text}</p></div></div></div>
        <div class="assistent-fuss dg-fuss">{children()}</div> }
}

fn marke(klasse: &'static str, symbol: &'static str, text: &'static str) -> impl IntoView { view! { <p class=format!("dg-marke {klasse}")><Symbol name=symbol/>{text}</p> } }

/// Text mit farbigen Begriffen.
fn bunt(text: &str, begriffe: &[String]) -> impl IntoView + use<> {
    hervorheben(text, begriffe).into_iter().map(|(an, t)| if an { view! { <em>{t.to_string()}</em> }.into_any() } else { t.to_string().into_any() }).collect_view()
}

/// Ein langer Text in kleinen Absätzen aus höchstens zwei Sätzen.
fn absaetze(text: &str, begriffe: &[String]) -> impl IntoView + use<> { saetze(text).chunks(2).map(|s| view! { <p>{bunt(&s.join(" "), begriffe)}</p> }).collect_view() }

fn kapitel(l: Lauf, id: i64) -> Option<(i64, Kapitel)> { l.inhalte.with_untracked(|i| i.values().find_map(|z| Some((z.kurz.id, z.kapitel.iter().find(|k| k.id == id)?.clone())))) }

// ── Erklären ──────────────────────────────────────────────────────────────

#[component]
fn Konzept(s: Spiel, stelle: usize, r: Option<SchrittRef>) -> impl IntoView {
    let anders = RwSignal::new(false);
    let mehr_da = NodeRef::<leptos::html::Div>::new();
    // Was neu dazukommt, soll man auch sehen.
    Effect::new(move |_| if let Some(d) = mehr_da.get() { d.scroll_into_view(); });
    let da = r.and_then(|r| Some((r.schritt, kapitel(s.l, r.zettel)?)));
    let zettel = da.as_ref().map(|d| d.1.0);
    let karte = da.map(|(n, (_, k))| {
        let i = k.inhalt;
        let text = i.erklaerschritte.get(n as usize).cloned().unwrap_or_else(|| i.ueberblick.clone());
        // Steht vorn ein Stichwort, ist es schon die Überschrift.
        let ohne = match stichwort(&text) { (Some(_), t) => t.to_string(), _ => text.clone() };
        let titel = i.schritt_titel(n).unwrap_or_else(|| k.thema.clone());
        let hier: Vec<String> = i.begriffe_in(n).into_iter().cloned().collect();
        let mehr = StoredValue::new((hier.clone(), i.ueberblick.clone()));
        view! {
            {marke("neu", "idee", "Neues Konzept")}
            <h1>{titel.clone()}</h1>
            {(normal(&titel) != normal(&k.thema)).then(|| view! { <p class="dg-thema">{k.thema.clone()}</p> })}
            <div class="lesetext dg-text">{absaetze(&ohne, &i.begriffe)}</div>
            {i.abbildungen.iter().filter(|a| a.schritt == n as usize).map(|a| view! { <GrafikBild g=a.grafik.clone()/> }).collect_view()}
            {i.muster.iter().filter(|d| d.schritt == n as usize).map(|d| view! { <MusterBild d=d.clone()/> }).collect_view()}
            {i.beispiele.iter().filter(|b| b.schritt == n as usize).map(|b| view! { <div class="dg-beispiel"><strong>"Beispiel"</strong><p>{b.text.clone()}</p></div> }).collect_view()}
            {move || anders.get().then(|| { let (b, u) = mehr.get_value(); view! { <div class="dg-anders" role="status" node_ref=mehr_da><strong>"Noch einmal kurz"</strong><p>{u}</p>
                {(!b.is_empty()).then(|| view! { <dl class="begriffe">{b.iter().map(|x| { let (w, t) = stichwort(x); view! { <div><dt>{w.unwrap_or_default().to_string()}</dt><dd>{t.to_string()}</dd></div> } }).collect_view()}</dl> })}</div> } })}
        }
    });
    view! {
        <div class="assistent-mitte"><div class="schritt dg-konzept">{karte}</div></div>
        <div class="assistent-fuss dg-fuss">
            <button type="button" class="dg-knopf" on:click=move |_| { s.antworte(stelle, String::new()); tick(); s.weiter(Some(stelle)); }>"Verstanden"</button>
            <button type="button" class="dg-knopf blass" on:click=move |_| if anders.get_untracked() { crate::chat::beginne(zettel, None, s.l.fehler) } else { anders.set(true) }>{move || if anders.get() { "Frag die KI" } else { "Nochmal erklären" }}</button>
        </div>
    }
}

// ── Üben ──────────────────────────────────────────────────────────────────

/// Wie eine Aufgabe zu bedienen ist.
#[derive(Clone, PartialEq)]
enum Art { Wahl, Paare, Woerter, Feld, Selbst }

fn art(a: &Aufgabe) -> Art {
    match &a.form {
        Form::Frei => Art::Selbst,
        Form::Auswahl { mehrere: false, .. } => Art::Wahl,
        Form::Zuordnen { links, rechts, richtig } if a.grafik.is_none() && a.bild.is_none() && links.len() == rechts.len() && links.len() <= 6 && (0..rechts.len()).all(|i| richtig.contains(&i)) => Art::Paare,
        Form::Luecken { loesungen, woerter, .. } if loesungen.iter().all(|l| l.iter().any(|x| woerter.contains(x))) => Art::Woerter,
        _ => Art::Feld,
    }
}

#[component]
fn Ueben(s: Spiel, stelle: usize, u: Uebung, r: Option<SchrittRef>) -> impl IntoView {
    let a = u.aufgabe.clone();
    let art = art(&a);
    let (wert, erg) = (RwSignal::new(String::new()), RwSignal::new(None::<Geprueft>));
    let aufgabe = StoredValue::new(a.clone());
    let nochmal = s.fehlerrunde.get_value();
    let gib_ab = move |antwort: String| {
        if erg.with_untracked(Option::is_some) { return; }
        let g = s.antworte(stelle, antwort);
        if g.stimmt() { tick(); }
        erg.set(Some(g));
    };
    let pruefe = move || gib_ab(aufgabe.with_value(|a| abgabe(a, &wert.get_untracked())));
    // Selbst antworten: erst schreiben, dann mit der Lösung vergleichen. Der Text verlässt das Gerät nicht.
    let gedanken = StoredValue::new(u.gedanken());
    let (vergleicht, steht_da) = (RwSignal::new(false), RwSignal::new(vec![false; gedanken.with_value(Vec::len)]));
    let bewerte = move |alles: Option<bool>| gib_ab(serde_json::to_string(&steht_da.with_untracked(|d| alles.map_or_else(|| d.clone(), |a| vec![a; d.len()]))).unwrap_or_default());
    let unfertig = move || wert.with(|w| aufgabe.with_value(|a| !matches!(a.form, Form::Ordnen { .. }) && unfertig(a, w)));

    // Tipps: der eigene der Aufgabe, sonst die gespeicherten, zuletzt die Stelle aus der Erklärung.
    let k = kapitel(s.l, a.kapitel).map(|k| k.1);
    let schritt = r.map(|r| r.schritt).or_else(|| { let (k, f) = (k.as_ref()?, u.frage?); let i = k.inhalt.fragen.iter().position(|x| x.id == f.frage)?; k.inhalt.schritt_je_frage().get(i).copied() });
    let erklaert = StoredValue::new(schritt.and_then(|n| k.as_ref()?.inhalt.erklaerschritte.get(n as usize).cloned()));
    let (tipps, hilfe) = (RwSignal::new(0usize), RwSignal::new((!a.tipp.is_empty() || u.frage.is_none()).then(|| Hilfe { tipps: Some(a.tipp.clone()).filter(|t| !t.is_empty()).into_iter().collect(), erklaerung: String::new() })));
    let (frage, laedt) = (u.frage, StoredValue::new(false));
    let hole_hilfe = move || {
        let Some(f) = frage.filter(|_| !laedt.get_value()) else { return };
        laedt.set_value(true);
        spawn_local(async move { let h = hole::<Hilfe>(&format!("/api/hilfe/{}/{}", f.zettel, f.frage)).await.unwrap_or_default(); let _ = hilfe.try_set(Some(h)); });
    };
    let alle_tipps = move || hilfe.with(|h| h.as_ref().is_some_and(|h| tipps.get() >= h.tipps.len() + usize::from(erklaert.with_value(Option::is_some))));
    Effect::new(move |_| if erg.with(Option::is_some) { hole_hilfe() });

    let pose = Signal::derive(move || erg.with(|e| match e { None => "zeigt", Some(g) if g.stimmt() => "jubelt", _ => "ruht" }));
    let begriffe = k.as_ref().map(|k| k.inhalt.begriffe.clone()).unwrap_or_default();
    let eingabe = match (&art, &a.form) {
        (Art::Wahl, Form::Auswahl { optionen, richtig, .. }) => wahl(optionen.clone(), richtig[0], wert, erg).into_any(),
        (Art::Paare, Form::Zuordnen { links, rechts, richtig }) => paare(links.clone(), rechts.clone(), richtig.clone(), Callback::new(move |w| { wert.set(w); pruefe(); })).into_any(),
        (Art::Woerter, Form::Luecken { text, woerter, .. }) => woerter_wahl(text.clone(), woerter.clone(), wert, erg).into_any(),
        (Art::Selbst, _) => (move || {
            if !vergleicht.get() { return view! { <textarea class="freitext dg-kopf" rows=aufgabe.with_value(|a| (a.punkte * 2).clamp(3, 8)) aria-label="Deine Antwort" placeholder="Schreib aus dem Kopf auf, was du weißt. Stichworte reichen." prop:value=move || wert.get() on:input=move |ev| wert.set(event_target_value(&ev))></textarea> }.into_any(); }
            let (text, g) = (wert.get_untracked(), gedanken.get_value());
            view! { <div class="dg-vergleich">
                {(!text.trim().is_empty()).then(|| view! { <p class="leise">"Deine Antwort"</p><p class="box abschrift">{text}</p> })}
                <p class="leise">{if g.len() > 1 { "Das gehört hinein. Tippe an, was bei dir steht." } else { "Richtig ist" }}</p>
                {if g.len() == 1 { view! { <p class="box loesung abschrift">{g[0].clone()}</p> }.into_any() } else { g.into_iter().enumerate().map(|(i, t)| { let an = move || steht_da.with(|d| d[i]); view! {
                    <button type="button" class="dg-pille gedanke" class:an=an role="checkbox" aria-checked=move || an().to_string() disabled=move || erg.with(Option::is_some) on:click=move |_| steht_da.update(|d| d[i] = !d[i])><span class="buchstabe kasten" aria-hidden="true"><Symbol name="haken"/></span><span>{t}</span></button> } }).collect_view().into_any() }}</div> }.into_any()
        }).into_any(),
        _ => (move || match erg.get() {
            None => view! { <Eingabe a=aufgabe.get_value() name="Antwort".to_string() wert/> }.into_any(),
            Some(g) => view! { <Aufgeloest a=aufgabe.get_value() antwort=abgabe(&aufgabe.get_value(), &wert.get_untracked()) teile=g.teile/> }.into_any(),
        }).into_any(),
    };
    let (mit_pruefen, feld, selbst) = (art != Art::Paare, matches!(art, Art::Feld | Art::Selbst), art == Art::Selbst);
    view! {
        <div class="assistent-mitte"><div class="schritt dg-ueben" on:keydown=move |ev| {
            // Eingabetaste prüft, wenn jemand etwas getippt hat.
            let getippt = ev.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlInputElement>(t).ok()).is_some();
            if ev.key() == "Enter" && getippt && !unfertig() { ev.prevent_default(); pruefe(); }
        }>
            {if nochmal { marke("fehler", "kreislauf", "Vorheriger Fehler").into_any() } else if u.alt { marke("alt", "uhr", "Altes Thema").into_any() } else { marke("", "ziel", if selbst { "Aus dem Kopf" } else { a.art().name() }).into_any() }}
            <Spricht pose><h1>{bunt(&a.text, &begriffe)}</h1></Spricht>
            {(!a.material.is_empty()).then(|| view! { <div class="material abschrift">{a.material.clone()}</div> })}
            {a.grafik.clone().map(|g| view! { <GrafikBild g/> })}
            {a.bild.clone().map(|b| view! { <AufgabenBild b/> })}
            {eingabe}
            {move || (tipps.get() > 0 && !vergleicht.get() && erg.with(Option::is_none)).then(|| match hilfe.get() {
                None => view! { <p class="leise" role="status">"Ich suche einen Tipp …"</p> }.into_any(),
                Some(h) => view! { <div role="status">
                    {h.tipps.iter().take(tipps.get()).map(|t| view! { <p class="dg-tipp"><Symbol name="idee"/><span>{t.clone()}</span></p> }).collect_view()}
                    {(tipps.get() > h.tipps.len()).then(|| view! { <div class="dg-tipp"><Symbol name="lernen"/><span>{match erklaert.get_value() { Some(t) => format!("So steht es in der Erklärung: {t}"), None => "Zu dieser Aufgabe gibt es keinen Tipp.".into() }}</span></div> })}
                </div> }.into_any(),
            })}
            {move || erg.with(Option::is_some).then(|| { let t = if selbst && gedanken.with_value(Vec::len) == 1 { String::new() } else { aufgabe.with_value(|a| a.loesung.clone()) }; if t.is_empty() { hilfe.get().map(|h| h.erklaerung).unwrap_or_default() } else { t } }).filter(|t| !t.is_empty()).map(|t| view! { <div class="dg-darum"><strong>"Darum"</strong><p>{t}</p></div> })}
            <Show when=move || erg.with(Option::is_some)><crate::melden::Melden ort=MeldeOrt::Pfad { pfad: s.l.id, einheit: s.ort.einheit, art: s.ort.art, stelle }/></Show>
        </div></div>
        <div class="assistent-fuss dg-fuss">{move || match erg.get() {
            None if selbst && vergleicht.get() && gedanken.with_value(Vec::len) == 1 => view! { <p class="leise dg-hinweis">"Stand das so ähnlich bei dir? Sei ehrlich zu dir."</p><div class="dg-reihe">
                <button type="button" class="dg-knopf blass" on:click=move |_| bewerte(Some(false))>"Noch nicht"</button>
                <button type="button" class="dg-knopf" on:click=move |_| bewerte(Some(true))>"Ja, stimmt"</button></div> }.into_any(),
            None if selbst && vergleicht.get() => view! { <button type="button" class="dg-knopf" on:click=move |_| bewerte(None)>{move || match steht_da.with(|d| (d.iter().filter(|x| **x).count(), d.len())) { (0, _) => "Davon hatte ich nichts".to_string(), (a, b) if a == b => "Ich hatte alles".into(), (a, b) => format!("Ich hatte {a} von {b}") }}</button> }.into_any(),
            None if selbst => view! { <div class="dg-reihe">
                <button type="button" class="dg-knopf blass" disabled=alle_tipps on:click=move |_| { hole_hilfe(); tipps.update(|t| *t += 1) }>"Tipp"</button>
                <button type="button" class="dg-knopf" class:blass=move || wert.with(|w| w.trim().is_empty()) on:click=move |_| if wert.with_untracked(|w| w.trim().is_empty()) { vergleicht.set(true); bewerte(Some(false)) } else { vergleicht.set(true) }>{move || if wert.with(|w| w.trim().is_empty()) { "Weiß ich nicht" } else { "Vergleichen" }}</button></div> }.into_any(),
            None if mit_pruefen => view! { <div class="dg-reihe">
                <button type="button" class="dg-knopf blass" disabled=alle_tipps on:click=move |_| { hole_hilfe(); tipps.update(|t| *t += 1) }>"Tipp"</button>
                <button type="button" class="dg-knopf" disabled=unfertig on:click=move |_| pruefe()>"Überprüfen"</button></div> }.into_any(),
            None => view! { <p class="leise dg-hinweis">"Tippe zwei Karten an, die zusammengehören."</p> }.into_any(),
            Some(g) => view! { <Rueck s stelle gut=g.stimmt() nochmal loesung=if feld { String::new() } else { aufgabe.with_value(Aufgabe::loesungstext) }/> }.into_any(),
        }}</div>
    }
}

/// Ob es stimmt, was richtig gewesen wäre und wie es weitergeht.
#[component]
fn Rueck(s: Spiel, stelle: usize, gut: bool, nochmal: bool, loesung: String) -> impl IntoView {
    let knopf = NodeRef::<leptos::html::Button>::new();
    // Mit der Tastatur geht es sofort weiter.
    Effect::new(move |_| if let Some(k) = knopf.get() { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); let _ = k.focus_with_options(&o); });
    let kurz = !gut && !loesung.is_empty() && loesung.chars().count() <= 140;
    let paare = s.d.with_untracked(|d| d.stuecke[stelle].uebung.as_ref().is_some_and(|u| art(&u.aufgabe) == Art::Paare));
    let titel = match (gut, nochmal) { (true, true) => "Jetzt sitzt es!", (true, false) => ["Richtig!", "Stark!", "Genau!", "Super!"][stelle % 4], (false, _) if paare => "Fast! Nicht alles auf Anhieb", _ => "Noch nicht richtig" };
    view! { <div class="dg-rueck" class:gut=gut class:schlecht=!gut>
        <div role="status"><strong><Symbol name=if gut { "haken" } else { "kreislauf" }/>{titel}</strong>
            {(kurz && !paare).then(|| view! { <p>"Richtig ist: "<b>{loesung.clone()}</b></p> })}
            {(!gut && !nochmal).then(|| view! { <p>"Das kommt am Ende noch einmal."</p> })}</div>
        <button type="button" class="dg-knopf" node_ref=knopf on:click=move |_| s.weiter(Some(stelle))>"Weiter"</button>
    </div> }
}

/// Eine Antwort aus mehreren.
fn wahl(optionen: Vec<String>, richtig: usize, wert: RwSignal<String>, erg: RwSignal<Option<Geprueft>>) -> impl IntoView {
    let an = move |i: usize| wert.with(|w| *w == format!("[{i}]"));
    let fertig = move || erg.with(Option::is_some);
    view! { <div class="dg-wahl" role="radiogroup" aria-label="Antworten">{optionen.into_iter().enumerate().map(|(i, o)| view! {
        <button type="button" class="dg-pille" role="radio" aria-checked=move || an(i).to_string() class:an=move || an(i) class:gut=move || fertig() && i == richtig class:schlecht=move || fertig() && an(i) && i != richtig disabled=fertig on:click=move |_| wert.set(format!("[{i}]"))>
            {o}{move || (fertig() && (i == richtig || an(i))).then(|| view! { <Symbol name=if i == richtig { "haken" } else { "zu" }/> })}</button> }).collect_view()}</div> }
}

/// Zwei Spalten: links und rechts antippen, was zusammengehört. Bewertet wird, was zuerst angetippt wurde.
fn paare(links: Vec<String>, rechts: Vec<String>, richtig: Vec<usize>, fertig: Callback<String>) -> impl IntoView {
    let n = links.len();
    let (l, r, falsch) = (RwSignal::new(None::<usize>), RwSignal::new(None::<usize>), RwSignal::new(None::<(usize, usize)>));
    let da = RwSignal::new(vec![false; n]);
    let erste = StoredValue::new(vec![None::<usize>; n]);
    let richtig = StoredValue::new(richtig);
    let pruefe = move || {
        let (Some(a), Some(b)) = (l.get_untracked(), r.get_untracked()) else { return };
        l.set(None);
        r.set(None);
        erste.update_value(|e| { e[a].get_or_insert(b); });
        if richtig.with_value(|x| x[a] == b) {
            tick();
            da.update(|d| d[a] = true);
            if da.with_untracked(|d| d.iter().all(|x| *x)) { fertig.run(erste.with_value(|e| serde_json::to_string(e).unwrap_or_default())); }
        } else {
            falsch.set(Some((a, b)));
            set_timeout(move || { let _ = falsch.try_set(None); }, std::time::Duration::from_millis(600));
        }
    };
    let rechts_da = move |i: usize| da.with(|d| richtig.with_value(|x| x.iter().position(|y| *y == i)).is_some_and(|a| d[a]));
    view! { <div class="dg-paare">
        <div role="group" aria-label="Begriffe">{links.into_iter().enumerate().map(|(i, t)| view! { <button type="button" class="dg-pille" class:an=move || l.get() == Some(i) class:gut=move || da.with(|d| d[i]) class:schlecht=move || falsch.get().is_some_and(|f| f.0 == i) disabled=move || da.with(|d| d[i]) aria-pressed=move || (l.get() == Some(i)).to_string() on:click=move |_| { l.set(Some(i)); pruefe(); }>{t}</button> }).collect_view()}</div>
        <div role="group" aria-label="Erklärungen">{rechts.into_iter().enumerate().map(|(i, t)| view! { <button type="button" class="dg-pille" class:an=move || r.get() == Some(i) class:gut=move || rechts_da(i) class:schlecht=move || falsch.get().is_some_and(|f| f.1 == i) disabled=move || rechts_da(i) aria-pressed=move || (r.get() == Some(i)).to_string() on:click=move |_| { r.set(Some(i)); pruefe(); }>{t}</button> }).collect_view()}</div>
    </div> }
}

/// Lückentext mit Wörtern zum Antippen.
fn woerter_wahl(text: String, woerter: Vec<String>, wert: RwSignal<String>, erg: RwSignal<Option<Geprueft>>) -> impl IntoView {
    let teile: Vec<String> = text.split("[[]]").map(String::from).collect();
    let n = teile.len() - 1;
    let voll = RwSignal::new(vec![None::<usize>; n]);
    let woerter = StoredValue::new(woerter);
    let setze = move |v: Vec<Option<usize>>| {
        wert.set(if v.iter().all(Option::is_none) { String::new() } else { serde_json::to_string(&v.iter().map(|x| x.and_then(|x| woerter.with_value(|w| w.get(x).cloned()))).collect::<Vec<_>>()).unwrap_or_default() });
        voll.set(v);
    };
    let fertig = move || erg.with(Option::is_some);
    let teil = move |i: usize| erg.with(|e| e.as_ref().map(|g| g.teile.get(i).copied().unwrap_or(false)));
    view! {
        <p class="dg-satz lesetext">{teile.into_iter().enumerate().map(|(i, t)| view! { {t}{(i < n).then(|| view! {
            <button type="button" class="dg-luecke" class:voll=move || voll.with(|v| v[i].is_some()) class:gut=move || teil(i) == Some(true) class:schlecht=move || teil(i) == Some(false) disabled=move || fertig() || voll.with(|v| v[i].is_none())
                aria-label=move || format!("Lücke {}: {}", i + 1, voll.with(|v| v[i]).and_then(|x| woerter.with_value(|w| w.get(x).cloned())).unwrap_or("leer".into())) on:click=move |_| { let mut v = voll.get_untracked(); v[i] = None; setze(v); }>
                {move || voll.with(|v| v[i]).and_then(|x| woerter.with_value(|w| w.get(x).cloned()))}</button> })} }).collect_view()}</p>
        <div class="dg-wahl" role="group" aria-label="Wörter zum Einsetzen">{woerter.get_value().into_iter().enumerate().map(|(x, w)| { let benutzt = move || voll.with(|v| v.contains(&Some(x))); view! {
            <button type="button" class="dg-pille" class:weg=benutzt disabled=move || fertig() || benutzt() on:click=move |_| {
                let mut v = voll.get_untracked();
                // Bei einer einzigen Lücke ersetzt das neue Wort das alte.
                if n == 1 { v[0] = Some(x) } else if let Some(f) = v.iter_mut().find(|f| f.is_none()) { *f = Some(x) }
                setze(v);
            }>{w}</button> } }).collect_view()}</div>
    }
}
