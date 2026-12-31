//! Probearbeiten auswählen und neue zusammenstellen.
use crate::{Wer, glas::Symbol, konto::Sicher, netz::*, zettel::note_schild};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

pub fn starte(id: i64, fehler: RwSignal<String>) {
    spawn_local(async move { match sende::<Bearbeitung>("POST", &format!("/api/probearbeiten/{id}/start"), &()).await { Ok(b) => gehe(&format!("/probe/{}", b.id)), Err(e) => { let _ = fehler.try_set(e); } } });
}

/// Eine Arbeit mit ihren Eckdaten und den bisherigen Ergebnissen.
#[component]
pub fn Karte(p: ProbearbeitKurz, #[prop(into)] name: String, fehler: RwSignal<String>, #[prop(optional, into)] weg: Option<Callback<i64>>) -> impl IntoView {
    let id = p.id;
    let offen = p.bearbeitungen.iter().any(|b| !b.abgegeben);
    let stufe = if p.schwer { "Schwer" } else if p.stufe > 0 { STUFEN[usize::from(p.stufe.min(3))] } else { "Leicht bis schwer" };
    view! { <article class="arbeit-karte">
        <div class="arbeit-kopf"><span class="arbeit-bild" aria-hidden="true"><Symbol name="aufgaben"/></span><div><h3>{name}</h3>
            <p class="leise">{format!("{} Aufgaben · {} Punkte · {} Minuten · {stufe}{}", p.aufgaben, p.punkte, p.minuten, if p.eigen { " · nur für dich" } else { "" })}</p></div></div>
        {p.bearbeitungen.into_iter().filter(|b| b.abgegeben).map(|b| view! { <a class="zeile" href=format!("#/probe/{}", b.id)><span>{format!("Abgegeben am {}", datum(b.am))}</span><span class="schild">{b.prozent.map(|x| format!("{x} % · "))}{note_schild(b.note)}</span></a> }).collect_view()}
        <button type="button" class=if offen { "" } else { "alt" } on:click=move |_| starte(id, fehler)>{if offen { "Weiterschreiben" } else { "Öffnen" }}</button>
        {weg.filter(|_| p.eigen).map(|w| view! { <Sicher text="Löschen" frage="Wirklich löschen? Auch deine Ergebnisse dazu gehen weg." tu=move |()| w.run(id)/> })}
    </article> }
}

#[component]
pub fn Liste() -> impl IntoView {
    view! { <div class="lernraum">
        <h1>"Probearbeiten"</h1>
        <p class="leise">"Wie in der Schule: ganze Arbeiten mit Teilaufgaben, Zeit und Note. Die Lösungen siehst du erst nach der Abgabe."</p>
        <a class="knopf haupt" href="#/neue-arbeit">"Neue Probearbeit zusammenstellen"</a>
        <Arbeitsliste/>
    </div> }
}

/// Bestellte und fertige Arbeiten. `fach`: nur diese, leer für alle.
#[component]
pub fn Arbeitsliste(#[prop(optional, into)] fach: String) -> impl IntoView {
    let fach = StoredValue::new(fach);
    let g = lade::<Arbeiten>("/api/arbeiten");
    let fehler = RwSignal::new(String::new());
    let loesche = move |pfad: String| spawn_local(async move { match sende::<()>("DELETE", &pfad, &()).await { Ok(()) => g.neu(), Err(e) => fehler.set(e) } });
    let weg = Callback::new(move |id: i64| loesche(format!("/api/arbeiten/{id}")));
    // Solange die KI schreibt, ab und zu nachsehen.
    Effect::new(move |_| if g.wert.with(|w| matches!(w, Some(Ok(a)) if a.in_arbeit.iter().any(|x| x.fehler.is_empty()))) { set_timeout(move || g.neu(), std::time::Duration::from_secs(5)); });
    view! {
        <p class="fehler" role="alert">{fehler}</p>
        {g.zeige(move |mut a| { fach.with_value(|f| if !f.is_empty() { a.da.retain(|p| p.fach == *f); a.in_arbeit.retain(|p| p.fach == *f) }); view! {
            {a.in_arbeit.into_iter().map(|x| { let id = x.id; let kaputt = !x.fehler.is_empty(); view! { <div class="zettel in-arbeit" class:kaputt=kaputt role="status">
                <strong>{x.titel}</strong><p class="leise">{if kaputt { x.fehler } else if x.meldung.is_empty() { "Deine Arbeit ist bestellt und wird gleich geschrieben. Du kannst die App solange schließen.".into() } else if x.meldung.contains("Rechner ist aus") { "Der KI-Rechner ist gerade aus. Sobald er wieder an ist, wird deine Arbeit geschrieben. Du kannst die App solange schließen.".into() } else { format!("{} Das dauert ein paar Minuten. Du kannst die App solange schließen.", if x.meldung.ends_with(['.', '!']) { x.meldung } else { format!("{}.", x.meldung) }) }}</p>
                {(!kaputt).then(|| view! { <span class="laeuft-balken" aria-hidden="true"><i></i></span> })}
                <button type="button" class="alt klein weg" on:click=move |_| loesche(format!("/api/arbeitswuensche/{id}"))>{if kaputt { "Entfernen" } else { "Abbrechen" }}</button></div> } }).collect_view()}
            {if a.da.is_empty() { view! { {fach.with_value(String::is_empty).then(|| view! { <div class="zettel"><p>"Noch gibt es keine Probearbeit. Stell dir oben eine aus deinen Lernzetteln zusammen."</p></div> })} }.into_any() } else { view! { <div class="arbeiten">{a.da.into_iter().map(|p| { let name = p.titel.clone(); view! { <Karte p name fehler weg/> } }).collect_view()}</div> }.into_any() }}
        } })}
    }
}

#[component]
pub fn Neu(zettel: i64) -> impl IntoView {
    let admin = expect_context::<Wer>().0.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin));
    let wahl = RwSignal::new(if zettel > 0 { vec![zettel] } else { vec![] });
    let (stufe, minuten, teilen) = (RwSignal::new(0u8), RwSignal::new(ARBEIT_MINUTEN[0]), RwSignal::new(false));
    let (laeuft, fehler) = (RwSignal::new(false), RwSignal::new(String::new()));
    let liste = lade::<Vec<ZettelKurz>>("/api/zettel");
    let einer = Memo::new(move |_| wahl.with(Vec::len) == 1);
    let los = move |_| {
        laeuft.set(true);
        let w = NeueArbeit { zettel: wahl.get_untracked(), stufe: stufe.get_untracked(), minuten: minuten.get_untracked(), teilen: teilen.get_untracked() && einer.get_untracked() };
        spawn_local(async move { match sende::<i64>("POST", "/api/arbeiten", &w).await { Ok(_) => ersetze("/arbeiten"), Err(e) => { let _ = fehler.try_set(e); let _ = laeuft.try_set(false); } } });
    };
    view! { <div class="lernraum assistent">
        <div class="assistent-kopf"><button type="button" class="glas rund" aria-label="Schließen" on:click=move |_| zurueck_um(-1)><Symbol name="zu"/></button></div>
        <div class="assistent-mitte"><div class="schritt">
            <h1>"Neue Probearbeit"</h1>
            <p class="leise">"Die KI schreibt dir eine ganze Klassenarbeit aus deinen Lernzetteln: mit Material, Teilaufgaben und Punkten."</p>
            <h2>"Worüber?"</h2>
            {liste.zeige(move |l| { let l = StoredValue::new(l.into_iter().filter(|z| z.lesen).collect::<Vec<_>>()); if l.with_value(Vec::is_empty) { return view! { <div class="zettel"><p>"Dafür brauchst du zuerst einen Lernzettel."</p></div> }.into_any(); }
                // Eine Arbeit gehört zu einem Fach: Nach der ersten Wahl bleiben nur dessen Lernzettel.
                let fach = Memo::new(move |_| wahl.with(|w| w.first().and_then(|w| l.with_value(|l| l.iter().find(|z| z.id == *w).map(|z| z.fach.clone())))));
                let mut faecher: Vec<String> = l.with_value(|l| l.iter().map(|z| z.fach.clone()).collect());
                faecher.dedup();
                faecher.into_iter().map(|f| { let (name, f2) = (f.clone(), f.clone()); view! { <Show when=move || fach.get().is_none_or(|x| x == f2)><h3>{name.clone()}</h3><div class="themen">{l.with_value(|l| l.iter().filter(|z| z.fach == f).map(|z| { let id = z.id; let an = move || wahl.with(|w| w.contains(&id)); view! {
                    <button type="button" class="thema" class:an=an aria-pressed=move || an().to_string() on:click=move |_| wahl.update(|w| if w.contains(&id) { w.retain(|x| *x != id) } else if w.len() < 6 { w.push(id) })>{move || an().then(|| view! { <Symbol name="haken"/> })}<span>{z.titel.clone()}{crate::zettel::wann(z.erstellt)}</span></button> } }).collect_view())}</div></Show> } }).collect_view().into_any() })}
            <p class="leise">{move || match wahl.with(Vec::len) { 0 => "Du kannst auch mehrere aus demselben Fach wählen.".to_string(), 1 => "1 Lernzettel gewählt. Bis zu 6 aus demselben Fach gehen.".into(), n => format!("{n} Lernzettel gewählt.") }}</p>
            <h2>"Wie schwer?"</h2>
            <div class="zeilen-wahl">{[(0u8, "Wie in der Schule", "Von leicht bis schwer gemischt"), (1, "Einfach", "Mehr Grundlagen"), (2, "Mittel", "Viel Anwenden und Erklären"), (3, "Schwer", "Mehr Fälle, Vergleiche und Urteile")].map(|(s, n, t)| view! { <button type="button" class="zeile-wahl stufe-wahl" class:an=move || stufe.get() == s aria-pressed=move || (stufe.get() == s).to_string() on:click=move |_| stufe.set(s)><strong>{n}</strong><span>{t}</span></button> })}</div>
            <h2>"Wie lang?"</h2>
            <div class="anzahl-wahl" role="group" aria-label="Zeit">{ARBEIT_MINUTEN.map(|n| view! { <button type="button" class:an=move || minuten.get() == n aria-pressed=move || (minuten.get() == n).to_string() on:click=move |_| minuten.set(n)>{format!("{n} Min.")}</button> })}</div>
            {admin.then(|| view! { <Show when=move || einer.get()><label class="wahl"><input type="checkbox" bind:checked=teilen/><span>"Für alle, die diesen Lernzettel haben. Sonst siehst nur du sie."</span></label></Show> })}
        </div></div>
        <div class="assistent-fuss"><p class="fehler" role="alert">{fehler}</p><button type="button" class="haupt" disabled=move || laeuft.get() || wahl.with(Vec::is_empty) on:click=los>{move || if wahl.with(Vec::is_empty) { "Wähle einen Lernzettel" } else { "Arbeit schreiben lassen" }}</button></div>
    </div> }
}
