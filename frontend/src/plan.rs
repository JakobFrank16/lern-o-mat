//! Einen Lernpfad planen: Schritt für Schritt, je Ansicht eine Frage. Am Ende entsteht der Pfad auf dem Server.
use crate::{Wer, erstellen::FAECHER, figur::{Figur, Spricht}, glas::{Symbol, tick}, konto::SchulFelder, netz::*};
use chrono::{Datelike, Days, Months, NaiveDate};
use gemeinsam::anfragen::NeueAnfrage;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeSet;

/// Zeichen für die Kachel eines Fachs: bei Sprachen ein Wort, sonst ein Symbol.
pub fn fach_zeichen(f: &str) -> (&'static str, &'static str) {
    match f {
        "Deutsch" => ("", "Äh"), "Englisch" => ("", "Hi"), "Französisch" => ("", "Ça"), "Latein" => ("", "Ave"), "Spanisch" => ("", "¡Sí!"), "Mathematik" => ("", "√x"),
        "Biologie" => ("blatt", ""), "Chemie" => ("kolben", ""), "Physik" => ("atom", ""), "NwT" => ("zahnrad", ""), "Informatik" => ("klammern", ""), "Geographie" => ("globus", ""),
        "Geschichte" => ("saeulen", ""), "Gemeinschaftskunde" => ("leute", ""), "Wirtschaft" => ("kurve", ""), "Religion" => ("sonne", ""), "Ethik" => ("waage", ""), "Musik" => ("note", ""), "Kunst" => ("palette", ""), "Sport" => ("ball", ""),
        _ => ("lernen", ""),
    }
}

/// Jede Einheit hat eine Farbe, im Plan und auf dem Weg dieselbe.
pub fn farbe(stelle: usize) -> &'static str { ["f-blau", "f-tuerkis", "f-orange", "f-violett", "f-gruen", "f-rosa", "f-gelb"][stelle % 7] }

pub fn minuten_text(m: u32) -> String { if m < 60 { format!("etwa {m} Min.") } else { let h = (m + 15) / 30; format!("etwa {}{} Std.", h / 2, if h % 2 == 1 { ",5" } else { "" }) } }

// ── Kalender ──────────────────────────────────────────────────────────────

const MONATE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// Monatsblatt zum Antippen, von heute bis in einem Jahr.
#[component]
pub fn Kalender(#[prop(into)] tag: Signal<Option<NaiveDate>>, #[prop(into)] waehle: Callback<NaiveDate>) -> impl IntoView {
    let heute = heute();
    let letzter = heute + Days::new(365);
    let erster = |d: NaiveDate| d.with_day(1).unwrap_or(d);
    let monat = RwSignal::new(erster(tag.get_untracked().filter(|t| *t >= heute).unwrap_or(heute)));
    view! { <div class="kalender">
        <div class="kalender-kopf">
            <button type="button" class="rund" aria-label="Monat davor" disabled=move || monat.get() <= erster(heute) on:click=move |_| monat.update(|m| *m = *m - Months::new(1))><Symbol name="zurueck"/></button>
            <strong aria-live="polite">{move || { let m = monat.get(); format!("{} {}", MONATE[m.month0() as usize], m.year()) }}</strong>
            <button type="button" class="rund" aria-label="Monat danach" disabled={move || monat.get() >= erster(letzter)} on:click=move |_| monat.update(|m| *m = *m + Months::new(1))><Symbol name="vor"/></button>
        </div>
        <div class="kalender-tage" aria-hidden="true">{["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].map(|t| view! { <span>{t}</span> }).collect_view()}</div>
        <div class="kalender-tage">{move || {
            let m = monat.get();
            let leer = m.weekday().num_days_from_monday();
            let tage = m.iter_days().take_while(move |d| d.month() == m.month());
            view! {
                {(0..leer).map(|_| view! { <span></span> }).collect_view()}
                {tage.map(|d| view! { <button type="button" class:heute=d == heute class:an=move || tag.get() == Some(d) disabled=!(heute..=letzter).contains(&d) aria-label=format!("{}. {}", d.day(), MONATE[d.month0() as usize]) aria-pressed=move || (tag.get() == Some(d)).to_string() on:click=move |_| waehle.run(d)>{d.day()}</button> }).collect_view()}
            }
        }}</div>
    </div> }
}

// ── Angaben ───────────────────────────────────────────────────────────────

/// Wann die Prüfung ist. `None`, solange nichts gewählt ist.
#[derive(Clone, Copy, PartialEq)]
enum Pruefung { Am(NaiveDate), Keine }

#[derive(Clone, Copy)]
struct Angaben {
    faecher: RwSignal<Vec<String>>,
    pruefung: RwSignal<Option<Pruefung>>,
    /// Alles, was die Person lernen darf.
    themen: RwSignal<Vec<PfadThema>>,
    kapitel: RwSignal<Vec<i64>>,
    /// Eigene Themen ohne Lernzettel: Thema und Fach.
    wuensche: RwSignal<Vec<(String, String)>>,
    /// Für fehlende Themen einen Lernzettel anfragen (Admin: erstellen lassen).
    anfragen: RwSignal<bool>,
    klasse: RwSignal<String>,
    schule: SchulFelder,
    anzahl: RwSignal<Option<u32>>,
    minuten: RwSignal<u32>,
    ziel: RwSignal<u8>,
    titel: RwSignal<String>,
}

impl Angaben {
    fn neu() -> Self {
        Self {
            faecher: RwSignal::new(vec![]), pruefung: RwSignal::new(None), themen: RwSignal::new(vec![]), kapitel: RwSignal::new(vec![]), wuensche: RwSignal::new(vec![]),
            anfragen: RwSignal::new(true), klasse: RwSignal::new(gemerkt("klasse").unwrap_or_else(|| "10".into())), schule: SchulFelder::gemerkt(),
            anzahl: RwSignal::new(None), minuten: RwSignal::new(gemerkt("lernzeit").and_then(|m| m.parse().ok()).unwrap_or(20)), ziel: RwSignal::new(2), titel: RwSignal::new(String::new()),
        }
    }
    fn datum(self) -> Option<NaiveDate> { match self.pruefung.get() { Some(Pruefung::Am(d)) => Some(d), _ => None } }
    fn nimm(self, ids: &[i64]) {
        self.kapitel.update(|k| for i in ids { if !k.contains(i) { k.push(*i) } });
        // Das Fach dazu gilt dann auch als gewählt.
        let faecher: Vec<String> = self.themen.with_untracked(|t| t.iter().filter(|t| ids.contains(&t.id)).map(|t| t.fach.clone()).collect());
        self.faecher.update(|f| for x in faecher { if !f.contains(&x) { f.push(x) } });
    }
    /// Ein eingetipptes Thema: Gibt es dazu ein Kapitel, wird es ausgewählt, sonst bleibt es als Wunsch.
    fn wunsch(self, text: &str, fach: String) {
        let text: String = text.trim().chars().take(120).collect();
        if text.is_empty() { return; }
        let ids: Vec<i64> = self.themen.with_untracked(|t| t.iter().filter(|t| lernpfad::meint(&text, &t.thema)).map(|t| t.id).collect());
        if !ids.is_empty() { return self.nimm(&ids); }
        self.wuensche.update(|w| if w.len() < 20 && !w.iter().any(|x| x.0.eq_ignore_ascii_case(&text)) { w.push((text, fach)) });
    }
    fn name(self) -> String {
        let eigener = self.titel.get_untracked();
        if !eigener.trim().is_empty() { return eigener; }
        let faecher = self.kapitel.with_untracked(|k| self.themen.with_untracked(|t| t.iter().filter(|t| k.contains(&t.id)).map(|t| t.fach.clone()).collect::<BTreeSet<_>>()));
        let faecher: Vec<String> = if faecher.is_empty() { self.faecher.get_untracked() } else { faecher.into_iter().collect() };
        match (&faecher[..], self.kapitel.with_untracked(|k| k.len())) {
            ([f], 1) => format!("{f}: {}", self.themen.with_untracked(|t| t.iter().find(|t| self.kapitel.with_untracked(|k| k.contains(&t.id))).map(|t| t.thema.clone()).unwrap_or_default())),
            ([f], _) => f.clone(),
            ([a, b], _) => format!("{a} und {b}"),
            (l, _) => format!("{} Fächer", l.len()),
        }
    }
}

// ── Rahmen ────────────────────────────────────────────────────────────────

const SCHRITTE: usize = 4;

/// `zettel`: Zu diesem Lernzettel wird geplant, seine Themen sind schon ausgewählt.
#[component]
pub fn Neu(zettel: i64) -> impl IntoView {
    let admin = expect_context::<Wer>().0.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin));
    let a = Angaben::neu();
    let (schritt, startet) = (RwSignal::new(0usize), RwSignal::new(false));
    let ziel = StoredValue::new(None::<String>);
    let geladen = lade::<Vec<PfadThema>>("/api/pfade/themen");
    Effect::new(move |_| if let Some(Ok(t)) = geladen.wert.get() {
        let ids: Vec<i64> = t.iter().filter(|t| t.zettel == zettel).map(|t| t.id).collect();
        a.themen.set(t);
        a.nimm(&ids);
    });
    bei_zurueck(move |n| match ziel.get_value() {
        // Der Assistent ist fertig: Sein Platz im Verlauf wird zum Lernpfad.
        // Erst nach diesem Ereignis, sonst verschwindet die Seite, während sie noch antwortet.
        Some(z) => set_timeout(move || { let _ = window().location().replace(&z); }, std::time::Duration::ZERO),
        None => if n <= SCHRITTE && !startet.get_untracked() { schritt.set(n); window().scroll_to_with_x_and_y(0.0, 0.0); },
    });
    let weiter = move || {
        let n = schritt.get_untracked() + 1;
        // Ohne ein einziges fertiges Thema gibt es für Mitschüler noch nichts einzuteilen.
        if n > SCHRITTE || (n == SCHRITTE && !admin && a.kapitel.with_untracked(Vec::is_empty)) { startet.set(true); return; }
        merke_schritt(n);
        schritt.set(n);
        window().scroll_to_with_x_and_y(0.0, 0.0);
    };
    let fertig = Callback::new(move |z: String| {
        let n = schritt.get_untracked() as i32;
        if n == 0 { gehe(&z); return; }
        ziel.set_value(Some(format!("#{z}")));
        zurueck_um(-n);
    });
    let bereit = Memo::new(move |_| match schritt.get() {
        1 => a.faecher.with(|f| !f.is_empty()),
        2 => a.pruefung.get().is_some(),
        3 => a.kapitel.with(|k| !k.is_empty()) || a.wuensche.with(|w| !w.is_empty()),
        _ => true,
    });
    view! { <div class="lernraum assistent">
        <Show when=move || startet.get() fallback=move || view! {
            <div class="assistent-kopf">
                <button type="button" class="glas rund" aria-label="Zurück" on:click=move |_| zurueck_um(-1)><Symbol name="zurueck"/></button>
                <Show when=move || { schritt.get() > 0 }><div class="fortschritt" role="progressbar" aria-label="Schritt" aria-valuemin="1" aria-valuemax=SCHRITTE aria-valuenow=schritt><i style=move || format!("width:{}%", 100 * schritt.get() / SCHRITTE)></i></div></Show>
                <a class="glas rund" href=format!("#/lernen/{zettel}") aria-label="Planen abbrechen"><Symbol name="zu"/></a>
            </div>
            <div class="assistent-mitte">{move || match schritt.get() {
                0 => view! { <Begruessung/> }.into_any(),
                1 => view! { <Faecher a geladen/> }.into_any(),
                2 => view! { <Termin a/> }.into_any(),
                3 => view! { <Themen a admin/> }.into_any(),
                _ => view! { <Einheiten a/> }.into_any(),
            }}</div>
            <div class="assistent-fuss">
                <button type="button" class="haupt" disabled=move || !bereit.get() on:click=move |_| weiter()>{move || match schritt.get() {
                    0 => "Los geht’s", n if n == SCHRITTE => "Lernplan starten", 3 if !admin && a.kapitel.with(Vec::is_empty) => "Lernzettel anfragen", _ => "Weiter",
                }}</button>
            </div>
        }>
            <Start a admin zurueck=Callback::new(move |()| startet.set(false)) fertig/>
        </Show>
    </div> }
}

#[component]
fn Begruessung() -> impl IntoView {
    let pose = RwSignal::new("winkt");
    view! { <div class="begruessung schritt">
        <div class="schweben" aria-hidden="true">{["Quiz", "Üben", "Lernzettel"].into_iter().enumerate().map(|(i, t)| view! { <span class=format!("zettelchen z{i} {}", farbe(i))><b>{t}</b><i></i><i></i><i></i></span> }).collect_view()}</div>
        <button type="button" class="figur-knopf" aria-label="Lomi begrüßen" on:click=move |_| { tick(); pose.set("jubelt"); set_timeout(move || { let _ = pose.try_set("winkt"); }, std::time::Duration::from_millis(1600)); }><Figur pose/></button>
        <div class="sprechblase oben-spitze"><h1>"Hi, ich bin Lomi!"</h1><p>"Lass uns deinen persönlichen Lernplan erstellen. Ich begleite dich Schritt für Schritt."</p></div>
    </div> }
}

#[component]
fn Faecher(a: Angaben, geladen: Geladen<Vec<PfadThema>>) -> impl IntoView {
    // Fächer mit Lernzetteln stehen vorn, dort kann es sofort losgehen.
    let reihe = Memo::new(move |_| {
        let zahl = |f: &str| a.themen.with(|t| t.iter().filter(|t| t.fach == f).count());
        let mut l: Vec<(String, usize)> = FAECHER.iter().map(|f| (f.to_string(), zahl(f))).collect();
        for t in a.themen.get() { if !l.iter().any(|x| x.0 == t.fach) { let n = zahl(&t.fach); l.push((t.fach, n)); } }
        l.sort_by_key(|x| x.1 == 0);
        l
    });
    view! { <div class="schritt">
        <Spricht pose="ruht"><h1>"Wofür lernst du?"</h1><p>"Du kannst mehrere Fächer wählen."</p></Spricht>
        {move || matches!(geladen.wert.get(), Some(Err(_))).then(|| view! { <p class="fehler" role="alert">"Deine Lernzettel konnten nicht geladen werden. "<button type="button" class="verweis" on:click=move |_| geladen.neu()>"Noch einmal versuchen"</button></p> })}
        <div class="kacheln" role="group" aria-label="Fächer">{move || reihe.get().into_iter().enumerate().map(|(i, (f, zahl))| {
            let (symbol, wort) = fach_zeichen(&f);
            let (f1, f2, f3) = (f.clone(), f.clone(), f.clone());
            let da = move |f: &String| a.faecher.with(|l| l.contains(f));
            view! { <button type="button" class=format!("kachel {}", farbe(i)) class:an=move || da(&f1) aria-pressed=move || da(&f2).to_string() style=format!("animation-delay:{}ms", i.min(12) * 30)
                on:click=move |_| a.faecher.update(|l| if let Some(p) = l.iter().position(|x| *x == f3) { l.remove(p); } else { l.push(f3.clone()) })>
                <span class="kachel-bild">{if symbol.is_empty() { view! { <b>{wort}</b> }.into_any() } else { view! { <Symbol name=symbol/> }.into_any() }}</span>
                <span class="kachel-name">{f}</span>
                {(zahl > 0).then(|| view! { <small>{if zahl == 1 { "1 Thema".to_string() } else { format!("{zahl} Themen") }}</small> })}
            </button> }
        }).collect_view()}</div>
    </div> }
}

#[component]
fn Termin(a: Angaben) -> impl IntoView {
    let h = heute();
    let eigener = RwSignal::new(matches!(a.pruefung.get_untracked(), Some(Pruefung::Am(d)) if (d - h).num_days() > 3));
    let kurz = ["Heute", "Morgen", "In 2 Tagen", "In 3 Tagen"].into_iter().enumerate().map(|(i, t)| {
        let d = h + Days::new(i as u64);
        view! { <button type="button" class="zeile-wahl" class:an=move || !eigener.get() && a.pruefung.get() == Some(Pruefung::Am(d)) aria-pressed=move || (!eigener.get() && a.pruefung.get() == Some(Pruefung::Am(d))).to_string() style=format!("animation-delay:{}ms", i * 45)
            on:click=move |_| { eigener.set(false); a.pruefung.set(Some(Pruefung::Am(d))) }><strong>{t}</strong><span>{tag_text(d)}</span></button> }
    }).collect_view();
    let tag = Signal::derive(move || if eigener.get() { a.datum() } else { None });
    view! { <div class="schritt">
        <Spricht pose="zeigt"><h1>"Wann ist deine nächste Prüfung?"</h1><p>{move || match (a.pruefung.get(), a.datum().map(|d| (d - h).num_days())) {
            (Some(Pruefung::Keine), _) => "Alles klar, wir lernen ganz ohne Druck.".to_string(),
            (_, Some(0)) => "Heute schon? Dann nur das Wichtigste.".into(),
            (_, Some(1)) => "Morgen! Das bekommen wir hin.".into(),
            (_, Some(t)) => format!("Noch {t} Tage. Ich teile dir den Stoff gut ein."),
            _ => "Daran richte ich deinen Plan aus.".into(),
        }}</p></Spricht>
        <div class="zeilen-wahl" role="group" aria-label="Prüfung">{kurz}
            <button type="button" class="zeile-wahl" class:an=eigener aria-expanded=move || eigener.get().to_string() style="animation-delay:180ms" on:click=move |_| { let an = !eigener.get_untracked(); eigener.set(an); if an { a.pruefung.set(None) } }><strong>"Datum selbst auswählen"</strong><span>{move || tag.get().map(tag_text)}<Symbol name="kalender"/></span></button>
            <Show when=move || eigener.get()><Kalender tag waehle=move |d| a.pruefung.set(Some(Pruefung::Am(d)))/></Show>
            <button type="button" class="zeile-wahl" class:an=move || a.pruefung.get() == Some(Pruefung::Keine) aria-pressed=move || (a.pruefung.get() == Some(Pruefung::Keine)).to_string() style="animation-delay:225ms" on:click=move |_| { eigener.set(false); a.pruefung.set(Some(Pruefung::Keine)) }><strong>"Kein festes Datum"</strong><span>"Ich möchte einfach lernen"</span></button>
        </div>
    </div> }
}

// ── Themen ────────────────────────────────────────────────────────────────

#[component]
fn Themen(a: Angaben, admin: bool) -> impl IntoView {
    let (eigenes, offen, fach) = (RwSignal::new(String::new()), RwSignal::new(false), RwSignal::new(a.faecher.with_untracked(|f| f.first().cloned().unwrap_or_default())));
    let feld = NodeRef::<leptos::html::Input>::new();
    let dazu = move || {
        let t = eigenes.get_untracked();
        if t.trim().is_empty() { return; }
        a.wunsch(&t, fach.get_untracked());
        eigenes.set(String::new());
        tick();
    };
    // Eine Auswahl in einem anderen Fach soll beim Zurückgehen nicht heimlich weiter gelten.
    a.kapitel.update(|k| k.retain(|id| a.themen.with_untracked(|t| t.iter().any(|t| t.id == *id && a.faecher.with_untracked(|f| f.contains(&t.fach))))));
    let je_fach = Memo::new(move |_| a.faecher.get().into_iter().map(|f| { let t: Vec<PfadThema> = a.themen.with(|t| t.iter().filter(|t| t.fach == f).cloned().collect()); (f, t) }).collect::<Vec<_>>());
    let mehrere = move || a.faecher.with(|f| f.len() > 1);
    view! { <div class="schritt">
        <Spricht pose="denkt"><h1>"Welche Themen möchtest du lernen?"</h1><p>{move || match a.kapitel.with(Vec::len) + a.wuensche.with(Vec::len) { 0 => "Sie kommen aus deinen Lernzetteln.".to_string(), 1 => "1 Thema ausgewählt".into(), n => format!("{n} Themen ausgewählt") }}</p></Spricht>

        <h2>"Themen auswählen"</h2>
        {move || je_fach.get().into_iter().map(|(f, themen)| view! {
            {mehrere().then(|| view! { <h3>{f.clone()}</h3> })}
            <div class="themen" role="group" aria-label=format!("Themen in {f}")>
                {themen.is_empty().then(|| view! { <p class="leise">{format!("Zu {f} gibt es noch keinen Lernzettel. Füge ein eigenes Thema hinzu.")}</p> })}
                {themen.into_iter().map(|t| { let id = t.id; let an = move || a.kapitel.with(|k| k.contains(&id)); view! { <button type="button" class="thema" class:an=an aria-pressed=move || an().to_string()
                    on:click=move |_| a.kapitel.update(|k| if let Some(p) = k.iter().position(|x| *x == id) { k.remove(p); } else { k.push(id) })>{move || an().then(|| view! { <Symbol name="haken"/> })}{t.thema}</button> } }).collect_view()}
            </div>
        }).collect_view()}
        <div class="themen">
            {move || a.wuensche.get().into_iter().map(|(t, _)| { let t2 = t.clone(); view! { <button type="button" class="thema an fehlt" aria-label=format!("{t} entfernen") on:click=move |_| a.wuensche.update(|w| w.retain(|x| x.0 != t2))>{t.clone()}<Symbol name="zu"/></button> } }).collect_view()}
            <button type="button" class="thema eigenes" aria-expanded=move || offen.get().to_string() on:click=move |_| { offen.update(|o| *o = !*o); if offen.get_untracked() { set_timeout(move || if let Some(f) = feld.get_untracked() { let _ = f.focus(); }, std::time::Duration::from_millis(60)); } }><Symbol name="plus"/>"Eigenes Thema hinzufügen"</button>
        </div>
        <Show when=move || offen.get()><form class="eigenes-feld" on:submit=move |ev| { ev.prevent_default(); dazu(); }>
            <Show when=mehrere><select aria-label="Fach" on:change=move |ev| fach.set(event_target_value(&ev))>{move || a.faecher.get().into_iter().map(|f| view! { <option selected=fach.with_untracked(|x| *x == f)>{f.clone()}</option> }).collect_view()}</select></Show>
            <input node_ref=feld aria-label="Eigenes Thema" maxlength="120" placeholder="Zellatmung" enterkeyhint="done" bind:value=eigenes/>
            <button type="submit" class="klein">"Hinzufügen"</button>
        </form></Show>

        <Show when=move || a.wuensche.with(|w| !w.is_empty())><div class="zettel hinweis-karte">
            <h2>"Hier fehlt noch ein Lernzettel"</h2>
            <p>{move || { let w = a.wuensche.with(|w| w.iter().map(|w| format!("„{}“", w.0)).collect::<Vec<_>>().join(", ")); if admin { format!("{w}: Ich kann dazu einen Lernzettel aus dem Internet erstellen. Das dauert je Thema etwa 5 Minuten.") } else { format!("{w}: Lernzettel erstellt der Admin. Ich kann ihn für dich fragen.") } }}</p>
            <label class="wahl"><input type="checkbox" class="schalter" prop:checked=a.anfragen on:change=move |ev| a.anfragen.set(event_target_checked(&ev))/><span>{if admin { "Lernzettel erstellen lassen" } else { "Beim Admin anfragen" }}</span></label>
            <Show when=move || admin && a.anfragen.get()>
                <label for="wklasse">"Klasse"</label>
                <select id="wklasse" on:change=move |ev| a.klasse.set(event_target_value(&ev))>{(5..=13).map(|k| view! { <option value=k.to_string() selected=a.klasse.with_untracked(|x| *x == k.to_string())>{format!("Klasse {k}")}</option> }).collect_view()}</select>
                {a.schule.ohne_klasse()}
            </Show>
        </div></Show>
    </div> }
}

// ── Einheiten ─────────────────────────────────────────────────────────────

const ZEITEN: [u32; 5] = [10, 20, 30, 45, 60];

#[component]
fn Einheiten(a: Angaben) -> impl IntoView {
    let (entwurf, fehler, lauf) = (RwSignal::new(None::<PfadEntwurf>), RwSignal::new(String::new()), StoredValue::new(0u32));
    let rechne = move || {
        let f = EntwurfFrage { kapitel: a.kapitel.get(), datum: a.datum(), ziel: a.ziel.get(), minuten: a.minuten.get(), anzahl: a.anzahl.get() };
        if f.kapitel.is_empty() {
            // Der Lernzettel entsteht erst noch: Die Tage lassen sich trotzdem schon planen.
            let n = f.anzahl.unwrap_or(3);
            entwurf.set(Some(PfadEntwurf { vorschlag: 3, einheiten: lernpfad::tage(n as usize, 0, heute(), f.datum).into_iter().map(|tag| EntwurfEinheit { titel: "Neuer Lernzettel".into(), tag, minuten: f.minuten }).collect() }));
            return;
        }
        lauf.update_value(|l| *l += 1);
        let nr = lauf.get_value();
        spawn_local(async move {
            let r = sende::<PfadEntwurf>("POST", "/api/pfade/entwurf", &f).await;
            // Nur die neueste Antwort zählt.
            if lauf.try_get_value() != Some(nr) { return; }
            match r { Ok(e) => { fehler.set(String::new()); entwurf.set(Some(e)); } Err(e) => fehler.set(e) }
        });
    };
    Effect::new(move |_| rechne());
    let zahl = Memo::new(move |_| a.anzahl.get().or_else(|| entwurf.with(|e| e.as_ref().map(|e| e.einheiten.len() as u32))).unwrap_or(3));
    let setze = move |n: u32| a.anzahl.set(Some(n.clamp(1, lernpfad::HOECHSTENS_EINHEITEN)));
    let karten = Memo::new(move |_| entwurf.with(|e| e.as_ref().map(|e| e.einheiten.len()).unwrap_or(0)));
    view! { <div class="schritt">
        <Spricht pose="zeigt"><h1>"Ich habe "<em>{move || if zahl.get() == 1 { "1 Einheit".into() } else { format!("{} Einheiten", zahl.get()) }}</em>" für dich geplant."</h1>
            <p>{move || entwurf.with(|e| e.as_ref().map(|e| if zahl.get() == e.vorschlag { "Das passt gut zu deinem Stoff und deiner Zeit.".to_string() } else { format!("Ich empfehle {}. Du entscheidest.", e.vorschlag) }))}</p></Spricht>
        <div class="anzahl-wahl" role="group" aria-label="Zahl der Einheiten">{[3, 5, 7, 10].map(|n| view! { <button type="button" class:an=move || zahl.get() == n aria-pressed=move || (zahl.get() == n).to_string() on:click=move |_| setze(n)>{n}</button> }).collect_view()}
            <span class="zaehler"><button type="button" class="rund" aria-label="Eine Einheit weniger" disabled=move || zahl.get() <= 1 on:click=move |_| setze(zahl.get_untracked() - 1)><Symbol name="minus"/></button><b aria-live="polite">{zahl}</b><button type="button" class="rund" aria-label="Eine Einheit mehr" disabled={move || zahl.get() >= lernpfad::HOECHSTENS_EINHEITEN} on:click=move |_| setze(zahl.get_untracked() + 1)><Symbol name="plus"/></button></span>
        </div>
        <p class="fehler" role="alert">{fehler}{move || (!fehler.get().is_empty()).then(|| view! { " "<button type="button" class="verweis" on:click=move |_| rechne()>"Noch einmal versuchen"</button> })}</p>
        <ol class="einheiten-karten">
            <For each=move || 0..karten.get() key=|i| *i children=move |i| {
                let e = Memo::new(move |_| entwurf.with(|e| e.as_ref().and_then(|e| e.einheiten.get(i).cloned())));
                view! { <li class=format!("einheit-karte {}", farbe(i)) style=format!("animation-delay:{}ms", i.min(8) * 50)>
                    <i class="balken-bild" aria-hidden="true"></i>
                    <span><small>{format!("Lerneinheit {}", i + 1)}</small><strong>{move || e.get().map(|e| tag_name(e.tag))}</strong><span class="einheit-thema">{move || e.get().map(|e| e.titel)}</span></span>
                    <small class="dauer">{move || e.get().map(|e| minuten_text(e.minuten))}</small>
                </li> }
            }/>
        </ol>
        <details class="zettel feinheiten"><summary>"Lernzeit, Zielnote und Name"</summary>
            <p id="lzeit">"Wie lange willst du am Tag lernen?"</p>
            <div class="anzahl-wahl" role="group" aria-labelledby="lzeit">{ZEITEN.map(|m| view! { <button type="button" class:an=move || a.minuten.get() == m aria-pressed=move || (a.minuten.get() == m).to_string() on:click=move |_| { a.minuten.set(m); merke("lernzeit", &m.to_string()); a.anzahl.set(None); }>{format!("{m} Min.")}</button> }).collect_view()}</div>
            <label for="pziel">"Zielnote"</label>
            <select id="pziel" on:change=move |ev| a.ziel.set(event_target_value(&ev).parse().unwrap_or(2))>{["1: alles, auch das Schwere", "2: alles, etwas weniger Wiederholung", "3: Grundlagen und Zusammenhänge", "4: das Nötigste"].into_iter().enumerate().map(|(i, t)| view! { <option value=(i + 1).to_string() selected=a.ziel.get_untracked() as usize == i + 1>{t}</option> }).collect_view()}</select>
            <label for="ptitel">"Name des Lernpfads"</label>
            <input id="ptitel" maxlength="80" placeholder=a.name() bind:value=a.titel/>
        </details>
    </div> }
}

// ── Start ─────────────────────────────────────────────────────────────────

const MELDUNGEN: [&str; 4] = ["Ich analysiere deine Themen.", "Ich verteile deine Lerneinheiten.", "Ich bereite deinen Lernpfad vor.", "Dein persönlicher Lernplan ist fertig!"];
/// Danach gilt der Start als hängen geblieben.
const GEDULD: u32 = 25_000;

/// Was beim Start herauskam: wohin es geht und was die Person noch wissen sollte.
#[derive(Clone)]
struct Fertig { ziel: String, knopf: &'static str, hinweis: Option<String>, titel: &'static str }

/// Fragt für fehlende Themen Lernzettel an, je Fach eine Anfrage. Liefert die Nummer der letzten.
async fn frage_an(a: Angaben) -> E<Option<i64>> {
    let wuensche = a.wuensche.get_untracked();
    let faecher: BTreeSet<String> = wuensche.iter().map(|w| w.1.clone()).collect();
    let mut letzte = None;
    for fach in faecher {
        let themen: Vec<&str> = wuensche.iter().filter(|w| w.1 == fach).map(|w| w.0.as_str()).collect();
        let mut titel = themen.join(", ");
        if titel.chars().count() < 3 { titel = format!("{fach}: {titel}"); }
        let titel = titel.chars().take(anfragen::TITEL_LAENGE).collect();
        let wann = a.pruefung.with_untracked(|p| match p { Some(Pruefung::Am(d)) => format!("Für meinen Lernplan. Die Prüfung ist am {}.{}.", d.day(), d.month()), _ => "Für meinen Lernplan.".into() });
        letzte = Some(sende::<i64>("POST", "/api/anfragen", &NeueAnfrage { titel, fach, klasse: String::new(), beschreibung: themen.iter().map(|t| format!("- {t}")).collect::<Vec<_>>().join("\n"), nachricht: wann, material: vec![] }).await?);
    }
    Ok(letzte)
}

/// Nur für den Admin: Lernzettel zu fehlenden Themen erstellen lassen, je Fach einen. Gibt es noch keinen Pfad, entsteht er danach von selbst.
async fn erstelle(a: Angaben, mit_pfad: bool) -> E<Option<i64>> {
    let wuensche = a.wuensche.get_untracked();
    let (land, schulart) = a.schule.schule();
    merke("klasse", &a.klasse.get_untracked());
    let mut letzte = None;
    for fach in wuensche.iter().map(|w| w.1.clone()).collect::<BTreeSet<_>>() {
        let pfad = mit_pfad.then(|| PfadWunsch { titel: a.name(), datum: a.pruefung.with_untracked(|p| match p { Some(Pruefung::Am(d)) => Some(*d), _ => None }), ziel: a.ziel.get_untracked(), anzahl: a.anzahl.get_untracked(), minuten: a.minuten.get_untracked() });
        let v = NeuesVorhaben { themen: wuensche.iter().filter(|w| w.1 == fach).map(|w| w.0.clone()).collect(), fach, klasse: a.klasse.get_untracked().parse().unwrap_or(10), werk: String::new(), umfang: Umfang::Mittel, automatisch: true, seiten: vec![], internet: true, bilder: true, fotos: false, recherche: true, land: land.clone(), schulart: schulart.clone(), schreiber: Schreiber::Lokal, pfad };
        letzte = Some(sende::<Vorhaben>("POST", "/api/vorhaben", &v).await?.id);
    }
    Ok(letzte)
}

async fn lege_an(a: Angaben, admin: bool, pfad: StoredValue<Option<i64>>) -> E<Fertig> {
    let kapitel = a.kapitel.get_untracked();
    let wuenscht = a.anfragen.get_untracked() && a.wuensche.with_untracked(|w| !w.is_empty());
    if kapitel.is_empty() {
        if !wuenscht { return Err("Zu deinen Themen gibt es noch keinen Lernzettel. Geh zurück und schalte die Anfrage ein, oder wähle ein anderes Thema.".into()); }
        return if admin {
            let id = erstelle(a, true).await?.ok_or("Es fehlt ein Thema.")?;
            Ok(Fertig { ziel: format!("/vorhaben/{id}"), knopf: "Zum Lernzettel", hinweis: Some("Der Lernzettel entsteht jetzt im Hintergrund. Danach legt die App deinen Lernpfad von selbst an.".into()), titel: "Ich bin dran!" })
        } else {
            let id = frage_an(a).await?.ok_or("Es fehlt ein Thema.")?;
            Ok(Fertig { ziel: format!("/anfrage/{id}"), knopf: "Zur Anfrage", hinweis: Some("Sobald der Lernzettel da ist, sagt dir die Glocke oben Bescheid. Dann planen wir weiter.".into()), titel: "Deine Anfrage ist unterwegs!" })
        };
    }
    // Schlägt danach etwas fehl, legt ein zweiter Versuch den Pfad nicht noch einmal an.
    let id = match pfad.get_value() {
        Some(id) => id,
        None => {
            let p = NeuerPfad { titel: a.name(), datum: a.pruefung.with_untracked(|p| match p { Some(Pruefung::Am(d)) => Some(*d), _ => None }), ziel: a.ziel.get_untracked(), zettel: vec![], kapitel, anzahl: a.anzahl.get_untracked(), minuten: a.minuten.get_untracked(), wuensche: a.wuensche.with_untracked(|w| w.iter().map(|w| w.0.clone()).collect()) };
            let id = sende::<i64>("POST", "/api/pfade", &p).await?;
            pfad.try_set_value(Some(id));
            id
        }
    };
    let p = hole::<Pfad>(&format!("/api/pfade/{id}")).await?;
    if p.einheiten.is_empty() { return Err("Der Lernpfad ist leer. Geh zurück und wähle andere Themen.".into()); }
    let hinweis = if !wuenscht { None } else {
        let r = if admin { erstelle(a, false).await } else { frage_an(a).await };
        Some(match r { Ok(_) if admin => "Die fehlenden Lernzettel entstehen im Hintergrund. Danach kannst du sie im Lernpfad dazunehmen.".to_string(), Ok(_) => "Die fehlenden Lernzettel sind angefragt. Sind sie da, kannst du sie im Lernpfad dazunehmen.".into(), Err(e) => format!("Dein Lernpfad steht. Nur die Anfrage für die fehlenden Themen hat nicht geklappt: {e}") })
    };
    Ok(Fertig { ziel: format!("/pfad/{id}"), knopf: "Zum Lernpfad", hinweis, titel: MELDUNGEN[3] })
}

#[component]
fn Start(a: Angaben, admin: bool, #[prop(into)] zurueck: Callback<()>, fertig: Callback<String>) -> impl IntoView {
    let (stelle, fehler, da) = (RwSignal::new(0usize), RwSignal::new(None::<String>), RwSignal::new(None::<Fertig>));
    let (ergebnis, unterwegs, runde, pfad) = (StoredValue::new(None::<E<Fertig>>), StoredValue::new(false), StoredValue::new(0u32), StoredValue::new(None::<i64>));
    let los = move || {
        fehler.set(None);
        stelle.set(0);
        runde.update_value(|r| *r += 1);
        let meine = runde.get_value();
        // Läuft die erste Anfrage noch, wird nur weiter gewartet, nicht noch eine geschickt.
        if !unterwegs.get_value() {
            unterwegs.set_value(true);
            spawn_local(async move { let r = lege_an(a, admin, pfad).await; let _ = ergebnis.try_set_value(Some(r)); let _ = unterwegs.try_set_value(false); });
        }
        spawn_local(async move {
            let mut vergangen = 0;
            loop {
                gloo_timers::future::TimeoutFuture::new(100).await;
                vergangen += 100;
                if runde.try_get_value() != Some(meine) { return; }
                // Die Meldungen bleiben lange genug stehen, um sie zu lesen.
                let soll = (vergangen / 1100).min(2) as usize;
                if stelle.get_untracked() < soll { stelle.set(soll); }
                if vergangen >= 3300 && let Some(r) = ergebnis.try_update_value(Option::take).flatten() {
                    match r {
                        Ok(f) => {
                            stelle.set(3);
                            tick();
                            let gleich = f.hinweis.is_none();
                            let ziel = f.ziel.clone();
                            da.set(Some(f));
                            if gleich { gloo_timers::future::TimeoutFuture::new(1500).await; if runde.try_get_value() == Some(meine) { fertig.run(ziel); } }
                        }
                        Err(e) => fehler.set(Some(e)),
                    }
                    return;
                }
                if vergangen >= GEDULD { fehler.set(Some("Das dauert zu lange. Prüfe dein Internet und versuche es noch einmal.".into())); return; }
            }
        });
    };
    los();
    let pose = Signal::derive(move || if fehler.with(Option::is_some) { "ruht" } else if da.with(Option::is_some) { "jubelt" } else { "denkt" });
    view! { <div class="start" class:angekommen=move || da.with(Option::is_some) class:steht=move || fehler.with(Option::is_some)>
        <div class="planet" aria-hidden="true"><div class="planet-kugel"></div>{(0..16).map(|i| view! { <span class=format!("bahn {}", farbe(i)) style=format!("--w:{}deg;--r:{}px;--t:{}s;--k:{}deg", i * 137 % 360, 92 + i * 41 % 78, 7 + i % 5, i * 53 % 60 - 30)><i></i></span> }).collect_view()}</div>
        {move || da.with(Option::is_some).then(|| view! { <crate::abfrage::Konfetti/> })}
        <Figur pose/>
        {move || match (fehler.get(), da.get()) {
            (Some(e), _) => view! { <div class="sprechblase oben-spitze" role="alert"><h1>"Das hat nicht geklappt"</h1><p>{e}</p></div>
                <div class="start-knoepfe"><button type="button" class="haupt" on:click=move |_| los()>"Noch einmal versuchen"</button><button type="button" class="alt" on:click=move |_| { runde.update_value(|r| *r += 1); zurueck.run(()) }>"Zurück"</button></div> }.into_any(),
            (None, Some(f)) => { let ziel = f.ziel.clone(); view! { <div class="sprechblase oben-spitze" role="status"><h1>{f.titel}</h1>{f.hinweis.clone().map(|h| view! { <p>{h}</p> })}</div>
                {f.hinweis.is_some().then(|| view! { <div class="start-knoepfe"><button type="button" class="haupt" on:click=move |_| fertig.run(ziel.clone())>{f.knopf}</button></div> })} }.into_any() }
            _ => view! { <div class="sprechblase oben-spitze" role="status"><h1>"Ich starte deinen Lernplan!"</h1><p class="meldung">{move || { let i = stelle.get(); view! { <span class="auf-kind-neu">{MELDUNGEN[i]}</span> } }}</p></div>
                <div class="start-punkte" aria-hidden="true">{(0..3).map(|i| view! { <i class:an=move || { stelle.get() >= i }></i> }).collect_view()}</div> }.into_any(),
        }}
    </div> }
}
