//! Diagramme lesen: Schritt für Schritt durch ein Diagramm, dessen Zahlen die App sich ausdenkt.
use crate::{figur::Figur, glas::{Symbol, tick}, netz::*};
use gemeinsam::diagramme::{Diagramm, DiagrammArt, Loesung, diagramm};
use gemeinsam::rechnen::zahl;
use leptos::prelude::*;

#[component]
pub fn Uebersicht() -> impl IntoView {
    view! { <h1>"Diagramme"</h1><p class="leise">"Lies immer neue Diagramme Schritt für Schritt aus. Alle Zahlen und Orte sind erfunden."</p>
        <div class="zettel">{DiagrammArt::ALLE.map(|a| view! { <a class="zeile" href=format!("#/diagramme/{}", a.kuerzel())><span><strong>{a.name()}</strong><br/><span class="leise">{a.text()}</span></span><Symbol name="vor"/></a> })}</div>
        <div class="zettel"><h2>"Material aus deinem Buch"</h2><p class="leise">"Beschreib es selbst. Die App hilft dir, nichts zu vergessen."</p>
            {[("quelle-vorstellen", "Quelle vorstellen"), ("quelle-beurteilen", "Quelle beurteilen"), ("diagramm", "Diagramm beschreiben"), ("karte", "Karte beschreiben")].map(|(k, t)| view! { <a class="zeile" href=format!("#/schreiben/{k}")><strong>{t}</strong><Symbol name="vor"/></a> })}</div>
    }
}

/// Runde Schritte für die Achse, höchstens sechs.
fn achse(hoch: f64) -> f64 { let mut s = 1.0; for f in [2.0, 2.5, 2.0].into_iter().cycle() { if hoch / s <= 6.0 { break; } s *= f; } s }

/// Zeichnet das Diagramm. Die Werte stehen dabei, sonst ließe sich nichts genau ablesen.
fn bild(d: &Diagramm) -> impl IntoView + use<> {
    let (b, h, links, unten, oben) = (360.0, 250.0, 40.0, 34.0, 22.0);
    let hoch = d.werte.iter().copied().fold(0.0, f64::max);
    let schritt = achse(hoch);
    let max = (hoch / schritt).ceil() * schritt;
    let y = move |v: f64| h - unten - v / max * (h - unten - oben);
    let breit = (b - links - 8.0) / d.werte.len() as f64;
    let x = move |i: usize| links + breit * (i as f64 + 0.5);
    let linie = d.art == DiagrammArt::Linie;
    let gitter = (0..=(max / schritt).round() as u32).map(|k| { let v = f64::from(k) * schritt; view! { <line class="gitter" x1=links x2=b - 8.0 y1=y(v) y2=y(v)/><text x=links - 6.0 y=y(v) + 4.0 text-anchor="end">{zahl(v)}</text> } }).collect_view();
    let punkte = d.werte.iter().enumerate().map(|(i, v)| format!("{:.1},{:.1}", x(i), y(*v))).collect::<Vec<_>>().join(" ");
    let marken = d.werte.iter().zip(&d.namen).enumerate().map(|(i, (v, n))| { let (v, n, s) = (*v, n.clone(), breit * 0.56); let tipp = format!("{n}: {} {}", zahl(v), d.einheit); view! { <g><title>{tipp}</title>
        <rect class="treffer" x=x(i) - breit / 2.0 y=oben width=breit height=h - unten - oben/>
        {if linie { view! { <circle class="punkt" cx=x(i) cy=y(v) r="4.5"/> }.into_any() } else { view! { <path class="saeule-blau" d=format!("M{:.1} {:.1}V{:.1}q0-4 4-4h{:.1}q4 0 4 4V{:.1}z", x(i) - s / 2.0, y(0.0), y(v) + 4.0, s - 8.0, y(0.0))/> }.into_any() }}
        <text class="wert" x=x(i) y=y(v) - 9.0 text-anchor="middle">{zahl(v)}</text><text x=x(i) y=h - 14.0 text-anchor="middle">{n}</text></g> } }).collect_view();
    view! { <svg viewBox=format!("0 0 {b} {h}") role="img" aria-label=format!("{}: {}", d.titel, d.namen.iter().zip(&d.werte).map(|(n, v)| format!("{n} {}", zahl(*v))).collect::<Vec<_>>().join(", "))>
        {gitter}<text x="2" y="10">{d.einheit}</text>{linie.then(|| view! { <polyline class="linie-blau" points=punkte/> })}{marken}</svg> }
}

/// Klimadiagramm wie im Schulbuch: 10 °C stehen auf gleicher Höhe wie 20 mm. Über 100 mm ist die Achse gestaucht.
fn klimabild(d: &Diagramm) -> impl IntoView + use<> {
    let kalt = d.werte.iter().copied().fold(0.0, f64::min);
    let nass = d.regen.iter().copied().fold(0.0, f64::max);
    // In Zwanzigern mm: über 100 mm steht ein Kästchen für 100 mm.
    let hoehe = |mm: f64| if mm <= 100.0 { mm / 20.0 } else { 5.0 + (mm - 100.0) / 100.0 };
    let (auf, ab) = (hoehe(nass).ceil().max(4.0) as i32, (-kalt / 10.0).ceil() as i32);
    let (b, links, rechts, oben, kasten) = (360.0, 34.0, 38.0, 26.0, 30.0);
    let null = oben + f64::from(auf) * kasten;
    let h = null + f64::from(ab) * kasten + 24.0;
    let breit = (b - links - rechts) / 12.0;
    let x = move |i: usize| links + breit * (i as f64 + 0.5);
    let gitter = (-ab..=auf).map(|k| { let y = null - f64::from(k) * kasten; view! { <line class="gitter" class:null=k == 0 x1=links x2=b - rechts y1=y y2=y/>{(k <= 5).then(|| view! { <text x=links - 5.0 y=y + 4.0 text-anchor="end">{k * 10}</text> })}{(k >= 0).then(|| view! { <text x=b - rechts + 5.0 y=y + 4.0>{if k <= 5 { k * 20 } else { (k - 4) * 100 }}</text> })} } }).collect_view();
    let punkte = d.werte.iter().enumerate().map(|(i, t)| format!("{:.1},{:.1}", x(i), null - t / 10.0 * kasten)).collect::<Vec<_>>().join(" ");
    let saeulen = d.regen.iter().zip(&d.werte).zip(&d.namen).enumerate().map(|(i, ((mm, t), n))| { let hh = hoehe(*mm) * kasten; view! { <g><title>{format!("{n}: {} °C, {} mm", zahl(*t), zahl(*mm))}</title><rect class="treffer" x=x(i) - breit / 2.0 y=oben width=breit height=h - oben - 24.0/><rect class="saeule-blau" x=x(i) - breit * 0.36 y=null - hh width=breit * 0.72 height=hh rx="2"/></g><text x=x(i) y=h - 6.0 text-anchor="middle">{n.chars().next().map(String::from)}</text> } }).collect_view();
    let tabelle = d.namen.iter().zip(d.werte.iter().zip(&d.regen)).map(|(n, (t, mm))| view! { <tr><th scope="row">{n.clone()}</th><td>{format!("{} °C", zahl(*t))}</td><td>{format!("{} mm", zahl(*mm))}</td></tr> }).collect_view();
    view! { <svg viewBox=format!("0 0 {b} {h}") role="img" aria-label="Klimadiagramm, die Werte stehen in der Tabelle darunter">{gitter}<text x="6" y="12">"°C"</text><text x=b - 6.0 y="12" text-anchor="end">"mm"</text>{saeulen}<polyline class="linie-rot" points=punkte/></svg>
        <p class="diagramm-legende"><span class="rot">"Temperatur"</span><span class="blau">"Niederschlag"</span></p>
        <details><summary>"Werte als Tabelle"</summary><table class="klima-tabelle"><tbody>{tabelle}</tbody></table></details> }
}

#[component]
pub fn Lesen(kuerzel: String) -> impl IntoView {
    let Some(art) = DiagrammArt::ALLE.into_iter().find(|a| a.kuerzel() == kuerzel) else { return view! { <div class="zettel"><p>"Dieses Diagramm gibt es nicht."</p><a class="knopf" href="#/diagramme">"Alle Diagramme"</a></div> }.into_any() };
    let nr = RwSignal::new(0u32);
    view! { <div class="lernraum assistent quiz diagramm-raum"><For each=move || [nr.get()] key=|n| *n children=move |_| view! { <Runde d=diagramm(art, crate::training::zufall()) neu=Callback::new(move |()| nr.update(|n| *n += 1))/> }/></div> }.into_any()
}

#[component]
fn Runde(d: Diagramm, neu: Callback<()>) -> impl IntoView {
    let (gesamt, stelle, richtige) = (d.schritte.len(), RwSignal::new(0usize), RwSignal::new(0usize));
    let klima = d.art == DiagrammArt::Klima;
    let kopf = view! { <h1>{d.titel.clone()}</h1><figure class="diagramm">{if klima { klimabild(&d).into_any() } else { bild(&d).into_any() }}<figcaption class="leise">"Erfundene Zahlen zum Üben"</figcaption></figure> };
    let schritte = StoredValue::new(d.schritte);
    view! {
        <div class="assistent-kopf"><button type="button" class="glas rund" aria-label="Schließen" on:click=move |_| zurueck_um(-1)><Symbol name="zu"/></button>
            <div class="fortschritt" role="progressbar" aria-label="Fortschritt" aria-valuemin="0" aria-valuemax=gesamt aria-valuenow=stelle><i style=move || format!("width:{}%", 100 * stelle.get() / gesamt)></i></div>
            <span class="quiz-zahl">{move || format!("{}/{gesamt}", (stelle.get() + 1).min(gesamt))}</span></div>
        <div class="diagramm-oben">{kopf}</div>
        <For each=move || [stelle.get()] key=|n| *n children=move |i| {
            let Some(s) = schritte.with_value(|s| s.get(i).cloned()) else { return view! {
                <div class="assistent-mitte"><div class="schritt training-ende"><Figur pose="jubelt"/><h2>"Diagramm ausgewertet!"</h2><p>{format!("{} von {gesamt} Schritten richtig.", richtige.get_untracked())}</p><p class="leise">"In dieser Reihenfolge kannst du jedes Diagramm beschreiben: Thema, Werte, Entwicklung, dann erst die Gründe."</p></div></div>
                <div class="assistent-fuss"><button type="button" class="haupt" on:click=move |_| { neu.run(()); window().scroll_to_with_x_and_y(0.0, 0.0); }>"Neues Diagramm"</button></div> }.into_any() };
            let (wert, erg) = (RwSignal::new(String::new()), RwSignal::new(None::<bool>));
            let s2 = StoredValue::new(s.clone());
            let pruefe = move || { if erg.with_untracked(Option::is_some) || wert.with_untracked(|w| w.trim().is_empty()) { return; } let ok = s2.with_value(|s| wert.with_untracked(|w| s.stimmt(w))); if ok { tick(); richtige.update(|r| *r += 1); } erg.set(Some(ok)); };
            let eingabe = match s.loesung.clone() {
                Loesung::Auswahl { optionen, richtig } => view! { <ul class="optionen">{optionen.into_iter().enumerate().map(|(k, o)| { let an = move || wert.with(|w| *w == k.to_string()); view! { <li><button type="button" class="option" class:an=an class:richtig=move || erg.with(Option::is_some) && k == richtig class:falsch=move || erg.with(Option::is_some) && k != richtig && an() aria-pressed=move || an().to_string() disabled=move || erg.with(Option::is_some) on:click=move |_| wert.set(k.to_string())><span class="buchstabe" aria-hidden="true">{char::from(b'A' + k as u8).to_string()}</span><span>{o}</span></button></li> } }).collect_view()}</ul> }.into_any(),
                Loesung::Zahl { einheit, .. } => view! { <form class="zahl-antwort" on:submit=move |ev| { ev.prevent_default(); pruefe(); }><input aria-label="Dein Ergebnis" placeholder="Zahl" autocomplete="off" readonly=move || erg.with(Option::is_some) prop:value=wert on:input=move |ev| wert.set(event_target_value(&ev))/><b>{einheit}</b></form> }.into_any(),
            };
            view! {
                <div class="assistent-mitte"><div class="schritt"><p class="frage-kopf"><span class="schild">{s.name}</span></p><h2>{s.text.clone()}</h2>{eingabe}
                    {move || erg.get().map(|ok| s2.with_value(|s| view! { <div class="box loesung" role="status">{(!ok).then(|| view! { <strong>{format!("Richtig ist: {}", s.loesungstext())}</strong> })}<p>{s.darum.clone()}</p></div> }))}</div></div>
                <div class="assistent-fuss">{move || match erg.get() {
                    None => view! { <button type="button" class="haupt" disabled=move || wert.with(|w| w.trim().is_empty()) on:click=move |_| pruefe()>"Prüfen"</button> }.into_any(),
                    Some(ok) => view! { <div class="rueck" class:gut=ok class:schlecht=!ok><strong><Symbol name=if ok { "haken" } else { "kreislauf" }/>{if ok { "Richtig!" } else { "Nicht ganz" }}</strong><button type="button" class="haupt" on:click=move |_| stelle.update(|s| *s += 1)>"Weiter"</button></div> }.into_any(),
                }}</div>
            }.into_any()
        }/>
    }
}
