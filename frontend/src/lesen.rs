//! Lernmodus: ein Lernzettel Seite für Seite, dazu der Fortschritt.
use crate::{gestaltung::wort, abfrage::Konfetti, glas::{Lesewerkzeug, still}, netz::*, zettel::{note_schild, punkte, schritt, wichtigstes}};
use gemeinsam::*;
use leptos::prelude::*;

/// Seite 0 eines Kapitels ist der Überblick, danach kommen die Erklärschritte.
#[component]
pub fn Seite(id: i64) -> impl IntoView {
    let ich = expect_context::<crate::Wer>().0.with_untracked(|w| w.as_ref().map_or(0, |i| i.id));
    // Früher hing beides nur am Zettel, nicht an der Person. Wem es gehört, ist nicht mehr zu erkennen.
    for alt in ["lesen", "zeichen"] { vergiss(&format!("{alt}-{id}")); }
    lade::<Zettel>(format!("/api/zettel/{id}")).zeige(move |z| {
        // Je Person, und nur seit sie den Zettel zuletzt neu bekommen hat.
        let beginn = z.beginn;
        let hole = move |was: &str| gemerkt(&format!("{was}-{ich}-{id}")).and_then(|w| w.strip_prefix(&format!("{beginn}:")).map(String::from)).unwrap_or_default();
        let merke_hier = move |was: &str, wert: String| merke(&format!("{was}-{ich}-{id}"), &format!("{beginn}:{wert}"));
        let nr = RwSignal::new(hole("lesen").parse::<usize>().unwrap_or(0));
        let marken = RwSignal::new(hole("zeichen").split(',').filter_map(|n| n.parse::<usize>().ok()).collect::<Vec<_>>());
        Effect::new(move |_| merke_hier("lesen", nr.get().to_string()));
        let seiten: Vec<(usize, usize)> = z.kapitel.iter().enumerate().flat_map(|(k, x)| (0..=x.inhalt.erklaerschritte.len()).map(move |s| (k, s))).collect();
        let n = seiten.len();
        // n heißt: durchgelesen. Ein gekürzter Zettel darf nicht ins Leere führen.
        if nr.get_untracked() >= n { nr.set(0); }
        let springe = move |zu: usize| { still(); nr.set(zu); window().scroll_to_with_x_and_y(0.0, 0.0); };
        let blaettern = Callback::new(move |vor: bool| { let jetzt = nr.get_untracked(); springe(if vor { (jetzt + 1).min(n) } else { jetzt.saturating_sub(1) }) });
        let gemerkt_hier = Signal::derive(move || marken.with(|m| m.contains(&nr.get())));
        let um = Callback::new(move |()| {
            let hier = nr.get_untracked();
            marken.update(|m| { if m.contains(&hier) { m.retain(|x| *x != hier) } else { m.push(hier); m.sort() } });
            merke_hier("zeichen", marken.with_untracked(|m| m.iter().map(usize::to_string).collect::<Vec<_>>().join(",")));
        });
        let titel = z.kurz.titel.clone();
        let farbe = stichpunkte::farbe(&z.kurz.fach);
        let namen = { let (k, s) = (z.kapitel.iter().map(|k| k.thema.clone()).collect::<Vec<_>>(), seiten.clone()); move |i: usize| s.get(i).map(|(a, b)| if *b == 0 { format!("{}: Überblick", k[*a]) } else { format!("{}: Schritt {b}", k[*a]) }).unwrap_or_default() };
        let quiz = z.kurz.fragen > 0;
        let kapitel = z.kapitel;
        view! {
            <div class="lesekopf">
                <p class="leise">{titel}</p>
                <div class="balken" role="progressbar" aria-label="Fortschritt" aria-valuemin="0" aria-valuemax=n aria-valuenow=nr><i style=move || format!("width:{}%", 100 * nr.get().min(n) / n.max(1))></i></div>
            </div>
            // Ein Schlüssel je Seite, damit jede neu hereingleitet.
            <For each=move || [nr.get()] key=|i| *i children=move |i| {
                let Some((k, s)) = seiten.get(i).copied() else {
                    return view! { <div class="zettel"><Konfetti/><h1>"Durchgelesen ✓"</h1><p>"Prüfe jetzt, was hängen geblieben ist."</p>
                        {quiz.then(|| view! { <a class="knopf" href=format!("#/karten/{id}")>"Karteikarten"</a><a class="knopf alt" href=format!("#/quiz/{id}")>"Quiz starten"</a> })}
                        <button class="alt" on:click=move |_| springe(0)>"Von vorne lesen"</button></div> }.into_any();
                };
                let (thema, x) = (kapitel[k].thema.clone(), &kapitel[k].inhalt);
                view! { <article class=format!("lesetext seite {farbe}")>
                    <p class="leise">{if s == 0 { "Überblick".to_string() } else { format!("Schritt {s} von {}", x.erklaerschritte.len()) }}</p>
                    <h1>{thema}</h1>
                    {if s == 0 { view! { <p>{x.ueberblick.clone()}</p>{wichtigstes(&x.kernpunkte)}{punkte(wort("begriffe"), x.begriffe.clone())} }.into_any() } else { view! { <div>{schritt(x, s - 1, None)}</div> }.into_any() }}
                </article> }.into_any()
            }/>
            {move || { let m = marken.get(); (!m.is_empty()).then(|| view! { <details class="marken"><summary>{format!("Lesezeichen ({})", m.len())}</summary>
                {m.into_iter().map(|i| view! { <button class="verweis" on:click=move |_| springe(i)>{namen(i)}</button><br/> }).collect_view()}</details> }) }}
            {move || (nr.get() < n).then(|| view! { <Lesewerkzeug blaettern erste=Signal::derive(move || nr.get() == 0) zeichen=(gemerkt_hier, um)/> })}
        }
    })
}

pub fn stand_balken(s: &ZettelStand) -> impl IntoView + use<> {
    let p = |x: u32| 100 * x / s.fragen.max(1);
    view! { <div class="balken doppelt" role="img" aria-label=format!("{} von {} Fragen gewusst, {} sicher", s.gewusst, s.fragen, s.sicher)><i class="blass" style=format!("width:{}%", p(s.gewusst))></i><i style=format!("width:{}%", p(s.sicher))></i></div> }
}

#[component]
pub fn Fortschritt() -> impl IntoView {
    view! { <h1>{move || wort("seite-fortschritt")}</h1>
        {lade::<Vec<PfadKurz>>("/api/pfade").zeige(|l| (!l.is_empty()).then(|| view! { <div class="zettel"><h2>"Lernpfade"</h2>{l.into_iter().map(|p| view! { <a class="zeile" href=format!("#/pfad/{}", p.id)>
            <span class="breit"><strong>{p.titel}</strong><span class="balken"><i style=format!("width:{}%", p.fortschritt)></i></span><span class="leise">{format!("{} % · ", p.fortschritt)}<span class="stern">"★"</span>{format!(" {} von {}", p.sterne, p.sterne_moeglich)}</span></span></a> }).collect_view()}</div> }))}
        {lade::<Vec<ZettelStand>>("/api/fortschritt").zeige(|mut l| { l.retain(|s| s.fragen > 0 || !s.noten.is_empty()); if l.is_empty() { view! { <div class="zettel"><p>"Hier siehst du, wie viel du schon kannst, sobald du lernst."</p></div> }.into_any() } else {
            view! { <div class="raster">{l.into_iter().map(|s| view! { <div class="zettel"><p class="leise">{s.fach.clone()}</p><h2>{s.titel.clone()}</h2>{stand_balken(&s)}
                <p>{format!("{} von {} Fragen gewusst, davon {} sicher.", s.gewusst, s.fragen, s.sicher)}</p>
                {s.noten.into_iter().map(|b| view! { <a class="zeile" href=format!("#/probe/{}", b.id)><span>{format!("Probearbeit vom {}", datum(b.am))}</span><span class="schild">{note_schild(b.note)}</span></a> }).collect_view()}</div> }).collect_view()}</div>
                <p class="leise">"Das siehst nur du."</p> }.into_any()
        } })}
    }
}
