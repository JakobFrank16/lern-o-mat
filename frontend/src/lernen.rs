//! Bereich „Lernen“: zu jedem Lernzettel Lernpfad, Karten, Quiz und Probearbeiten.
use crate::{Wer, konto::Sicher, lesen::stand_balken, netz::*, pfad::noch, zettel::note_schild};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

fn balken(prozent: u8) -> impl IntoView { view! { <div class="balken" role="img" aria-label=format!("{prozent} Prozent geschafft")><i style=format!("width:{prozent}%")></i></div> } }

fn heute_text(p: &PfadKurz) -> String {
    match p.heute_offen { _ if p.termin && p.tage <= 0 => format!("{} % geschafft", p.fortschritt), 0 => "Für heute alles erledigt ✓".into(), 1 => "Heute noch 1 Schritt".into(), n => format!("Heute noch {n} Schritte") }
}

/// Nach Fach geordnet, je Lernzettel eine Karte: So bleibt alles zusammen, was zusammengehört.
#[component]
pub fn Uebersicht() -> impl IntoView {
    view! { <h1>"Lernen"</h1>
        {lade::<Vec<LernStoff>>("/api/lernen").zeige(|l| {
            if l.is_empty() { return view! { <div class="zettel"><p>"Sobald du einen Lernzettel hast, findest du hier den Lernpfad und die Karten dazu."</p></div> }.into_any(); }
            l.chunk_by(|a, b| a.stand.fach == b.stand.fach).map(|fach| view! {
                <h2 class="fach">{fach[0].stand.fach.clone()}</h2>
                <div class="raster">{fach.iter().map(|s| view! { <a class="zettel" href=format!("#/lernen/{}", s.stand.id)>
                    <h3>{s.stand.titel.clone()}</h3>
                    {match &s.pfad {
                        _ if s.weg => view! { <p class="leise">"Gelöscht, weil du länger nicht gelernt hast. Antippen und neu erstellen."</p> }.into_any(),
                        Some(p) => view! { {balken(p.fortschritt)}<p class="leise">{heute_text(p)}{p.termin.then(|| format!(" · Arbeit {}", noch(p.tage).to_lowercase()))}</p> }.into_any(),
                        None => view! { <p class="leise">{if s.stand.fragen > 0 { "Quiz und Karten" } else { "Probearbeiten" }}</p> }.into_any(),
                    }}
                </a> }).collect_view()}</div>
            }).collect_view().into_any()
        })}
        {lade::<Vec<PfadKurz>>("/api/pfade").zeige(|mut l| { l.retain(|p| p.auto.is_none()); (!l.is_empty()).then(|| view! {
            <h2 class="fach">"Arbeiten über mehrere Zettel"</h2>
            <div class="raster">{l.into_iter().map(|p| view! { <a class="zettel" href=format!("#/pfad/{}", p.id)><h3>{p.titel.clone()}</h3>{balken(p.fortschritt)}<p class="leise">{format!("{} · {}", heute_text(&p), noch(p.tage))}</p></a> }).collect_view()}</div>
        }) })}
        <a class="knopf alt" href="#/neuer-pfad">"Arbeit über mehrere Zettel planen"</a>
    }
}

/// „Probearbeit 1“ und „2“; ältere heißen weiter, wie sie sind.
fn arbeiten_namen(l: &[ProbearbeitKurz]) -> Vec<String> {
    l.iter().enumerate().map(|(i, p)| {
        if p.alt { return format!("Frühere Probearbeit „{}“", p.titel); }
        let gleich = |x: &&ProbearbeitKurz| !x.alt && x.schwer == p.schwer;
        let name = if p.schwer { "Schwere Probearbeit" } else { "Probearbeit" };
        // Die Liste beginnt mit der neuesten.
        if l.iter().filter(gleich).count() > 1 { format!("{name} {}", l[i..].iter().filter(gleich).count()) } else { name.into() }
    }).collect()
}

#[component]
pub fn Eins(id: i64) -> impl IntoView {
    let admin = expect_context::<Wer>().0.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin));
    let g = lade::<LernStoff>(format!("/api/lernen/{id}"));
    let z = lade::<Zettel>(format!("/api/zettel/{id}"));
    let fehler = RwSignal::new(String::new());
    let neu = move |_| spawn_local(async move { match sende::<LernStoff>("POST", &format!("/api/lernen/{id}"), &()).await { Ok(s) => g.wert.set(Some(Ok(s))), Err(e) => fehler.set(e) } });
    let probe = move |pid: i64| spawn_local(async move {
        match sende::<Bearbeitung>("POST", &format!("/api/probearbeiten/{pid}/start"), &()).await { Ok(b) => gehe(&format!("/probe/{}", b.id)), Err(e) => fehler.set(e) }
    });
    let neue_arbeit = Callback::new(move |()| spawn_local(async move { match sende::<()>("POST", &format!("/api/zettel/{id}/probearbeit"), &()).await { Ok(()) => z.neu(), Err(e) => fehler.set(e) } }));
    // Solange die KI noch Probearbeiten schreibt, ab und zu nachsehen.
    Effect::new(move |_| if z.wert.with(|w| matches!(w, Some(Ok(z)) if z.in_arbeit > 0)) { set_timeout(move || z.neu(), std::time::Duration::from_secs(10)); });
    view! {
        {g.zeige(move |s| {
            let mit_karten = s.stand.fragen > 0;
            let bleibt = s.pfad.as_ref().map(|p| p.bleibt);
            view! {
                <p class="leise">{format!("{}, Klasse {}", s.stand.fach, s.klasse)}</p>
                <h1>{s.stand.titel.clone()}</h1>
                <p class="fehler" role="alert">{fehler}</p>
                {if s.weg { view! { <div class="zettel"><h2>"Lernpfad und Karten sind gelöscht"</h2>
                    <p>{format!("Du hast {BEHALTEN_TAGE} Tage nicht damit gelernt. Dein Lernzettel und deine Probearbeiten sind noch da.")}</p>
                    <button on:click=neu>"Neu erstellen"</button></div> }.into_any() } else { view! {
                    {s.pfad.clone().map(|p| view! { <div class="zettel"><h2>"Lernpfad"</h2>{balken(p.fortschritt)}
                        <p class="leise">{heute_text(&p)}{p.termin.then(|| format!(" · Arbeit {}", noch(p.tage).to_lowercase()))}" · "<span class="stern">"★"</span>{format!(" {} von {}", p.sterne, p.sterne_moeglich)}</p>
                        <a class="knopf" href=format!("#/pfad/{}", p.id)>{if p.fortschritt == 0 { "Lernpfad starten" } else { "Weiterlernen" }}</a></div> })}
                    {mit_karten.then(|| view! { <div class="zettel"><h2>"Karten und Quiz"</h2>{stand_balken(&s.stand)}
                        <p class="leise">{match s.stand.faellig { _ if s.stand.gewusst + s.stand.faellig == 0 => format!("{} neue Karten", s.stand.fragen), 0 => "Heute nichts zu wiederholen ✓".into(), 1 => "1 Karte wiederholen".into(), n => format!("{n} Karten wiederholen") }}</p>
                        <a class="knopf alt" href=format!("#/karten/{id}")>"Karteikarten"</a><a class="knopf alt" href=format!("#/quiz/{id}")>"Quiz starten"</a></div> })}
                }.into_any() }}
                {(!s.weg).then_some(bleibt).flatten().filter(|t| *t <= 3).map(|t| view! { <p class="leise">{if t == 0 { "Lernst du heute nicht weiter, löscht die App den Lernpfad und den Kartenstand.".to_string() } else { format!("Lernst du nicht weiter, löscht die App den Lernpfad und den Kartenstand in {t} {}.", if t == 1 { "Tag" } else { "Tagen" }) }}</p> })}
            }
        })}
        {z.zeige(move |z| {
            let namen = arbeiten_namen(&z.probearbeiten);
            let da = !z.probearbeiten.is_empty();
            let mut arbeiten: Vec<_> = z.probearbeiten.into_iter().zip(namen).collect();
            arbeiten.sort_by_key(|(p, _)| (p.alt, p.schwer, p.id));
            let arbeiten = arbeiten.into_iter().map(|(p, name)| {
                let pid = p.id;
                let offen = p.bearbeitungen.iter().any(|b| !b.abgegeben);
                view! {
                    <button class="alt" on:click=move |_| probe(pid)>{format!("{name}{}", if offen { " fortsetzen" } else { "" })}</button>
                    {p.bearbeitungen.into_iter().filter(|b| b.abgegeben).map(|b| view! { <a class="zeile" href=format!("#/probe/{}", b.id)><span>{format!("Abgegeben am {}", datum(b.am))}</span><span class="schild">{note_schild(b.note)}</span></a> }).collect_view()}
                }
            }).collect_view();
            view! {
                {(da || z.in_arbeit > 0 || admin).then(|| view! { <div class="zettel"><h2>"Probearbeiten"</h2>
                    {da.then(|| view! { <p class="leise">"Mit leichten und schweren Aufgaben. Schreib sie hier in der App, oder lade sie als PDF herunter und fülle sie mit der Hand aus."</p> })}
                    {arbeiten}
                    {(z.in_arbeit > 0).then(|| view! { <p class="leise" role="status">"Die KI schreibt noch …"</p> })}
                    {admin.then(|| view! { <Sicher text="Neue Probearbeit schreiben lassen" frage="Wirklich? Das verbraucht etwas von der KI-Menge." klasse="alt" tu=move |()| neue_arbeit.run(())/> })}
                </div> })}
                <button class="alt" on:click=move |_| crate::chat::beginne(Some(id), None, fehler)>"Frag die KI dazu"</button>
                {z.kurz.lesen.then(|| view! { <a class="knopf alt" href=format!("#/zettel/{id}")>"Zum Lernzettel"</a> })}
            }
        })}
    }
}
