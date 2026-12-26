//! Lernzettel, Quizfragen und Probearbeiten von Hand ändern. Nur für den Admin.
use crate::{konto::Sicher, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

fn aus_zeilen(t: &str) -> Vec<String> { t.lines().map(str::trim).filter(|z| !z.is_empty()).map(String::from).collect() }

#[component]
fn Feld(name: &'static str, wert: RwSignal<String>, #[prop(default = 3)] zeilen: u32) -> impl IntoView {
    view! { <label class="feld"><span>{name}</span><textarea rows=zeilen prop:value=wert on:input=move |ev| wert.set(event_target_value(&ev))></textarea></label> }
}

#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let g = lade::<Zettel>(format!("/api/zettel/{id}"));
    view! {
        <h1>"Bearbeiten"</h1>
        <p class="leise">"Änderungen gelten sofort für alle, die den Lernzettel sehen. Frühere Fassungen lassen sich zurückholen."</p>
        {g.zeige(move |z| view! {
            {z.kapitel.into_iter().map(|k| view! { <KapitelForm k zettel=id g/> }).collect_view()}
            {z.probearbeiten.into_iter().map(|p| view! { <a class="knopf alt" href=format!("#/probe-bearbeiten/{}", p.id)>{format!("{}Probearbeit bearbeiten: {}", if p.schwer { "Schwere " } else { "" }, p.titel)}</a> }).collect_view()}
        })}
        <a class="knopf alt" href=format!("#/zettel/{id}")>"Zurück zum Lernzettel"</a>
    }
}

/// Eine Frage als Eingabefelder.
#[derive(Clone, Copy)]
struct FrageFeld { schluessel: usize, id: u32, stufe: RwSignal<u8>, frage: RwSignal<String>, antwort: RwSignal<String>, falsch: RwSignal<String> }

impl FrageFeld {
    fn neu(schluessel: usize, f: &Frage) -> Self {
        Self { schluessel, id: f.id, stufe: RwSignal::new(f.stufe.clamp(1, 3)), frage: RwSignal::new(f.frage.clone()), antwort: RwSignal::new(f.antwort.clone()), falsch: RwSignal::new(f.falsch.join("\n")) }
    }
}

#[component]
fn KapitelForm(k: Kapitel, zettel: i64, g: Geladen<Zettel>) -> impl IntoView {
    let (id, i) = (k.id, k.inhalt);
    let s = |t: &[String]| RwSignal::new(t.join("\n"));
    let (thema, ueberblick, hinweis) = (RwSignal::new(k.thema.clone()), RwSignal::new(i.ueberblick.clone()), RwSignal::new(i.hinweis.clone()));
    let (kernpunkte, begriffe, schritte) = (s(&i.kernpunkte), s(&i.begriffe), s(&i.erklaerschritte.iter().map(|x| x.replace('\n', " ")).collect::<Vec<_>>()));
    let fragen = RwSignal::new(i.fragen.iter().enumerate().map(|(n, f)| FrageFeld::neu(n, f)).collect::<Vec<_>>());
    let naechster = StoredValue::new(i.fragen.len());
    let (stand, fehler) = (RwSignal::new(""), RwSignal::new(String::new()));
    let versionen = RwSignal::new(None::<Vec<Version>>);
    let speichern = move |_| {
        stand.set("");
        fehler.set(String::new());
        let t = KapitelText {
            thema: thema.get_untracked(), ueberblick: ueberblick.get_untracked(), kernpunkte: aus_zeilen(&kernpunkte.get_untracked()), begriffe: aus_zeilen(&begriffe.get_untracked()), erklaerschritte: aus_zeilen(&schritte.get_untracked()), hinweis: hinweis.get_untracked(),
            fragen: fragen.get_untracked().iter().map(|f| Frage { id: f.id, stufe: f.stufe.get_untracked(), frage: f.frage.get_untracked().trim().into(), antwort: f.antwort.get_untracked().trim().into(), falsch: aus_zeilen(&f.falsch.get_untracked()) }).collect(),
        };
        spawn_local(async move { match sende::<()>("PUT", &format!("/api/kapitel/{id}"), &t).await { Ok(()) => {
            let _ = stand.try_set("Gespeichert ✓");
            // Nur die Fragen übernehmen (neue haben jetzt eine Nummer). Alles neu zu laden würde Eingaben in anderen Themen verwerfen.
            if let Ok(z) = hole::<Zettel>(&format!("/api/zettel/{zettel}")).await && let Some(k) = z.kapitel.into_iter().find(|k| k.id == id) {
                let ab = naechster.try_get_value().unwrap_or(0);
                let neue: Vec<_> = k.inhalt.fragen.iter().enumerate().map(|(n, f)| FrageFeld::neu(ab + n, f)).collect();
                let _ = naechster.try_set_value(ab + neue.len());
                let _ = fragen.try_set(neue);
            }
        } Err(e) => { let _ = fehler.try_set(e); } } });
    };
    let zurueckholen = move |v: i64| spawn_local(async move { match sende::<()>("POST", &format!("/api/kapitel/{id}/versionen/{v}"), &()).await { Ok(()) => g.neu(), Err(e) => fehler.set(e) } });
    view! { <details class="zettel"><summary>{thema}</summary>
        <label class="feld"><span>"Thema"</span><input maxlength="200" bind:value=thema/></label>
        <Feld name="Überblick" wert=ueberblick/>
        <Feld name="Das Wichtigste (je Zeile ein Punkt)" wert=kernpunkte zeilen=12/>
        <details><summary>"So gliederst du den Text"</summary><ul>
            <li><code>"# Überschrift"</code>" mit Textmarker, die Nummer kommt von selbst"</li>
            <li><code>"Stichwort: Text"</code>" macht das Stichwort fett"</li>
            <li><code>"- Text"</code>" ist ein Unterpunkt"</li>
            <li><code>"**Wort**"</code>" macht ein Wort fett"</li>
            <li><code>"Formel: v = s / t"</code>" steht in Rot mit Bruchstrich, auch „Formelzeichen:“ und „Einheit:“"</li>
            <li><code>"Merke: Text"</code>" und "<code>"Achtung: Text"</code>" heben etwas hervor"</li>
            <li><code>"| | partir | servir |"</code>" ist eine Tabelle, jede weitere Zeile genauso"</li>
        </ul></details>
        <Feld name="Begriffe (je Zeile „Begriff: Bedeutung“)" wert=begriffe zeilen=6/>
        <Feld name="Erklärschritte (je Zeile ein Schritt)" wert=schritte zeilen=10/>
        <Feld name="Hinweis" wert=hinweis zeilen=2/>
        <details><summary>{move || format!("Quizfragen ({})", fragen.with(Vec::len))}</summary>
            <For each=move || fragen.get() key=|f| f.schluessel children=move |f| view! { <div class="eintrag">
                <Feld name="Frage" wert=f.frage zeilen=2/>
                <Feld name="Richtige Antwort" wert=f.antwort zeilen=2/>
                <Feld name="Falsche Antworten (je Zeile eine, mindestens zwei)" wert=f.falsch/>
                <label class="feld"><span>"Schwierigkeit"</span><select on:change=move |ev| f.stufe.set(event_target_value(&ev).parse().unwrap_or(1))>
                    {["leicht", "mittel", "schwer"].iter().enumerate().map(|(n, t)| view! { <option value=(n + 1).to_string() selected=usize::from(f.stufe.get_untracked()) == n + 1>{*t}</option> }).collect_view()}</select></label>
                <Sicher text="Frage entfernen" tu=move |()| fragen.update(|l| l.retain(|x| x.schluessel != f.schluessel))/>
            </div> }/>
            <button type="button" class="alt klein" on:click=move |_| { let n = naechster.get_value(); naechster.set_value(n + 1); fragen.update(|l| l.push(FrageFeld::neu(n, &Frage { id: u32::MAX, stufe: 1, ..Default::default() }))) }>"Frage hinzufügen"</button>
        </details>
        <p class="fehler" role="alert">{fehler}</p>
        <button on:click=speichern>"Speichern"</button><span class="leise" role="status">{stand}</span>
        <button type="button" class="alt" on:click=move |_| spawn_local(async move { match hole::<Vec<Version>>(&format!("/api/kapitel/{id}/versionen")).await { Ok(v) => versionen.set(Some(v)), Err(e) => fehler.set(e) } })>"Frühere Fassungen"</button>
        {move || versionen.get().map(|l| if l.is_empty() { view! { <p class="leise">"Es gibt noch keine frühere Fassung."</p> }.into_any() } else { l.into_iter().map(|v| { let nr = v.id; view! { <div class="zeile">
            <span>{format!("Bis {}: {}", datum(v.am), v.thema)}<br/><span class="leise">{v.anfang}</span></span><Sicher text="Zurückholen" klasse="alt klein" tu=move |()| zurueckholen(nr)/></div> } }).collect_view().into_any() })}
    </details> }
}

#[component]
pub fn Probe(id: i64) -> impl IntoView {
    lade::<ProbearbeitText>(format!("/api/probearbeiten/{id}")).zeige(move |p| {
        let titel = RwSignal::new(p.titel.clone());
        let felder: Vec<_> = p.aufgaben.iter().map(|a| (a.clone(), RwSignal::new(a.text.clone()), RwSignal::new(a.loesung.clone()), RwSignal::new(a.punkte.to_string()))).collect();
        let felder = StoredValue::new(felder);
        let (stand, fehler) = (RwSignal::new(""), RwSignal::new(String::new()));
        let speichern = move |_| {
            stand.set("");
            fehler.set(String::new());
            let t = ProbearbeitText { titel: titel.get_untracked(), aufgaben: felder.get_value().into_iter().map(|(a, text, loesung, punkte)| Aufgabe { text: text.get_untracked(), loesung: loesung.get_untracked(), punkte: punkte.get_untracked().parse().unwrap_or(0), ..a }).collect() };
            spawn_local(async move { match sende::<()>("PUT", &format!("/api/probearbeiten/{id}"), &t).await { Ok(()) => { let _ = stand.try_set("Gespeichert ✓"); } Err(e) => { let _ = fehler.try_set(e); } } });
        };
        view! { <div class="zettel">
            <h1>"Probearbeit bearbeiten"</h1>
            <label class="feld"><span>"Titel"</span><input maxlength="120" bind:value=titel/></label>
            {felder.get_value().into_iter().enumerate().map(|(i, (_, text, loesung, punkte))| view! { <div class="eintrag"><h3>{format!("Aufgabe {}", i + 1)}</h3>
                <Feld name="Aufgabe" wert=text/><Feld name="Musterlösung" wert=loesung/>
                <label class="feld"><span>"Punkte"</span><input type="number" min="1" max="30" bind:value=punkte/></label></div> }).collect_view()}
            <p class="leise">"Hat schon jemand begonnen, lassen sich nur noch die Texte ändern."</p>
            <p class="fehler" role="alert">{fehler}</p>
            <button on:click=speichern>"Speichern"</button><span class="leise" role="status">{stand}</span>
            <Sicher text="Probearbeit löschen" frage="Wirklich? Auch alle Ergebnisse dazu gehen verloren." klasse="alt weg" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/probearbeiten/{id}"), &()).await { Ok(()) => gehe("/zettel"), Err(e) => fehler.set(e) } })/>
        </div> }
    })
}
