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
            {z.probearbeiten.into_iter().filter(|p| !p.eigen).map(|p| view! { <a class="knopf alt" href=format!("#/probe-bearbeiten/{}", p.id)>{format!("{}Probearbeit bearbeiten: {}", if p.schwer { "Schwere " } else { "" }, p.titel)}</a> }).collect_view()}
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
        <Vorrat kapitel=id/>
        <p class="fehler" role="alert">{fehler}</p>
        <button on:click=speichern>"Speichern"</button><span class="leise" role="status">{stand}</span>
        <button type="button" class="alt" on:click=move |_| spawn_local(async move { match hole::<Vec<Version>>(&format!("/api/kapitel/{id}/versionen")).await { Ok(v) => versionen.set(Some(v)), Err(e) => fehler.set(e) } })>"Frühere Fassungen"</button>
        {move || versionen.get().map(|l| if l.is_empty() { view! { <p class="leise">"Es gibt noch keine frühere Fassung."</p> }.into_any() } else { l.into_iter().map(|v| { let nr = v.id; view! { <div class="zeile">
            <span>{format!("Bis {}: {}", datum(v.am), v.thema)}<br/><span class="leise">{v.anfang}</span></span><Sicher text="Zurückholen" klasse="alt klein" tu=move |()| zurueckholen(nr)/></div> } }).collect_view().into_any() })}
    </details> }
}

/// Wie man die Lösung einer Aufgabenart in Zeilen schreibt.
fn zeilen_hilfe(a: AufgabenArt) -> Option<&'static str> {
    match a {
        AufgabenArt::Auswahl | AufgabenArt::Mehrfach | AufgabenArt::Wahr => Some("Antworten (je Zeile eine, vor richtigen +, vor falschen -)"),
        AufgabenArt::Zuordnen | AufgabenArt::Beschriften => Some("Paare (je Zeile „links = rechts“, ohne Partner „= rechts“)"),
        AufgabenArt::Luecken => Some("Text, Lösungen in [[ ]], mehrere mit | getrennt"),
        AufgabenArt::Ordnen => Some("Schritte in der richtigen Reihenfolge (je Zeile einer)"),
        AufgabenArt::Rechnen => Some("Ergebnis und Einheit"),
        AufgabenArt::Frei => Some("Erwartungshorizont (je Zeile ein Gedanke, je einer ein Punkt)"),
    }
}

/// Eine Aufgabe als Eingabefelder.
#[derive(Clone)]
struct AufgabeFeld { t: AufgabenText, titel: RwSignal<String>, material: RwSignal<String>, text: RwSignal<String>, zeilen: RwSignal<String>, loesung: RwSignal<String>, punkte: RwSignal<String>, stufe: RwSignal<u8> }
impl AufgabeFeld {
    fn neu(t: &AufgabenText) -> Self { let s = |x: &str| RwSignal::new(x.to_string()); Self { titel: s(&t.titel), material: s(&t.material), text: s(&t.text), zeilen: s(&t.zeilen), loesung: s(&t.loesung), punkte: RwSignal::new(t.punkte.to_string()), stufe: RwSignal::new(t.stufe), t: t.clone() } }
    fn stand(&self) -> AufgabenText { AufgabenText { titel: self.titel.get_untracked(), material: self.material.get_untracked(), text: self.text.get_untracked(), zeilen: self.zeilen.get_untracked(), loesung: self.loesung.get_untracked(), punkte: self.punkte.get_untracked().parse().unwrap_or(0), stufe: self.stufe.get_untracked(), ..self.t.clone() } }
    fn zeige(&self, kopf: String, quiz: bool) -> impl IntoView + use<> {
        let hilfe = self.t.art.and_then(zeilen_hilfe);
        let art = self.t.art.map(AufgabenArt::name);
        let (titel, material, text, zeilen, loesung, punkte, stufe) = (self.titel, self.material, self.text, self.zeilen, self.loesung, self.punkte, self.stufe);
        view! { <h3>{kopf}" "<span class="schild">{art}</span></h3>
            {(!quiz && !self.t.teil).then(|| view! { <Feld name="Überschrift" wert=titel zeilen=1/><Feld name="Material (Text, auf den sich alle Teile beziehen)" wert=material/> })}
            <Feld name="Aufgabe" wert=text/>
            {hilfe.map(|h| view! { <Feld name=h wert=zeilen/> })}
            <Feld name=if self.t.art == Some(AufgabenArt::Frei) { "Musterlösung" } else { "Erklärung zur Lösung" } wert=loesung/>
            {if quiz { view! { <label class="feld"><span>"Schwierigkeit"</span><select on:change=move |ev| stufe.set(event_target_value(&ev).parse().unwrap_or(1))>
                {(1..=3u8).map(|n| view! { <option value=n.to_string() selected=stufe.get_untracked() == n>{STUFEN[usize::from(n)]}</option> }).collect_view()}</select></label> }.into_any() }
              else { view! { <label class="feld"><span>"Punkte"</span><input type="number" min="1" max="30" bind:value=punkte/></label> }.into_any() }}
        }
    }
}

/// Fragen, die die KI fürs Quiz auf Vorrat geschrieben hat.
#[component]
fn Vorrat(kapitel: i64) -> impl IntoView {
    let auf = RwSignal::new(false);
    let (stand, fehler) = (RwSignal::new(""), RwSignal::new(String::new()));
    let mehr = move |_| spawn_local(async move { match sende::<()>("POST", &format!("/api/kapitel/{kapitel}/quizfragen"), &()).await { Ok(()) => { fehler.set(String::new()); stand.set("Die KI schreibt neue Fragen. Das dauert ein paar Minuten.") } Err(e) => fehler.set(e) } });
    view! { <details on:toggle=move |_| auf.set(true)><summary>"Weitere Aufgaben fürs Quiz"</summary>
        <p class="leise">"Zuordnen, Lücken, Rechnen und freie Antworten. Das Quiz mischt sie mit den Fragen oben."</p>
        <Show when=move || auf.get()>{ let g = lade::<Vec<VorratsFrage>>(format!("/api/kapitel/{kapitel}/quizfragen")); g.zeige(move |l| if l.is_empty() { view! { <p class="leise">"Noch keine."</p> }.into_any() } else { l.into_iter().map(|v| {
            let (id, feld, meldung) = (v.id, StoredValue::new(AufgabeFeld::neu(&AufgabenText::aus(&v.aufgabe))), RwSignal::new(String::new()));
            view! { <details class="eintrag"><summary>{format!("{}: {}", v.aufgabe.art().name(), v.aufgabe.text.chars().take(70).collect::<String>())}</summary>
                {feld.with_value(|f| f.zeige(STUFEN[usize::from(v.aufgabe.stufe.min(3))].into(), true))}
                <button type="button" class="klein" on:click=move |_| { let t = feld.with_value(AufgabeFeld::stand); spawn_local(async move { let r = sende::<()>("PUT", &format!("/api/quizfragen/{id}"), &t).await; let _ = meldung.try_set(match r { Ok(()) => "Gespeichert ✓".into(), Err(e) => e }); }) }>"Speichern"</button>
                <Sicher text="Löschen" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/quizfragen/{id}"), &()).await { Ok(()) => g.neu(), Err(e) => meldung.set(e) } })/><span class="leise" role="status">{meldung}</span></details> }
        }).collect_view().into_any() }) }</Show>
        <button type="button" class="alt klein" on:click=mehr>"Neue Aufgaben schreiben lassen"</button><span class="leise" role="status">{stand}</span><p class="fehler" role="alert">{fehler}</p>
    </details> }
}

#[component]
pub fn Probe(id: i64) -> impl IntoView {
    lade::<ProbearbeitText>(format!("/api/probearbeiten/{id}")).zeige(move |p| {
        let titel = RwSignal::new(p.titel.clone());
        let felder = StoredValue::new(p.aufgaben.iter().map(AufgabeFeld::neu).collect::<Vec<_>>());
        let (stand, fehler) = (RwSignal::new(""), RwSignal::new(String::new()));
        let speichern = move |_| {
            stand.set("");
            fehler.set(String::new());
            let t = ProbearbeitText { titel: titel.get_untracked(), aufgaben: felder.with_value(|f| f.iter().map(AufgabeFeld::stand).collect()) };
            spawn_local(async move { match sende::<()>("PUT", &format!("/api/probearbeiten/{id}"), &t).await { Ok(()) => { let _ = stand.try_set("Gespeichert ✓"); } Err(e) => { let _ = fehler.try_set(e); } } });
        };
        // Nummern wie in der Arbeit, auch ohne die ganzen Aufgaben.
        let namen = nummern(&p.aufgaben.iter().map(|a| Aufgabe { teil: a.teil, ..Default::default() }).collect::<Vec<_>>());
        view! { <div class="zettel">
            <h1>"Probearbeit bearbeiten"</h1>
            <label class="feld"><span>"Titel"</span><input maxlength="120" bind:value=titel/></label>
            {felder.with_value(|f| f.iter().zip(namen).map(|(f, n)| view! { <div class="eintrag">{f.zeige(format!("Aufgabe {n}"), false)}</div> }).collect_view())}
            <p class="leise">"Hat schon jemand begonnen, lassen sich nur noch Texte und Erklärungen ändern."</p>
            <p class="fehler" role="alert">{fehler}</p>
            <button on:click=speichern>"Speichern"</button><span class="leise" role="status">{stand}</span>
            <Sicher text="Probearbeit löschen" frage="Wirklich? Auch alle Ergebnisse dazu gehen verloren." klasse="alt weg" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/probearbeiten/{id}"), &()).await { Ok(()) => gehe("/zettel"), Err(e) => fehler.set(e) } })/>
        </div> }
    })
}
