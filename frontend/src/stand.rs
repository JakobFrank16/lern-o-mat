//! Was sitzt und was noch fehlt: der Fortschritt über Lernpfad, Quiz und Probearbeiten.
use crate::{gestaltung::{nach_faechern, wort}, glas::Symbol, netz::*};
use gemeinsam::*;
use leptos::prelude::*;

/// Ring, der sich bis zum Ergebnis füllt.
#[component]
pub fn Kreis(prozent: u8, #[prop(into)] unten: String) -> impl IntoView {
    let (voll, name) = (RwSignal::new(0u8), format!("{prozent} Prozent, {unten}"));
    set_timeout(move || { let _ = voll.try_set(prozent); }, std::time::Duration::from_millis(250));
    let r = 2.0 * std::f64::consts::PI * 52.0;
    view! { <div class="kreis" role="img" aria-label=name>
        <svg viewBox="0 0 120 120" aria-hidden="true"><circle cx="60" cy="60" r="52"/><circle class="voll" class:mittel=(50..80).contains(&prozent) class:wenig=prozent < 50 cx="60" cy="60" r="52" style=move || format!("stroke-dasharray:{r:.1};stroke-dashoffset:{:.1}", r * (1.0 - f64::from(voll.get()) / 100.0))/></svg>
        <div><b>{format!("{prozent} %")}</b><small>{unten}</small></div></div> }
}

pub fn lage_klasse(l: Lage) -> &'static str { match l { Lage::Ueben => "ueben", Lage::Unterwegs => "unterwegs", Lage::Neu => "neu", Lage::Sitzt => "sitzt" } }

/// Ein Thema mit Balken.
pub fn themen_zeile(t: &Themenstand) -> impl IntoView + use<> {
    let k = t.koennen.unwrap_or(0);
    let besser = t.frueher.zip(t.koennen).map(|(f, k)| i32::from(k) - i32::from(f)).filter(|d| d.abs() >= 5);
    view! { <div class=format!("themen-zeile {}", lage_klasse(t.lage))><div><span>{t.thema.clone()}</span><small>{if nach_faechern() && t.koennen.is_some() { format!("{k} %") } else { t.lage.name().to_string() }}</small></div>
        <span class="balken" role="img" aria-label=format!("{k} Prozent")><i style=format!("width:{k}%")></i></span>
        {besser.map(|d| view! { <p class="leise">{if d > 0 { format!("↑ {d} Prozentpunkte besser als zuvor") } else { format!("↓ {} Prozentpunkte schwächer als zuvor", -d) }}</p> })}</div> }
}

/// Punkte je Thema aus einem Quiz oder einer Arbeit.
pub fn themen_ergebnis(l: &[ThemaErgebnis]) -> impl IntoView + use<> {
    l.iter().map(|t| {
        let p = prozent(t.punkte, f64::from(t.moeglich));
        let lage = if sitzt(t.punkte, t.moeglich) { "sitzt" } else if p >= 50 { "unterwegs" } else { "ueben" };
        view! { <div class=format!("themen-zeile {lage}")><div><span>{t.thema.clone()}</span><small>{format!("{} von {} P.", punkte_text(t.punkte), t.moeglich)}</small></div><span class="balken" role="img" aria-label=format!("{p} Prozent")><i style=format!("width:{p}%")></i></span></div> }
    }).collect_view()
}

/// Vorschläge, was als Nächstes hilft: nachlesen, im Lernpfad wiederholen, dann ein Quiz dazu.
#[component]
pub fn Raete(rat: Vec<Rat>, #[prop(into)] titel: String, #[prop(optional)] im_pfad: bool) -> impl IntoView {
    (!rat.is_empty()).then(|| view! { <section class="raete"><h2>{titel}</h2>{rat.into_iter().map(|r| view! { <div class="rat"><strong>{r.thema}</strong><p class="leise">{r.grund}</p>
        <div class="rat-wege">
            {r.lesen.then(|| view! { <a class="knopf alt klein" href=format!("#/zettel/{}", r.zettel)>"Nachlesen"</a> })}
            {r.pfad.filter(|_| !im_pfad).map(|p| view! { <a class="knopf alt klein" href=format!("#/pfad/{p}")>"Im Lernpfad wiederholen"</a> })}
            <a class="knopf klein" href=format!("#/quiz/{}/{}", r.zettel, r.kapitel)>"Quiz dazu"</a>
        </div></div> }).collect_view()}</section> })
}

/// Die letzten Ergebnisse als kleine Säulen, das neueste rechts.
fn verlauf(l: &[Ergebnis]) -> impl IntoView + use<> {
    let saeulen: Vec<_> = l.iter().take(12).rev().map(|e| { let ziel = if e.probe { format!("#/probe/{}", e.id) } else { format!("#/quizrunde/{}", e.id) };
        view! { <a class="saeule" class:probe=e.probe href=ziel aria-label=format!("{} vom {}: {} Prozent", if e.probe { "Probearbeit" } else { "Quiz" }, datum(e.am), e.prozent)><i style=format!("height:{}%", e.prozent.max(4))></i></a> } }).collect();
    view! { <div class="zettel"><h2>"Deine Entwicklung"</h2>
        {(saeulen.len() > 1).then(|| view! { <div class="saeulen">{saeulen}</div><p class="leise saeulen-text"><span class="punkt-quiz">"Quiz"</span><span class="punkt-probe">"Probearbeit"</span></p> })}
        {l.iter().take(6).map(|e| view! { <a class="zeile" href=if e.probe { format!("#/probe/{}", e.id) } else { format!("#/quizrunde/{}", e.id) }>
            <span><strong>{e.titel.clone()}</strong><br/><span class="leise">{format!("{} vom {}", if e.probe { "Probearbeit" } else { "Quiz" }, datum(e.am))}</span></span>
            <span class="schild">{match &e.note { Some(n) => format!("{} % · Note {n}", e.prozent), None => format!("{} %", e.prozent) }}</span></a> }).collect_view()}</div> }
}

#[component]
pub fn Fortschritt() -> impl IntoView {
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    view! { <h1>{move || wort("seite-fortschritt")}</h1>
        {lade::<Lernstand>("/api/lernstand").zeige(move |s| {
            let geuebt = s.themen.iter().any(|t| t.zahl > 0);
            if !geuebt && s.verlauf.is_empty() { return view! { <div class="zettel"><h2>"Hier wächst dein Lernstand"</h2><p>"Mach ein Quiz oder schreib eine Probearbeit. Dann siehst du hier, was schon sitzt und was du noch üben solltest."</p><a class="knopf" href="#/quiz">"Quiz starten"</a></div> }.into_any(); }
            let zahl = |l: Lage| s.themen.iter().filter(|t| t.lage == l).count();
            let schwach: Vec<String> = s.arten.iter().filter(|a| a.koennen < 70).take(3).map(|a| format!("{} ({} %)", a.art.name(), a.koennen)).collect();
            let themen = StoredValue::new(s.themen.clone());
            view! {
                {if nach_faechern() { view! { <crate::faecher::Stand/> }.into_any() } else { view! { <div class="lage-zahlen">{[(Lage::Sitzt, "haken"), (Lage::Unterwegs, "kurve"), (Lage::Ueben, "kreislauf")].map(|(l, n)| view! { <div class=lage_klasse(l)><Symbol name=n/><b>{zahl(l)}</b><small>{match l { Lage::Sitzt => "Themen sitzen", Lage::Unterwegs => "sind fast da", _ => "noch üben" }}</small></div> })}</div> }.into_any() }}
                <Raete rat=s.rat.clone() titel="Das hilft dir jetzt"/>
                {(!s.verlauf.is_empty()).then(|| verlauf(&s.verlauf))}
                <div class="zettel"><h2>"Deine Themen"</h2>{move || zettel.wert.get().and_then(Result::ok).map(|z| z.into_iter().filter_map(|z| {
                    let da: Vec<Themenstand> = themen.with_value(|t| t.iter().filter(|t| t.zettel == z.id && t.zahl > 0).cloned().collect());
                    let offen = themen.with_value(|t| t.iter().filter(|t| t.zettel == z.id && t.zahl == 0).count());
                    (!da.is_empty()).then(|| view! { <details open><summary>{z.titel}</summary>{da.iter().map(themen_zeile).collect_view()}{(offen > 0).then(|| view! { <p class="leise">{if offen == 1 { "1 Thema hast du noch nicht geübt.".to_string() } else { format!("{offen} Themen hast du noch nicht geübt.") }}</p> })}</details> })
                }).collect_view())}</div>
                {(!s.arten.is_empty()).then(|| view! { <div class="zettel"><h2>"Aufgabenarten"</h2>
                    {(!schwach.is_empty()).then(|| view! { <p>{format!("Das fällt dir noch schwer: {}.", schwach.join(", "))}</p> })}
                    {s.arten.iter().map(|a| view! { <div class=format!("themen-zeile {}", lage_klasse(lage(Some(a.koennen), 9)))><div><span>{a.art.name()}</span><small>{format!("{} %", a.koennen)}</small></div><span class="balken" aria-hidden="true"><i style=format!("width:{}%", a.koennen)></i></span></div> }).collect_view()}</div> })}
            }.into_any()
        })}
        {lade::<Vec<PfadKurz>>("/api/pfade").zeige(|l| (!l.is_empty()).then(|| view! { <div class="zettel"><h2>"Lernpfade"</h2>{l.into_iter().map(|p| view! { <a class="zeile" href=format!("#/pfad/{}", p.id)>
            <span class="breit"><strong>{p.titel}</strong><span class="balken"><i style=format!("width:{}%", p.fortschritt)></i></span><span class="leise">{format!("{} % · ", p.fortschritt)}<span class="stern">"★"</span>{format!(" {} von {}", p.sterne, p.sterne_moeglich)}</span></span></a> }).collect_view()}</div> }))}
        <a class="zettel weiter-karte" href="#/fehler"><Symbol name="kreislauf"/><span><strong>"Fehlerheft"</strong><small>"Übe, was noch nicht gestimmt hat"</small></span><Symbol name="vor"/></a>
        <crate::heute::Geschrieben/>
        <p class="leise">"Das siehst nur du."</p>
    }
}
