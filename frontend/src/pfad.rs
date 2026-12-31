//! Der Weg durch einen Lernpfad: Stationen, ihre Einzelheiten und die Belohnung danach. Das Lernen selbst steht in `durchgang`.
use crate::{abfrage::Konfetti, durchgang::Durchgang_, figur::{Figur, Spricht}, glas::{Symbol, tick}, konto::Sicher, netz::*, plan::{Kalender, farbe, minuten_text}, stand::Raete};
use chrono::NaiveDate;
use gemeinsam::lernpfad::StationsArt;
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::HashMap;

fn sterne(n: u8) -> impl IntoView {
    view! { <span class="sterne" role="img" aria-label=format!("{n} von 3 Sternen")>{(1..=3).map(|i| view! { <i class:voll=i <= n>"★"</i> }).collect_view()}</span> }
}

pub fn noch(tage: i64) -> String {
    match tage { 0 => "Die Arbeit ist heute. Viel Erfolg!".into(), 1 => "Morgen ist die Arbeit".into(), t if t > 1 => format!("Noch {t} Tage"), _ => "Die Arbeit ist vorbei".into() }
}

/// Symbol, Beschreibung und was nach dem Schaffen da steht.
struct Art { symbol: &'static str, text: &'static str, geschafft: &'static str }
fn art(a: StationsArt) -> Art {
    let (symbol, text, geschafft) = match a {
        StationsArt::Heute => ("kreislauf", "Ein paar Fragen zu dem, was du schon gelernt hast. So bleibt es im Kopf. Danach geht es mit Neuem weiter.", "Aufgefrischt!"),
        StationsArt::Lernen => ("lernen", "Du bekommst alles Schritt für Schritt erklärt und übst es gleich. Was nicht klappt, kommt am Ende noch einmal.", "Einheit geschafft!"),
        StationsArt::Pruefen => ("pruefen", "Fragen quer durch alles, was du bisher gelernt hast. So siehst du, ob es sitzt.", "Du bist bereit!"),
        StationsArt::Aufgaben => ("pokal", "Löse Aufgaben wie in der echten Arbeit, mit leichten und schweren. Danach siehst du die Lösungen und eine Note.", "Abgegeben!"),
    };
    Art { symbol, text, geschafft }
}

/// Eine Station, eindeutig im Pfad.
type Ort = (u32, StationsArt);
fn name(s: &Station) -> &'static str { s.name() }
/// Was als Nächstes kommt: beim Lernen das Thema, sonst die Station.
fn worum(e: &PfadEinheit, s: &Station) -> String { if s.art == StationsArt::Lernen { e.titel.clone() } else { name(s).into() } }
/// Angefangen, aber noch nicht fertig: wie viel schon dran war, in Prozent.
fn begonnen(s: &Station) -> Option<u32> { (s.teile > 0 && s.stand != StationsStand::Geschafft).then(|| 100 * s.erledigt / s.teile.max(1)) }
fn ort(s: &Station) -> Ort { (s.einheit, s.art) }
fn alle(p: &Pfad) -> impl Iterator<Item = (usize, &PfadEinheit, &Station)> { p.einheiten.iter().enumerate().flat_map(|(i, e)| e.stationen.iter().map(move |s| (i, e, s))) }
fn suche(p: &Pfad, o: Ort) -> Option<(usize, PfadEinheit, Station)> { alle(p).find(|x| ort(x.2) == o).map(|(i, e, s)| (i, e.clone(), s.clone())) }
fn dran(p: &Pfad) -> Option<(usize, PfadEinheit, Station)> { alle(p).find(|x| x.2.stand == StationsStand::Dran).map(|(i, e, s)| (i, e.clone(), s.clone())) }
fn einheit_name(stelle: usize, e: &PfadEinheit) -> String { if e.nr == 0 { "Ziel".into() } else { format!("Lerneinheit {}", stelle + 1) } }
fn farbe_von(stelle: usize, e: &PfadEinheit) -> &'static str { if e.nr == 0 { "f-gold" } else { farbe(stelle) } }

/// Was gerade zu sehen ist: der Weg, eine Station oder die Belohnung danach.
#[derive(Clone, PartialEq)]
enum Ansicht {
    Weg,
    Lernen(Ort),
    Ziel { wo: Ort, beute: Abschluss, vorher: u8, einheit: bool, meilenstein: Option<&'static str> },
}

/// Was die Ansichten miteinander teilen.
#[derive(Clone, Copy)]
pub struct Lauf { pub id: i64, g: Geladen<Pfad>, pub inhalte: RwSignal<HashMap<i64, Zettel>>, ansicht: RwSignal<Ansicht>, pub fehler: RwSignal<String>, frisch: RwSignal<Option<Ort>>, /// Der Weg steht auf der Seite eines Fachs, die den Kopf schon zeigt.
    im_fach: bool }

impl Lauf {
    fn zeige(self, a: Ansicht) { self.fehler.set(String::new()); self.ansicht.set(a); window().scroll_to_with_x_and_y(0.0, 0.0); }
    fn starte(self, o: Ort) {
        if o.1 == StationsArt::Aufgaben {
            let Self { id, fehler, .. } = self;
            spawn_local(async move { match sende::<Bearbeitung>("POST", &format!("/api/pfade/{id}/probe"), &()).await { Ok(b) => gehe(&format!("/probe/{}", b.id)), Err(e) => fehler.set(e) } });
            return;
        }
        // Vom Weg in eine Station: „Zurück“ führt wieder zum Weg.
        if self.ansicht.with_untracked(|a| *a == Ansicht::Weg) { merke_schritt(1); }
        self.zeige(Ansicht::Lernen(o));
    }
    pub fn zum_weg(self) { zurueck_um(-1); }
    pub fn bereit(self) -> bool { self.g.wert.with(|w| matches!(w, Some(Ok(p)) if self.inhalte.with(|i| p.zettel.iter().all(|z| i.contains_key(&z.id))))) }

    /// Schließt einen Durchgang ab und zeigt, was sich dadurch geändert hat.
    pub fn melde(self, ort: StationsOrt) {
        let Self { id, g, fehler, .. } = self;
        spawn_local(async move {
            let r = async {
                let beute = sende::<Abschluss>("POST", &format!("/api/pfade/{id}/station"), &ort).await?;
                Ok::<_, String>((beute, hole::<Pfad>(&format!("/api/pfade/{id}")).await?))
            }.await;
            // Wer inzwischen zurück auf dem Weg ist, bleibt dort.
            if self.ansicht.try_with_untracked(|a| matches!(a, Ansicht::Lernen(_))) != Some(true) { return; }
            let (beute, neu) = match r { Ok(x) => x, Err(e) => { self.zeige(Ansicht::Weg); fehler.set(e); return } };
            let Some(Some(Ok(alt))) = g.wert.try_get_untracked() else { return };
            let _ = g.wert.try_set(Some(Ok(neu.clone())));
            crate::faecher::auffrischen();
            let einheit = neu.kurz.einheiten_fertig > alt.kurz.einheiten_fertig;
            let meilenstein = lernpfad::meilensteine(neu.kurz.einheiten).into_iter().rev().find(|m| m.0 > alt.kurz.einheiten_fertig && m.0 <= neu.kurz.einheiten_fertig).map(|m| m.1);
            let wo = (ort.einheit, ort.art);
            if beute.sterne > 0 { self.frisch.set(Some(wo)); tick(); }
            self.zeige(Ansicht::Ziel { wo, beute, vorher: alt.kurz.fortschritt, einheit, meilenstein });
        });
    }
}

#[component]
pub fn Seite(id: i64, #[prop(optional)] im_fach: bool) -> impl IntoView {
    let g = lade::<Pfad>(format!("/api/pfade/{id}"));
    let l = Lauf { id, g, inhalte: RwSignal::new(HashMap::new()), ansicht: RwSignal::new(Ansicht::Weg), fehler: RwSignal::new(String::new()), frisch: RwSignal::new(None), im_fach };
    let auf = RwSignal::new(None::<Ort>);
    bei_zurueck(move |_| if l.ansicht.with_untracked(|a| *a != Ansicht::Weg) { l.zeige(Ansicht::Weg); g.neu(); });
    Effect::new(move |_| {
        let Some(Some(Ok(p))) = g.wert.try_get() else { return };
        spawn_local(async move {
            for z in p.zettel.iter().map(|z| z.id) {
                if l.inhalte.try_with_untracked(|i| i.contains_key(&z)) != Some(false) { continue; }
                match hole::<Zettel>(&format!("/api/zettel/{z}")).await { Ok(x) => { let _ = l.inhalte.try_update(|i| i.insert(z, x)); } Err(e) => { let _ = l.fehler.try_set(e); } }
            }
        });
    });
    // Erst wenn der Pfad da ist; danach wechseln nur noch die Ansichten.
    let da = Memo::new(move |_| g.wert.with(|w| matches!(w, Some(Ok(_)))));
    move || if !da.get() { g.zeige(|_| ()).into_any() } else {
        let p = move || g.wert.get_untracked().and_then(Result::ok);
        match l.ansicht.get() {
            Ansicht::Weg => view! { <Weg l auf/><Blatt l auf/> }.into_any(),
            Ansicht::Lernen(o) => match p().and_then(|p| suche(&p, o)) {
                Some((i, e, s)) => view! { <Durchgang_ l ort=StationsOrt { einheit: s.einheit, art: s.art } kopf=format!("{} · {}", einheit_name(i, &e), name(&s))/> }.into_any(),
                None => view! { <div class="zettel"><p>"Diese Station gibt es nicht mehr."</p><button on:click=move |_| l.zum_weg()>"Zum Lernpfad"</button></div> }.into_any(),
            },
            Ansicht::Ziel { wo, beute, vorher, einheit, meilenstein } => view! { <Ziel l wo beute vorher einheit meilenstein/> }.into_any(),
        }
    }
}

// ── Am Ziel ───────────────────────────────────────────────────────────────

/// Was der Durchgang gebracht hat: XP, Punkte und Zeit.
fn beute_zeigen(b: Abschluss) -> impl IntoView {
    view! { <dl class="dg-beute">
        <div class="dg-xp"><dt>"XP"</dt><dd><Symbol name="blitz"/>{format!("+{}", b.xp)}</dd></div>
        <div class="dg-punkte"><dt>"Punkte"</dt><dd><Symbol name="ziel"/>{format!("{} %", b.punkte)}</dd></div>
        <div class="dg-zeit"><dt>"Zeit"</dt><dd><Symbol name="uhr"/>{format!("{}:{:02}", b.sekunden / 60, b.sekunden % 60)}</dd></div>
    </dl> }
}

#[component]
fn Ziel(l: Lauf, wo: Ort, beute: Abschluss, vorher: u8, einheit: bool, meilenstein: Option<&'static str>) -> impl IntoView {
    let Some(Some(Ok(p))) = l.g.wert.try_get_untracked() else { return ().into_any() };
    if beute.sterne == 0 { return view! { <div class="lernraum assistent durchgang">
        <div class="assistent-mitte ergebnis">
            <Figur pose="winkt"/>
            <h1>"Du warst dabei!"</h1>
            <p>{if beute.fehler == 1 { "Ein Fehler wartet noch auf dich.".to_string() } else { format!("{} Fehler warten noch auf dich.", beute.fehler) }}
                {if suche(&p, wo).is_some_and(|x| x.2.stand == StationsStand::Geschafft) { " Geschafft bleibt die Station trotzdem." } else { " Erst wenn alles stimmt, ist die Station geschafft und es geht weiter." }}</p>
            {beute_zeigen(beute)}
        </div>
        <div class="assistent-fuss dg-fuss">
            <button type="button" class="dg-knopf" on:click=move |_| l.zeige(Ansicht::Lernen(wo))>"Fehler verbessern"</button>
            <button type="button" class="dg-knopf blass" on:click=move |_| l.zum_weg()>"Zum Lernpfad"</button>
        </div></div> }.into_any(); }
    let (k, naechste) = (p.kurz.clone(), dran(&p));
    let stelle = p.einheiten.iter().position(|e| e.nr == wo.0).unwrap_or(0);
    let f = p.einheiten.get(stelle).map_or("f-blau", |e| farbe_von(stelle, e));
    // Der Balken wächst vom alten auf den neuen Stand.
    let breite = RwSignal::new(vorher);
    set_timeout(move || { let _ = breite.try_set(k.fortschritt); }, std::time::Duration::from_millis(700));
    let mit_sternen = wo.1.mit_sternen();
    let fest = einheit || meilenstein.is_some() || beute.punkte == 100;
    // Morgen Geplantes darf man vorziehen, aber niemand muss.
    let heute_noch = k.heute_offen > 0;
    view! { <div class=format!("lernraum assistent durchgang {f}")><div class="assistent-mitte ergebnis">
        {fest.then(|| view! { <Konfetti/> })}
        <Figur pose="jubelt"/>
        <h1>{if einheit { "Einheit geschafft!" } else { art(wo.1).geschafft }}</h1>
        <p>{match beute.punkte { 100 => "Alles auf Anhieb richtig. Stark!", 80.. => "Fast alles auf Anhieb richtig. Sehr gut!", 50.. => "Du lernst richtig! Jede Runde macht dich besser.", _ => "Du hast alle Fehler verbessert. Genau so lernt man!" }}</p>
        {mit_sternen.then(|| view! { <div class="gross">{sterne(beute.sterne)}</div> })}
        {beute_zeigen(beute)}
        {meilenstein.map(|m| view! { <p class="medaille"><Symbol name="pokal"/><strong>{m}</strong></p> })}
        <div class="ergebnis-stand">
            <div class="balken" role="progressbar" aria-label="Fortschritt" aria-valuemin="0" aria-valuemax="100" aria-valuenow=k.fortschritt><i style=move || format!("width:{}%", breite.get())></i></div>
            <p>{format!("{} von {} Einheiten geschafft · {} %", k.einheiten_fertig, k.einheiten, k.fortschritt)}</p>
        </div>
        {if naechste.is_none() { Some("Du bist durch den ganzen Stoff durch.") } else if !heute_noch { Some("Für heute hast du alles geschafft. Du kannst weitermachen, wenn du magst.") } else { None }.map(|t| view! { <p>{t}</p> })}
        </div>
        <div class="assistent-fuss dg-fuss">
            {naechste.map(|(_, _, s)| { let o = ort(&s); view! { <button type="button" class=if heute_noch { "dg-knopf" } else { "dg-knopf blass danach" } on:click=move |_| l.starte(o)>{format!("Weiter: {}", if s.art == StationsArt::Lernen { "nächste Einheit" } else { name(&s) })}</button> } })}
            <button type="button" class=if heute_noch { "dg-knopf blass" } else { "dg-knopf" } on:click=move |_| l.zum_weg()>"Zum Lernpfad"</button>
        </div>
    </div> }.into_any()
}

// ── Der Weg ───────────────────────────────────────────────────────────────

/// Höhe eines Schilds und einer Station auf dem Weg, in Pixeln.
const SCHILD: i32 = 124;
const HALT: i32 = 138;

/// Wie weit links die n-te Station steht, in Prozent: Der Weg schwingt erst nach rechts, dann nach links.
fn lage(n: usize) -> i32 { [62, 73, 62, 38, 27, 38][n % 6] }

/// Eine weiche Linie durch diese Punkte.
fn kurve(p: &[(i32, i32)]) -> String {
    let mut d = p.first().map(|p| format!("M{} {}", p.0, p.1)).unwrap_or_default();
    for w in p.windows(2) { let m = (w[0].1 + w[1].1) / 2; d += &format!(" C{} {m} {} {m} {} {}", w[0].0, w[1].0, w[1].0, w[1].1); }
    d
}

fn hin(o: Ort) { if let Some(e) = document().get_element_by_id(&halt_id(o)) {
    let w = web_sys::ScrollIntoViewOptions::new();
    w.set_block(web_sys::ScrollLogicalPosition::Center);
    let ruhig = window().match_media("(prefers-reduced-motion:reduce)").ok().flatten().is_some_and(|m| m.matches());
    w.set_behavior(if ruhig { web_sys::ScrollBehavior::Instant } else { web_sys::ScrollBehavior::Smooth });
    e.scroll_into_view_with_scroll_into_view_options(&w);
} }
fn halt_id(o: Ort) -> String { format!("halt-{}-{}", o.0, o.1.kuerzel()) }

#[component]
fn Weg(l: Lauf, auf: RwSignal<Option<Ort>>) -> impl IntoView {
    let frisch = l.frisch.get_untracked();
    let alles = RwSignal::new(false);
    // Zur aktuellen Station rollen, sobald sie gezeichnet ist. Am Anfang des Wegs bleibt der Kopf zu sehen.
    set_timeout(move || {
        l.frisch.set(None);
        if let Some(Some(Ok(p))) = l.g.wert.try_get_untracked() && let Some((_, _, s)) = dran(&p) && p.kurz.fortschritt > 0 && !l.im_fach { hin(ort(&s)); }
    }, std::time::Duration::from_millis(350));
    move || {
        let Some(Ok(p)) = l.g.wert.get() else { return ().into_any() };
        let k = p.kurz.clone();
        if p.einheiten.is_empty() { return view! { <div class="lernraum pfadseite"><div class="schritt"><Spricht pose="ruht"><h1>{k.titel.clone()}</h1><p>"Die Lernzettel zu diesem Lernpfad sind gerade nicht freigegeben. Dein Lernstand bleibt gespeichert."</p></Spricht><Loeschen l/></div></div> }.into_any(); }
        let jetzt = dran(&p);
        let ziel = match &jetzt { Some((_, e, s)) if k.heute_offen > 0 || s.art == StationsArt::Heute => format!("Als Nächstes: {}", worum(e, s)), Some((_, e, _)) if e.nr != 0 => format!("Für heute fertig ✓ Weiter geht es {}", e.tag.map_or("morgen".into(), |t| tag_name(if t > heute() { t } else { heute() }).to_lowercase())), Some((_, _, s)) => format!("Als Nächstes: {}", name(s)), None => "Alles geschafft!".into() };

        // Punkte des Bands und Lage der Stationen in einem Durchgang.
        // Im Fach beginnt der Weg eine Einheit vor der aktuellen, damit sie gleich zu sehen ist.
        let ab = if l.im_fach && !alles.get() { jetzt.as_ref().map_or(0, |j| j.0.saturating_sub(1)) } else { 0 };
        let (mut y, mut nr) = (0, p.einheiten.iter().take(ab).map(|e| e.stationen.len()).sum::<usize>());
        let mut punkte = vec![(50, 0)];
        let mut bis = 0;
        let mut teile = vec![];
        for (i, e) in p.einheiten.iter().enumerate().skip(ab) {
            punkte.push((50, y + SCHILD / 2));
            teile.push(schild(i, e).into_any());
            y += SCHILD;
            for s in &e.stationen {
                let x = if s.art == StationsArt::Aufgaben { 50 } else { lage(nr) };
                nr += 1;
                punkte.push((x, y + HALT / 2));
                if s.stand == StationsStand::Geschafft || s.stand == StationsStand::Dran { bis = punkte.len(); }
                teile.push(halt(e, s, farbe_von(i, e), x, auf, frisch == Some(ort(s))).into_any());
                y += HALT;
            }
        }
        punkte.push((50, y + 30));
        let band = kurve(&punkte);
        let gegangen = kurve(&punkte[..bis.max(1)]);
        let r = 2.0 * std::f64::consts::PI * 20.0;
        let wann = if k.termin { format!("{} · {} · Ziel: Note {}", noch(k.tage), tag_text(k.datum), k.ziel) } else { format!("Ohne festes Datum · Ziel: Note {}", k.ziel) };
        let (oben, unterzeile) = if l.im_fach { (k.titel.clone(), wann.clone()) } else { (format!("{} von {} Einheiten geschafft", k.einheiten_fertig, k.einheiten), ziel) };
        // Startet gleich, was dran ist: am PC oben, am Handy in einer Leiste unten.
        let los = move |s: &Station, text: String| { let o = ort(s); view! { <button type="button" class="haupt" disabled=move || o.1 != StationsArt::Aufgaben && !l.bereit() on:click=move |_| l.starte(o)>{text}</button> } };
        view! { <div class="lernraum pfadseite" class:im-fach=l.im_fach>
            {(!l.im_fach).then(|| view! { <header class="pfad-kopf"><h1>{k.titel.clone()}</h1><p>{wann}</p></header> })}
            <div class="pfad-stand glas">
                <svg class="ring" viewBox="0 0 48 48" role="img" aria-label=format!("{} Prozent geschafft", k.fortschritt)><circle cx="24" cy="24" r="20"/><circle class="voll" cx="24" cy="24" r="20" style=format!("stroke-dasharray:{r:.1};stroke-dashoffset:{:.1}", r * (1.0 - f64::from(k.fortschritt) / 100.0))/><text x="24" y="28.5">{format!("{}%", k.fortschritt)}</text></svg>
                <div><strong>{oben}</strong><span>{unterzeile}</span></div>
                {jetzt.as_ref().filter(|_| l.im_fach).map(|(_, _, s)| los(s, "Weiter".into()))}
                {jetzt.as_ref().filter(|_| !l.im_fach).map(|(_, _, s)| { let o = ort(s); view! { <button type="button" class="rund" aria-label="Zur aktuellen Station" on:click=move |_| hin(o)><Symbol name="vor"/></button> } })}
            </div>
            <p class="fehler" role="alert">{l.fehler}</p>
            <Neues l p=p.clone()/>
            {(!l.im_fach).then(|| view! { <Raete rat=p.rat.clone() titel="Das wiederholst du am besten" im_pfad=true/> })}
            {(ab > 0).then(|| view! { <button type="button" class="alt klein frueher" on:click=move |_| alles.set(true)>{if ab == 1 { "Eine frühere Einheit zeigen".to_string() } else { format!("{ab} frühere Einheiten zeigen") }}</button> })}
            <ol class="strecke" style=format!("height:{}px", y + 30)>
                <svg class="band" aria-hidden="true" viewBox=format!("0 0 100 {}", y + 30) preserveAspectRatio="none"><path class="rand" d=band.clone() vector-effect="non-scaling-stroke"/><path d=band vector-effect="non-scaling-stroke"/><path class="spur" d=gegangen vector-effect="non-scaling-stroke"/></svg>
                {teile}
            </ol>
            <Medaillen k=k.clone()/>
            {l.im_fach.then(|| view! { <Raete rat=p.rat.clone() titel="Das wiederholst du am besten" im_pfad=true/> })}
            {jetzt.as_ref().filter(|_| l.im_fach).map(|(_, e, s)| view! { <div class="fussleiste glas">{los(s, format!("Weiter: {}", worum(e, s)))}</div> })}
            <Plan l p/>
        </div> }.into_any()
    }
}

/// Farbiges Schild am Anfang einer Einheit.
fn schild(i: usize, e: &PfadEinheit) -> impl IntoView + use<> {
    let wann = match (e.nr, e.fertig, e.tag) { (0, true, _) => "Geschafft ✓".into(), (0, ..) => "Zeig, was du kannst".into(), (_, true, _) => "Geschafft ✓".into(), (.., Some(t)) => tag_name(t), _ => String::new() };
    view! { <li class=format!("weg-schild {}", farbe_von(i, e)) class:fertig=e.fertig style=format!("height:{SCHILD}px")><h2><small>{format!("{} · {wann}", einheit_name(i, e))}</small>{if e.nr == 0 { "Auf ins Ziel".to_string() } else { e.titel.clone() }}</h2></li> }
}

fn halt(e: &PfadEinheit, s: &Station, farbe: &'static str, x: i32, auf: RwSignal<Option<Ort>>, frisch: bool) -> impl IntoView + use<> {
    let (o, a) = (ort(s), art(s.art));
    let (klasse, stand) = match s.stand { StationsStand::Geschafft => ("geschafft", "geschafft"), StationsStand::Dran => ("dran", "jetzt dran"), StationsStand::Offen => ("offen", "schon offen"), StationsStand::Gesperrt => ("gesperrt", "gesperrt") };
    let gross = s.art == StationsArt::Aufgaben;
    let text = match s.stand {
        StationsStand::Geschafft if s.art.mit_sternen() => sterne(s.sterne).into_any(),
        StationsStand::Geschafft => view! { <small>"Geschafft"</small> }.into_any(),
        StationsStand::Dran => view! { <small class="los">{if begonnen(s).is_some() { "In Bearbeitung" } else { "Los geht’s" }}</small> }.into_any(),
        _ => view! { <small>{minuten_text(s.minuten)}</small> }.into_any(),
    };
    view! { <li class=format!("halt {klasse} {farbe}{}{}", if x < 50 { " links" } else { " rechts" }, if gross { " ziel" } else { "" }) class:frisch=frisch id=halt_id(o) style=format!("height:{HALT}px;--x:{x}%")>
        <button type="button" class="scheibe" aria-label=format!("{}, {}: {stand}", name(s), e.titel) aria-current=(s.stand == StationsStand::Dran).then_some("step") on:click=move |_| auf.set(Some(o))>
            <Symbol name=a.symbol/>
            {match s.stand { StationsStand::Geschafft => Some("haken"), StationsStand::Gesperrt => Some("schloss"), _ => None }.map(|n| view! { <span class="marke-klein"><Symbol name=n/></span> })}
        </button>
        {frisch.then(|| view! { <span class="funken" aria-hidden="true">{(0..12).map(|i| view! { <i style=format!("--w:{}deg", i * 30)></i> }).collect_view()}</span> })}
        <span class="halt-text">{(s.stand == StationsStand::Dran && !gross).then(|| view! { <Figur pose="winkt"/> })}<strong>{name(s)}</strong>{text}</span>
    </li> }
}

/// Themen, die sich jemand gewünscht hat und zu denen es jetzt Lernzettel gibt.
#[component]
fn Neues(l: Lauf, p: Pfad) -> impl IntoView {
    let laeuft = RwSignal::new(false);
    let namen = p.neue_themen.iter().map(|t| format!("„{}“", t.thema)).collect::<Vec<_>>().join(", ");
    (!p.neue_themen.is_empty()).then(|| { let p = StoredValue::new(p); view! { <div class="zettel hinweis-karte">
        <h2>"Neue Lernzettel für dich"</h2><p>{format!("{namen}: Das hattest du dir gewünscht.")}</p>
        <button disabled=laeuft on:click=move |_| { laeuft.set(true); let a = p.with_value(|p| PfadAenderung { datum: p.kurz.termin.then_some(p.kurz.datum), ziel: p.kurz.ziel, minuten: None, kapitel: Some(p.kapitel.iter().copied().chain(p.neue_themen.iter().map(|t| t.id)).collect()), anzahl: Some((p.kurz.einheiten + p.neue_themen.len() as u32).min(lernpfad::HOECHSTENS_EINHEITEN)) }); speichere(l, a, laeuft); }>"In den Lernpfad nehmen"</button>
    </div> } })
}

fn speichere(l: Lauf, a: PfadAenderung, laeuft: RwSignal<bool>) {
    spawn_local(async move {
        match sende::<()>("PUT", &format!("/api/pfade/{}", l.id), &a).await { Ok(()) => { l.fehler.set(String::new()); l.g.neu(); window().scroll_to_with_x_and_y(0.0, 0.0); } Err(e) => { let _ = l.fehler.try_set(e); } }
        let _ = laeuft.try_set(false);
    });
}

/// Kleine Belohnungen für Meilensteine.
#[component]
fn Medaillen(k: PfadKurz) -> impl IntoView {
    view! { <ul class="medaillen" aria-label="Meilensteine">{lernpfad::meilensteine(k.einheiten).into_iter().map(|(ab, name)| {
        let da = k.einheiten_fertig >= ab;
        view! { <li class:da=da><Symbol name=if da { "pokal" } else { "schloss" }/><strong>{name}</strong><small>{if da { "Geschafft".to_string() } else { format!("ab {ab} {}", if ab == 1 { "Einheit" } else { "Einheiten" }) }}</small></li> }
    }).collect_view()}</ul> }
}

// ── Einzelheiten einer Station ────────────────────────────────────────────

#[component]
fn Blatt(l: Lauf, auf: RwSignal<Option<Ort>>) -> impl IntoView {
    let blatt = NodeRef::<leptos::html::Dialog>::new();
    let unten = StoredValue::new(false);
    Effect::new(move |_| {
        let (Some(b), da) = (blatt.get(), auf.get().is_some()) else { return };
        if da && !b.open() { let _ = b.show_modal(); } else if !da && b.open() { b.close(); }
    });
    let daneben = move |ev: &web_sys::Event| ev.target() == blatt.get_untracked().map(wasm_bindgen::JsCast::unchecked_into);
    let innen = move || {
        let p = l.g.wert.get().and_then(Result::ok)?;
        let o = auf.get()?;
        let (i, e, s) = suche(&p, o)?;
        let wartet = s.art == StationsArt::Aufgaben && !p.probe.bereit;
        let note = (s.art == StationsArt::Aufgaben && p.probe.geschrieben).then(|| p.probe.note.clone().map(|n| format!("Deine letzte Note: {n}"))).flatten();
        let unten = if s.stand == StationsStand::Gesperrt {
            let davor = dran(&p);
            view! { <div class="sperre"><Symbol name="schloss"/><p>{match &davor {
                _ if wartet => "Die Probearbeit wird noch geschrieben. Schau später noch einmal vorbei.".to_string(),
                Some((i, e, d)) => format!("Noch gesperrt. Schaffe zuerst „{}“ in {}.", name(d), if e.nr == 0 { "„Auf ins Ziel“".into() } else { einheit_name(*i, e) }),
                None => "Noch gesperrt.".into(),
            }}</p></div>
            {davor.filter(|_| !wartet).map(|(_, _, d)| { let ziel = ort(&d); view! { <button type="button" class="haupt" on:click=move |_| { auf.set(None); hin(ziel) }>"Dorthin"</button> } })} }.into_any()
        } else {
            let text = match (s.stand, s.art) { (StationsStand::Geschafft, StationsArt::Heute) => return Some(view! { <Kopf i e=e.clone() s=s.clone()/><p>"Für heute erledigt ✓ Morgen kommt neue Wiederholung dazu, wenn etwas fällig ist."</p><button type="button" class="alt" on:click=move |_| auf.set(None)>"Schließen"</button> }.into_any()), (StationsStand::Geschafft, _) => "Noch einmal machen", _ if begonnen(&s).is_some() => "Weitermachen", _ => "Jetzt starten" };
            view! { <button type="button" class="dg-knopf" disabled=move || o.1 != StationsArt::Aufgaben && !l.bereit() on:click=move |_| { auf.set(None); l.starte(o) }>{text}</button> }.into_any()
        };
        // Worum es geht, in ein, zwei Sätzen aus dem Lernzettel. Geht es um mehrere Themen, stehen sie unten.
        let kapitel: std::collections::BTreeSet<i64> = s.schritte.iter().map(|r| r.zettel).collect();
        let worum = kapitel.first().filter(|_| kapitel.len() == 1).and_then(|k| l.inhalte.with(|i| i.values().flat_map(|z| &z.kapitel).find(|x| x.id == *k).map(|x| x.inhalt.ueberblick.clone()))).filter(|u| !u.is_empty());
        Some(view! {
            <Kopf i e=e.clone() s=s.clone()/>
            {karten_stand(&s)}
            <p class="blatt-text">{worum.unwrap_or_else(|| art(s.art).text.into())}</p>
            <dl class="angaben">
                <div><dt><Symbol name="uhr"/>"Dauer"</dt><dd>{minuten_text(s.minuten)}</dd></div>
                {(s.aufgaben > 0).then(|| view! { <div><dt><Symbol name="ziel"/>"Aufgaben"</dt><dd>{s.aufgaben}</dd></div> })}
                <div><dt><Symbol name="lernen"/>{if e.faecher.len() == 1 { "Fach" } else { "Fächer" }}</dt><dd>{if e.faecher.is_empty() { "Alle".to_string() } else { e.faecher.join(", ") }}</dd></div>
            </dl>
            {(s.art == StationsArt::Lernen).then(|| inhalt(l, &s))}
            {(s.art != StationsArt::Lernen && !e.themen.is_empty()).then(|| view! { <div class="themen klein">{e.themen.iter().take(8).map(|t| view! { <span class="thema">{t.clone()}</span> }).collect_view()}{(e.themen.len() > 8).then(|| view! { <span class="thema">{format!("+ {}", e.themen.len() - 8)}</span> })}</div> })}
            {note.map(|n| view! { <p><strong>{n}</strong></p> })}
            <div class="dg-start">{unten}</div>
        }.into_any())
    };
    view! { <dialog class="blatt glas stations-blatt" node_ref=blatt aria-label="Station" on:close=move |_| auf.set(None)
        on:pointerdown=move |ev| unten.set_value(daneben(&ev)) on:click=move |ev| if daneben(&ev) && unten.get_value() { auf.set(None) }>
        <div class="blatt-innen"><button type="button" class="rund blatt-zu" aria-label="Schließen" on:click=move |_| auf.set(None)><Symbol name="zu"/></button>{innen}</div>
    </dialog> }
}

/// Nicht begonnen, in Bearbeitung oder abgeschlossen, mit Balken.
fn karten_stand(s: &Station) -> impl IntoView + use<> {
    let (klasse, text, anteil) = match (s.stand, begonnen(s)) { (StationsStand::Geschafft, _) => ("fertig", "Abgeschlossen", 100), (_, Some(p)) => ("laeuft", "In Bearbeitung", p), _ => ("", "Nicht begonnen", 0) };
    let rest = (anteil > 0 && anteil < 100).then(|| format!("{} von {} geschafft", s.erledigt, s.teile));
    view! { <div class="dg-karten-stand"><p class=format!("dg-status {klasse}")>{text}</p>{rest.map(|r| view! { <small>{r}</small> })}</div>
        <div class="balken" role="progressbar" aria-label="Fortschritt in diesem Abschnitt" aria-valuemin="0" aria-valuemax="100" aria-valuenow=anteil><i style=format!("width:{anteil}%")></i></div> }
}

/// Was in einem Abschnitt vorkommt: was fertig ist und was als Nächstes kommt.
fn inhalt(l: Lauf, s: &Station) -> impl IntoView + use<> {
    let fertig = s.stand == StationsStand::Geschafft;
    let mut zeilen: Vec<(String, bool)> = s.schritte.iter().enumerate().map(|(n, r)| {
        let titel = l.inhalte.with(|i| i.values().flat_map(|z| &z.kapitel).find(|k| k.id == r.zettel).map(|k| k.inhalt.schritt_titel(r.schritt).unwrap_or_else(|| k.thema.clone())));
        (titel.unwrap_or_else(|| format!("Schritt {}", n + 1)), fertig || s.gelernt.contains(r))
    }).collect();
    if s.aufgaben > 0 { zeilen.push(("Rückblick und deine Fehler".into(), fertig)); }
    let jetzt = zeilen.iter().position(|z| !z.1).filter(|_| s.stand != StationsStand::Gesperrt);
    view! { <ol class="dg-inhalt">{zeilen.into_iter().enumerate().map(|(n, (t, da))| view! { <li class:da=da class:jetzt=jetzt == Some(n)>
        <b>{if da { view! { <Symbol name="haken"/> }.into_any() } else { (n + 1).into_any() }}</b><span>{t}</span>{(jetzt == Some(n)).then(|| view! { <small>"Jetzt"</small> })}</li> }).collect_view()}</ol> }
}

#[component]
fn Kopf(i: usize, e: PfadEinheit, s: Station) -> impl IntoView {
    let neu = s.art == StationsArt::Lernen;
    let (titel, unter) = if neu { (e.titel.clone(), einheit_name(i, &e)) } else { (name(&s).to_string(), if e.nr == 0 { "Über alle Themen".into() } else { format!("{} · {}", einheit_name(i, &e), e.titel) }) };
    view! { <div class=format!("stations-kopf {}", farbe_von(i, &e))><span class="scheibe klein" class:zu=s.stand == StationsStand::Gesperrt><Symbol name=art(s.art).symbol/></span><div>{neu.then(|| view! { <p>{unter.clone()}</p> })}<h2>{titel}</h2>{(!neu).then(|| view! { <p>{unter.clone()}</p> })}{(s.art.mit_sternen() && s.sterne > 0).then(|| sterne(s.sterne))}</div></div> }
}

// ── Plan ändern ───────────────────────────────────────────────────────────

#[component]
fn Plan(l: Lauf, p: Pfad) -> impl IntoView {
    let k = p.kurz.clone();
    let (datum, ziel, anzahl, minuten) = (RwSignal::new(k.termin.then_some(k.datum)), RwSignal::new(k.ziel), RwSignal::new(k.einheiten), RwSignal::new(p.minuten));
    let (kapitel, laeuft, kalender) = (RwSignal::new(p.kapitel.clone()), RwSignal::new(false), RwSignal::new(false));
    let (alt_kapitel, mindestens, eigener) = (StoredValue::new(p.kapitel.clone()), p.mindestens, k.auto.is_none());
    let faecher: Vec<String> = p.zettel.iter().map(|z| z.fach.clone()).collect();
    let themen = RwSignal::new(None::<Geladen<Vec<PfadThema>>>);
    let sichern = move |_| {
        laeuft.set(true);
        let neu = kapitel.get_untracked();
        speichere(l, PfadAenderung { datum: datum.get_untracked(), ziel: ziel.get_untracked(), minuten: Some(minuten.get_untracked()), anzahl: Some(anzahl.get_untracked()), kapitel: (alt_kapitel.with_value(|a| *a != neu)).then_some(neu) }, laeuft);
    };
    let datum_text = move |d: Option<NaiveDate>| d.map_or("Kein festes Datum".to_string(), tag_text);
    view! {
        <details class="zettel plan-karte"><summary><Symbol name="kalender"/>"Dein Plan"</summary>
            <ol class="plan-liste">{p.einheiten.iter().enumerate().filter(|(_, e)| e.nr != 0).map(|(i, e)| view! { <li class=farbe(i) class:fertig=e.fertig><i aria-hidden="true"></i><span>{e.titel.clone()}</span><small>{if e.fertig { "✓".to_string() } else { e.tag.map(tag_name).unwrap_or_default() }}</small></li> }).collect_view()}</ol>
            <p class="leise">"Verpasste Tage und falsche Antworten verteilt der Plan von selbst neu."</p>
        </details>
        <details class="zettel plan-karte" on:toggle=move |_| if eigener && themen.with_untracked(Option::is_none) { themen.set(Some(lade("/api/pfade/themen"))) }><summary><Symbol name="regler"/>"Plan ändern"</summary>
            <p class="leise">"Was du geschafft oder angefangen hast, bleibt immer erhalten."</p>
            <p class="feld-name">"Prüfung"</p>
            <button type="button" class="zeile-wahl" aria-expanded=move || kalender.get().to_string() on:click=move |_| kalender.update(|k| *k = !*k)><strong>{move || datum_text(datum.get())}</strong><span><Symbol name="kalender"/></span></button>
            <Show when=move || kalender.get()><Kalender tag=datum waehle=move |d| { datum.set(Some(d)); kalender.set(false); }/><button type="button" class="alt klein" on:click=move |_| { datum.set(None); kalender.set(false); }>"Kein festes Datum"</button></Show>
            <p class="feld-name">"Lerneinheiten"</p>
            <div class="anzahl-wahl"><span class="zaehler"><button type="button" class="rund" aria-label="Eine Einheit weniger" disabled=move || anzahl.get() <= mindestens on:click=move |_| anzahl.update(|a| *a -= 1)><Symbol name="minus"/></button><b aria-live="polite">{anzahl}</b><button type="button" class="rund" aria-label="Eine Einheit mehr" disabled={move || anzahl.get() >= lernpfad::HOECHSTENS_EINHEITEN} on:click=move |_| anzahl.update(|a| *a += 1)><Symbol name="plus"/></button></span></div>
            <label for="wziel">"Zielnote"</label>
            <select id="wziel" on:change=move |ev| ziel.set(event_target_value(&ev).parse().unwrap_or(2))>{(1..=4u8).map(|n| view! { <option value=n.to_string() selected=k.ziel == n>{format!("Note {n}")}</option> }).collect_view()}</select>
            {eigener.then(|| view! { <p class="feld-name">"Themen"</p> })}
            {move || themen.get().map(|t| { let faecher = faecher.clone(); t.zeige(move |t| { let faecher = faecher.clone(); view! { <div class="themen">{t.into_iter().filter(|t| faecher.contains(&t.fach) || kapitel.with_untracked(|k| k.contains(&t.id))).map(|t| { let id = t.id; let an = move || kapitel.with(|k| k.contains(&id));
                view! { <button type="button" class="thema" class:an=an aria-pressed=move || an().to_string() on:click=move |_| kapitel.update(|k| if let Some(p) = k.iter().position(|x| *x == id) { k.remove(p); } else { k.push(id) })>{move || an().then(|| view! { <Symbol name="haken"/> })}{t.thema}</button> } }).collect_view()}</div> } }) })}
            <p class="fehler" role="alert">{l.fehler}</p>
            <button type="button" disabled=move || laeuft.get() || kapitel.with(Vec::is_empty) on:click=sichern>"Speichern"</button>
        </details>
        <details class="zettel plan-karte"><summary><Symbol name="lernen"/>"Zum Nachschlagen"</summary>
            {p.zettel.into_iter().map(|z| view! { <a class="zeile" href=format!("#/zettel/{}", z.id)><span>{z.titel}{crate::zettel::wann(z.erstellt)}</span></a> }).collect_view()}
            <Loeschen l/>
        </details>
    }
}

#[component]
fn Loeschen(l: Lauf) -> impl IntoView {
    view! { <Sicher text="Lernpfad löschen" frage="Wirklich löschen? Dein Fortschritt darin geht verloren." klasse="alt weg" tu=move |()| spawn_local(async move { match sende::<()>("DELETE", &format!("/api/pfade/{}", l.id), &()).await { Ok(()) => gehe("/lernen"), Err(e) => l.fehler.set(e) } })/> }
}
