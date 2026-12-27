//! Bereich „Lernen“ mit seinen drei Wegen: Lernpfad zum Aufbauen, Quiz zum Prüfen, Probearbeit für den Ernstfall.
use crate::{arbeiten::Karte, gestaltung::{gestalt, wort}, glas::Symbol, netz::*, pfad::noch, stand::themen_zeile};
use gemeinsam::*;
use leptos::prelude::*;

fn balken(prozent: u8) -> impl IntoView { view! { <div class="balken" role="img" aria-label=format!("{prozent} Prozent geschafft")><i style=format!("width:{prozent}%")></i></div> } }

fn heute_text(p: &PfadKurz) -> String {
    match p.heute_offen { _ if p.termin && p.tage <= 0 => format!("{} % geschafft", p.fortschritt), 0 => "Für heute alles erledigt ✓".into(), 1 => "Heute noch 1 Schritt".into(), n => format!("Heute noch {n} Schritte") }
}

/// Nach Fach geordnet, je Lernzettel eine Karte: So bleibt alles zusammen, was zusammengehört.
#[component]
pub fn Uebersicht() -> impl IntoView {
    view! { <h1>{move || wort("seite-lernen")}</h1>
        <crate::heute::Karte/>
        <div class="wege">
            <a class="weg-kachel f-blau" href="#/quiz"><span class="kachel-bild"><Symbol name="quiz"/></span><strong>"Quiz"</strong><small>"Teste, was du schon kannst"</small></a>
            <a class="weg-kachel f-orange" href="#/arbeiten"><span class="kachel-bild"><Symbol name="aufgaben"/></span><strong>"Probearbeit"</strong><small>"Üben wie in der Prüfung"</small></a>
            <a class="weg-kachel f-gruen" href="#/vokabeln"><span class="kachel-bild"><Symbol name="sprechen"/></span><strong>"Vokabeln"</strong><small>"In beide Richtungen"</small></a>
            <a class="weg-kachel f-violett" href="#/rechnen"><span class="kachel-bild"><Symbol name="rechnen"/></span><strong>"Rechnen"</strong><small>"Schritt für Schritt"</small></a>
            <a class="weg-kachel f-rosa" href="#/schreiben"><span class="kachel-bild"><Symbol name="stift"/></span><strong>"Schreiben"</strong><small>"Aufsätze und Quellen"</small></a>
            <a class="weg-kachel f-tuerkis" href="#/diagramme"><span class="kachel-bild"><Symbol name="fortschritt"/></span><strong>"Diagramme"</strong><small>"Ablesen und auswerten"</small></a>
        </div>
        {lade::<Vec<PfadKurz>>("/api/pfade").zeige(|l| { (!l.is_empty()).then(|| view! {
            <h2 class="fach">"Deine Lernpläne"</h2>
            <div class="raster">{l.into_iter().map(|p| view! { <a class="zettel" href=format!("#/pfad/{}", p.id)><h3>{p.titel.clone()}</h3>{balken(p.fortschritt)}<p class="leise">{format!("{} von {} Einheiten · {}{}", p.einheiten_fertig, p.einheiten, heute_text(&p), if p.termin { format!(" · {}", noch(p.tage)) } else { String::new() })}</p></a> }).collect_view()}</div>
        }) })}
        {lade::<Vec<LernStoff>>("/api/lernen").zeige(|l| {
            if l.is_empty() { return view! { <div class="zettel"><p>"Sobald du einen Lernzettel hast, findest du ihn hier. Tippe ihn an, um zu üben oder dir einen Lernpfad zu planen."</p></div> }.into_any(); }
            view! { <h2 class="abschnitt-titel">"Deine Lernzettel"</h2>{l.chunk_by(|a, b| a.stand.fach == b.stand.fach).map(|fach| view! {
                <h3 class="fach">{fach[0].stand.fach.clone()}</h3>
                <div class="raster">{fach.iter().map(|s| view! { <a class="zettel" href=format!("#/lernen/{}", s.stand.id)>
                    <h3>{s.stand.titel.clone()}</h3>
                    {match &s.pfad {
                        Some(p) => view! { {balken(p.fortschritt)}<p class="leise">{heute_text(p)}{p.termin.then(|| format!(" · {}", noch(p.tage)))}</p> }.into_any(),
                        None => view! { <p class="leise">{match (s.planbar, s.stand.fragen > 0) { (true, _) => "Noch kein Lernpfad", (_, true) => "Quiz", _ => "Probearbeit" }}</p> }.into_any(),
                    }}
                </a> }).collect_view()}</div>
            }).collect_view()} }.into_any()
        })}
    }
}

/// „Probearbeit 1“ und „2“; ältere heißen weiter, wie sie sind.
fn arbeiten_namen(l: &[ProbearbeitKurz]) -> Vec<String> {
    l.iter().enumerate().map(|(i, p)| {
        if p.alt { return format!("Frühere Probearbeit „{}“", p.titel); }
        let gleich = |x: &&ProbearbeitKurz| !x.alt && x.schwer == p.schwer && x.eigen == p.eigen;
        let name = if p.eigen { "Deine Probearbeit" } else if p.schwer { "Schwere Probearbeit" } else { "Probearbeit" };
        // Die Liste beginnt mit der neuesten.
        if l.iter().filter(gleich).count() > 1 { format!("{name} {}", l[i..].iter().filter(gleich).count()) } else { name.into() }
    }).collect()
}

#[component]
pub fn Eins(id: i64) -> impl IntoView {
    let g = lade::<LernStoff>(format!("/api/lernen/{id}"));
    let z = lade::<Zettel>(format!("/api/zettel/{id}"));
    let fehler = RwSignal::new(String::new());
    let lernstand = lade::<Lernstand>(format!("/api/lernstand/{id}"));
    // Solange die KI noch Probearbeiten schreibt, ab und zu nachsehen.
    Effect::new(move |_| if z.wert.with(|w| matches!(w, Some(Ok(z)) if z.in_arbeit > 0)) { set_timeout(move || z.neu(), std::time::Duration::from_secs(10)); });
    let pfad_block = move |s: LernStoff| match s.pfad { None => s.planbar.then(|| view! { <div class="zettel"><h2>{wort("pfad")}</h2>
        <p class="leise">"Plane dir selbst einen Weg durch diesen Lernzettel: Prüfung, Themen und Tempo bestimmst du."</p>
        <a class="knopf" href=format!("#/neuer-pfad/{id}")>"Lernpfad erstellen"</a></div> }.into_any()), Some(p) => Some(view! { <div class="zettel"><h2>{wort("pfad")}</h2>{balken(p.fortschritt)}
        <p class="leise">{format!("{} von {} Einheiten · {}", p.einheiten_fertig, p.einheiten, heute_text(&p))}{p.termin.then(|| format!(" · {}", noch(p.tage)))}" · "<span class="stern">"★"</span>{format!(" {} von {}", p.sterne, p.sterne_moeglich)}</p>
        <a class="knopf" href=format!("#/pfad/{}", p.id)>{if p.fortschritt == 0 { wort("pfad-start") } else { "Weiterlernen".into() }}</a></div> }.into_any()) };
    let quiz_block = move |s: LernStoff| (s.stand.fragen > 0).then(|| view! { <div class="zettel"><h2>{wort("karten")}</h2>
        {move || lernstand.wert.with(|l| l.as_ref().and_then(|l| l.as_ref().ok()).map(|l| {
            let geuebt = l.themen.iter().any(|t| t.zahl > 0);
            view! { {if geuebt { l.themen.iter().map(themen_zeile).collect_view().into_any() } else { view! { <p class="leise">"Prüfe dein Wissen mit gemischten Aufgaben. Danach siehst du hier, welche Themen schon sitzen."</p> }.into_any() }}
                {l.verlauf.iter().filter(|e| !e.probe).take(3).map(|e| view! { <a class="zeile" href=format!("#/quizrunde/{}", e.id)><span>{format!("Quiz vom {}", datum(e.am))}</span><span class="schild">{format!("{} %", e.prozent)}</span></a> }).collect_view()} }
        }))}
        <a class="knopf" href=format!("#/quiz/{id}")>{wort("quiz")}</a></div> });
    let proben_block = move |z: Zettel| {
        let namen = arbeiten_namen(&z.probearbeiten);
        let (da, lesen) = (!z.probearbeiten.is_empty(), z.kurz.lesen);
        let mut arbeiten: Vec<_> = z.probearbeiten.into_iter().zip(namen).collect();
        arbeiten.sort_by_key(|(p, _)| (p.alt, p.eigen, p.schwer, p.id));
        (da || z.in_arbeit > 0 || lesen).then(|| view! { <div class="zettel"><h2>{wort("proben")}</h2>
            <p class="leise">"Wie in der Schule, mit Zeit, Punkten und Note. Schreib hier in der App oder mit der Hand auf Papier."</p>
            {arbeiten.into_iter().map(|(p, name)| view! { <Karte p name fehler/> }).collect_view()}
            {(z.in_arbeit > 0).then(|| view! { <p class="leise" role="status">"Die KI schreibt noch Aufgaben …"</p> })}
            {lesen.then(|| view! { <a class="knopf alt" href=format!("#/neue-arbeit/{id}")>"Neue Probearbeit zusammenstellen"</a> })}
        </div> })
    };
    // Laden und Fehler meldet der Kopf, die Blöcke erscheinen, sobald ihr Teil da ist.
    let s_da = move || g.wert.get().and_then(Result::ok);
    let reihe = Memo::new(move |_| gestalt().with(|g| g.lernseite.clone()));
    view! {
        {g.zeige(move |s| view! {
            <p class="leise">{format!("{}, Klasse {}", s.stand.fach, s.klasse)}</p>
            <h1>{s.stand.titel.clone()}</h1>
            <p class="fehler" role="alert">{fehler}</p>
            {s.weg.then(|| view! { <div class="zettel"><h2>"Dein Lernstand ist gelöscht"</h2>
                <p>{format!("Du hast {BEHALTEN_TAGE} Tage nicht damit gelernt und fängst bei null an. Dein Lernzettel und deine Probearbeiten sind noch da.")}</p></div> })}
        })}
        {move || reihe.get().into_iter().map(|t| match t {
            LernTeil::Pfad => (move || s_da().and_then(pfad_block)).into_any(),
            LernTeil::Karten => (move || s_da().and_then(quiz_block)).into_any(),
            LernTeil::Proben => z.zeige(proben_block).into_any(),
            LernTeil::Ki => view! { <button class="alt ki-dazu" on:click=move |_| crate::chat::beginne(Some(id), None, fehler)>{move || wort("ki-dazu")}</button> }.into_any(),
        }).collect_view()}
        {move || z.wert.with(|w| w.as_ref().and_then(|w| w.as_ref().ok()).map(|z| crate::training::Dazu(crate::training::DazuProps { z: z.kurz.clone() })))}
        {move || z.wert.with(|w| matches!(w, Some(Ok(z)) if z.kurz.lesen)).then(|| view! { <a class="knopf alt" href=format!("#/zettel/{id}")>"Zum Lernzettel"</a> })}
        {move || s_da().and_then(|s| s.pfad).map(|p| p.bleibt).filter(|t| *t <= 3).map(|t| view! { <p class="leise">{if t == 0 { "Lernst du heute nicht weiter, löscht die App den Lernpfad mit seinem Kartenstand.".to_string() } else { format!("Lernst du nicht weiter, löscht die App den Lernpfad mit seinem Kartenstand in {t} {}.", if t == 1 { "Tag" } else { "Tagen" }) }}</p> })}
    }
}
