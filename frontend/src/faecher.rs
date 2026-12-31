//! Die Ansicht nach Fächern: Startseite, die Seite eines Fachs und am PC die Leiste links.
//! Alles zu einem Fach liegt an einer Stelle: Lernpfad, Lernzettel, Vokabeln und Extra.
use crate::{Wer, arbeiten::Arbeitsliste, figur::Spricht, freigabe::{FachBlatt, LangDruck}, glas::Symbol, heute::in_tagen, netz::*, plan::{fach_zeichen, minuten_text}, stand::themen_zeile, zettel::{HaltMenue, HaltZeile, Zeilen, wann}};
use gemeinsam::vokabeln::{SPRACHEN, VokabelListe};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::cell::Cell;

thread_local! { static MEINE: Cell<Option<Geladen<Vec<FachKurz>>>> = const { Cell::new(None) }; }

/// Einmal beim Start. Startseite, Leiste und Fachseite teilen sich diese Liste.
pub fn beginne() { MEINE.set(Some(spaeter("/api/faecher"))); }
pub fn meine() -> Geladen<Vec<FachKurz>> { MEINE.get().expect("beginne() läuft zuerst") }
/// Nach allem, was den Stand ändert.
pub fn auffrischen() { meine().neu() }
/// Beim Wechsel der Person, damit niemand fremden Fortschritt sieht.
pub fn vergiss() { meine().wert.set(None); }

fn kodiert(s: &str) -> String { String::from(js_sys::encode_uri_component(s)) }
/// Adresse eines Fachs. `reiter`: pfad, zettel, vokabeln oder extra; `pfad` 0 nimmt den dringendsten Lernpfad.
pub fn adresse(fach: &str, reiter: &str, pfad: i64) -> String {
    let ende = if pfad > 0 { format!("/{pfad}") } else { String::new() };
    format!("#/fach/{}/{reiter}{ende}", kodiert(fach))
}

/// Wie `adresse`, aber zu einem gewählten Lernzettel. `zettel` 0: ohne Wahl.
fn adresse_mit(fach: &str, reiter: &str, pfad: i64, zettel: i64) -> String {
    if zettel > 0 { format!("{}/{pfad}/{zettel}", adresse(fach, reiter, 0)) } else { adresse(fach, reiter, pfad) }
}

/// Der Lernpfad, in dem dieser Lernzettel gerade gelernt wird: Fach und Nummer.
pub fn pfad_zu(zettel: i64) -> Option<(String, i64)> {
    meine().wert.with(|w| w.as_ref()?.as_ref().ok()?.iter().find_map(|f| Some((f.name.clone(), f.pfade.iter().find(|p| p.zettel.contains(&zettel) && !p.vorbei())?.kurz.id))))
}

// ── Bausteine ─────────────────────────────────────────────────────────────

fn farbe(fach: &str) -> String { stichpunkte::farbe(fach).replacen("fach-", "f-", 1) }

fn bild(fach: &str) -> impl IntoView + use<> {
    let (symbol, wort) = fach_zeichen(fach);
    view! { <span class="fach-bild" aria-hidden="true">{if symbol.is_empty() { view! { <b>{wort}</b> }.into_any() } else { view! { <Symbol name=symbol/> }.into_any() }}</span> }
}

/// Kleiner Ring mit Prozent. Ohne Zahl steht „neu“ darin.
pub fn ring(prozent: Option<u8>) -> impl IntoView {
    let lage = match prozent { None => "leer", Some(..40) => "wenig", Some(..70) => "mittel", _ => "viel" };
    view! { <span class=format!("prozent {lage}") style=format!("--p:{}", prozent.unwrap_or(0)) role="img" aria-label=prozent.map_or("Noch nicht gelernt".into(), |p| format!("{p} Prozent"))><b aria-hidden="true">{prozent.map_or("neu".into(), |p| format!("{p}%"))}</b></span> }
}

/// Was unter dem Namen eines Fachs steht: das Dringendste.
fn unterzeile(f: &FachKurz) -> String {
    match (&f.arbeit, f.vokabeln, f.zettel) {
        (Some(t), ..) => format!("Arbeit {}", in_tagen((t.datum - heute()).num_days())),
        (_, 1, _) => "1 Vokabel dran".into(),
        (_, v, _) if v > 0 => format!("{v} Vokabeln dran"),
        (.., 0) => "Noch kein Lernzettel".into(),
        (.., 1) => "1 Lernzettel".into(),
        (.., z) => format!("{z} Lernzettel"),
    }
}

fn admin() -> bool { expect_context::<Wer>().0.with_untracked(|w| w.as_ref().is_some_and(|i| i.admin)) }

// ── Startseite ────────────────────────────────────────────────────────────

#[component]
pub fn Start() -> impl IntoView {
    let admin = admin();
    let suche = RwSignal::new(String::new());
    let sucht = Memo::new(move |_| !suche.with(|s| s.trim().is_empty()));
    let zettel = lade::<Vec<ZettelKurz>>("/api/zettel");
    // Der Admin hält ein Fach länger gedrückt, um einen Lernzettel daraus freizugeben. Gemerkt wird die Stelle der Kachel.
    let lang = LangDruck::neu();
    let gehalten = move || {
        let (stelle, von) = lang.offen.get()?;
        let fach = meine().wert.with_untracked(|w| Some(w.as_ref()?.as_ref().ok()?.get(stelle as usize)?.name.clone()))?;
        let l: Vec<ZettelKurz> = zettel.wert.with(|w| Some(w.as_ref()?.as_ref().ok()?.iter().filter(|z| z.fach == fach).cloned().collect()))?;
        (!l.is_empty()).then(|| view! { <FachBlatt fach von zettel=l zu=move |geaendert: bool| { lang.zu(); if geaendert { zettel.neu(); auffrischen() } }/> })
    };
    view! { <h1>"Deine Fächer"</h1>
        <label class="suche glas"><Symbol name="suche"/><input type="search" placeholder="Lernzettel suchen" aria-label="Lernzettel suchen" bind:value=suche/></label>
        {move || if sucht.get() { zettel.zeige(move |mut l| {
            let wort = suche.get().trim().to_lowercase();
            l.retain(|z| [&z.fach, &z.titel].into_iter().chain(&z.kapitel).any(|t| t.to_lowercase().contains(&wort)));
            if l.is_empty() { return view! { <p class="leise" role="status">"Nichts gefunden."</p> }.into_any(); }
            view! { <div class="zettel"><Zeilen l mit_fach=true neu=Callback::new(move |()| { zettel.neu(); auffrischen() })/></div> }.into_any()
        }).into_any() } else { meine().zeige(move |l| {
            if l.is_empty() { return view! { <div class="zettel"><h2>"Noch ist hier nichts"</h2><p>{if admin { "Erstelle deinen ersten Lernzettel mit dem Plus. Sein Fach steht dann hier." } else { "Öffne den Link, den du bekommen hast, oder schau später wieder vorbei. Sobald ein Lernzettel für dich da ist, steht sein Fach hier." }}</p></div> }.into_any(); }
            view! { {weiterlernen(&l)}<div class="fachraster">{l.iter().enumerate().map(|(i, f)| { let f = f.clone(); view! { <HaltZeile id=i as i64 an={admin && f.zettel > 0} lang klasse=format!("fachkachel {}", farbe(&f.name)) ziel=adresse(&f.name, "pfad", 0)>
                <span class="fachkachel-kopf">{bild(&f.name)}{ring(f.prozent)}</span><strong>{f.name.clone()}</strong><small>{unterzeile(&f)}</small></HaltZeile> } }).collect_view()}</div>
                {(admin && l.iter().any(|f| f.zettel > 0)).then(|| view! { <p class="leise">"Lernzettel freigeben: Halte sein Fach länger gedrückt. Am PC geht auch ein Rechtsklick."</p> })} }.into_any()
        }).into_any() }}
        {gehalten}
        {(!admin).then(|| view! { <crate::anfragen::Einstieg/> })}
    }
}

/// Die eine Sache, die jetzt am meisten bringt: erst Heutiges, sonst was als Nächstes kommt.
fn weiterlernen(l: &[FachKurz]) -> impl IntoView + use<> {
    let alle: Vec<_> = l.iter().filter_map(|f| f.weiter().map(|(p, w)| (f, p, w))).collect();
    let (f, p, w) = *alle.iter().find(|x| x.2.heute).or(alle.first())?;
    let text = if w.heute { format!("Dein Lernpfad · {}", minuten_text(w.minuten)) } else { "Für heute bist du fertig ✓ Du kannst schon weitermachen.".into() };
    Some(view! { <div class=format!("zettel weiter-held {}", farbe(&f.name))><div>{bild(&f.name)}<span><strong>{format!("Weiter: {}", w.titel)}</strong><small>{text}</small></span></div>
        <a class="knopf" class:alt=!w.heute href=adresse(&f.name, "pfad", p.kurz.id)>"Weiterlernen"</a></div> })
}

// ── Ein Fach ──────────────────────────────────────────────────────────────

/// Schreibt den Reiter in die Adresse, damit „Zurück“ von einem Lernzettel wieder hier ankommt. Lädt nichts neu.
fn merke_reiter(ziel: &str) { if let Ok(h) = window().history() { let _ = h.replace_state_with_url(&h.state().unwrap_or(wasm_bindgen::JsValue::NULL), "", Some(ziel)); } }

/// `reiter`, `pfad` und `zettel` kommen aus der Adresse und dürfen leer sein. Hat das Fach mehrere Lernzettel, wählt man zuerst einen; danach gehört die Seite zu ihm.
#[component]
pub fn Fach(name: String, reiter: String, pfad: i64, #[prop(optional)] zettel: i64) -> impl IntoView {
    let m = meine();
    let fach = StoredValue::new(name.clone());
    let da = Memo::new(move |_| m.wert.with(|w| w.as_ref().and_then(|w| w.as_ref().ok()).and_then(|l| fach.with_value(|n| l.iter().find(|f| f.name == *n).cloned()))));
    let sprache = SPRACHEN.contains(&name.as_str());
    let admin = admin();
    let gewaehlt = zettel;
    let teile: Vec<(&'static str, &'static str)> = [("pfad", "Lernpfad"), ("zettel", "Zettel"), ("vokabeln", "Vokabeln"), ("extra", "Extra")].into_iter().filter(|t| sprache || t.0 != "vokabeln").collect();
    let an = RwSignal::new(teile.iter().find(|t| t.0 == reiter).map_or("pfad", |t| t.0));
    let (wahl, plant) = (RwSignal::new(pfad), RwSignal::new(false));
    let geladen = lade::<Vec<ZettelKurz>>("/api/zettel");
    // Eine Freigabe hat sich geändert, oder ein Lernzettel ist gelöscht.
    let neu = Callback::new(move |()| { geladen.neu(); auffrischen() });
    let alle = Memo::new(move |_| geladen.wert.with(|w| w.as_ref().and_then(|w| w.as_ref().ok()).map(|l| fach.with_value(|n| l.iter().filter(|z| z.fach == *n).cloned().collect::<Vec<_>>()))));
    // `None`: noch nicht geladen. `Some(None)`: noch nicht gewählt.
    let auswahl = Memo::new(move |_| {
        let ids: Vec<i64> = alle.with(|l| l.as_ref().map(|l| l.iter().map(|z| z.id).collect()))?;
        // Ein Lernpfad aus der Adresse lässt sich erst zuordnen, wenn die Lernpfade da sind.
        if gewaehlt == 0 && wahl.get() > 0 && ids.len() > 1 && m.wert.with(Option::is_none) { return None; }
        Some(da.with(|d| faecher::gewaehlt(&ids, d.as_ref().map_or(&[], |d| &d.pfade), gewaehlt, wahl.get())))
    });
    let mehrere = Memo::new(move |_| alle.with(|l| l.as_ref().is_some_and(|l| l.len() > 1)));
    let zettel = Memo::new(move |_| { let w = auswahl.get()??; alle.with(|l| l.as_ref().map(|l| l.iter().filter(|z| w.contains(&z.id)).cloned().collect::<Vec<_>>())) });
    // Lernpfade zu dem, was gewählt ist.
    let passt = move |p: &FachPfad| !mehrere.get() || p.kurz.id == wahl.get() || auswahl.with(|a| matches!(a, Some(Some(a)) if a.iter().any(|z| p.zettel.contains(z))));
    // Nur Nummern und Titel: Ändert sich bloß der Fortschritt, bleibt der gezeigte Weg stehen.
    let pfade = Memo::new(move |_| da.with(|d| d.as_ref().map(|d| d.pfade.iter().filter(|p| passt(p)).map(|p| (p.kurz.id, p.kurz.titel.clone())).collect::<Vec<_>>())));
    let aktiv = Memo::new(move |_| pfade.with(|p| p.as_ref().map(|p| p.iter().map(|p| p.0).find(|i| *i == wahl.get()).or(p.first().map(|p| p.0)))));
    let ohne_pfad = Memo::new(move |_| {
        let belegt: Vec<i64> = da.with(|d| d.as_ref().map(|d| d.pfade.iter().filter(|p| !p.vorbei()).flat_map(|p| p.zettel.clone()).collect())).unwrap_or_default();
        zettel.with(|z| z.as_ref().map(|z| z.iter().filter(|z| z.lesen && z.quiz && !belegt.contains(&z.id)).map(|z| (z.id, z.titel.clone(), z.erstellt)).collect::<Vec<_>>()))
    });
    let zeige = move |r: &'static str| { an.set(r); merke_reiter(&fach.with_value(|n| adresse_mit(n, r, wahl.get_untracked(), gewaehlt))); window().scroll_to_with_x_and_y(0.0, 0.0); };
    let lage = Memo::new(move |_| auswahl.with(|a| a.as_ref().map(Option::is_some)));
    let kopf = move || {
        let f = da.get()?;
        let weg = f.pfade.iter().find(|p| Some(Some(p.kurz.id)) == aktiv.get()).filter(|_| lage.get() == Some(true));
        let ziel = weg.map(|p| format!(" · Ziel: Note {}", p.kurz.ziel)).unwrap_or_default();
        // Nach der Wahl geht es nur noch um diesen Lernzettel, nicht um das ganze Fach.
        if mehrere.get() && lage.get() == Some(true) {
            let titel = zettel.with(|z| match z.as_deref() { Some([z]) => z.titel.clone(), z => format!("{} Lernzettel", z.map_or(0, <[_]>::len)) });
            return Some(view! { <span class="breit"><h1>{f.name.clone()}</h1><span class="leise">{titel}{ziel}</span><a class="wechseln" href=adresse(&f.name, "pfad", 0)>"Anderer Lernzettel"</a></span>{weg.map(|p| ring(Some(p.kurz.fortschritt)))} }.into_any());
        }
        Some(view! { <span class="breit"><h1>{f.name.clone()}</h1><span class="leise">{unterzeile(&f)}{ziel}</span></span>{ring(f.prozent)} }.into_any())
    };
    let kopf_name = name.clone();
    let teile = StoredValue::new(teile);
    view! { <div class="fachseite" data-an=an>
        <header class=format!("fachkopf {}", farbe(&name))>{bild(&name)}{move || kopf().map_or_else(|| view! { <span class="breit"><h1>{kopf_name.clone()}</h1></span> }.into_any(), IntoAny::into_any)}</header>
        {move || match lage.get() {
            None => view! { <div class="fach-wahl">{if alle.with(Option::is_none) { geladen.zeige(|_| ()).into_any() } else { m.zeige(|_| ()).into_any() }}</div> }.into_any(),
            Some(false) => view! { <div class="fach-wahl"><ZettelWahl fach=fach.get_value() alle da neu/>{sprache.then(|| view! { <Vokabeln fach=fach.get_value()/> })}</div> }.into_any(),
            Some(true) => view! {
        <div class="reiterleiste" role="tablist" aria-label="Bereiche" style=format!("--n:{}", teile.with_value(Vec::len))>{teile.get_value().into_iter().map(|(r, t)| { view! { <button type="button" role="tab" aria-selected=move || (an.get() == r).to_string() on:click=move |_| zeige(r)>{t}</button> } }).collect_view()}</div>
        <div class="fach-mitte">
            {move || match (pfade.get(), ohne_pfad.get()) {
                (Some(p), Some(o)) if p.len() + usize::from(!o.is_empty()) > 1 => Some(view! { <div class="chipreihe" role="group" aria-label="Lernpfade in diesem Fach">
                    {p.into_iter().map(|(id, t)| { let hier = move || !plant.get() && aktiv.get() == Some(Some(id)); view! { <button type="button" class="thema" class:an=hier aria-pressed=move || hier().to_string() on:click=move |_| { plant.set(false); wahl.set(id); merke_reiter(&fach.with_value(|n| adresse_mit(n, "pfad", id, gewaehlt))) }>{t}</button> } }).collect_view()}
                    {(!o.is_empty()).then(|| view! { <button type="button" class="thema" class:an=plant aria-pressed=move || plant.get().to_string() on:click=move |_| plant.set(true)><Symbol name="plus"/>"Neuer Lernpfad"</button> })}</div> }),
                _ => None,
            }}
            {move || match (aktiv.get(), plant.get()) {
                (Some(Some(id)), false) => view! { <crate::pfad::Seite id im_fach=true/> }.into_any(),
                // Noch nicht geladen, oder das Fach gibt es bei dieser Person nicht.
                (None, _) if m.wert.with(|w| !matches!(w, Some(Ok(_)))) => m.zeige(|_| ()).into_any(),
                _ => view! { <Planen ohne_pfad neu/> }.into_any(),
            }}
        </div>
        <aside class="fach-rand">
            <div data-teil="zettel"><div class="zettel"><h2>"Lernzettel"</h2>{move || zettel.get().map_or_else(|| geladen.zeige(|_| ()).into_any(), |l| if l.is_empty() { view! { <p class="leise">"In diesem Fach hast du noch keinen Lernzettel."</p> }.into_any() } else { view! { {admin.then(|| view! { <p class="leise">"Zum Freigeben oder Löschen länger gedrückt halten. Am PC geht auch ein Rechtsklick."</p> })}<Zeilen l neu/> }.into_any() })}</div>
                <Themen zettel/></div>
            {sprache.then(|| view! { <div data-teil="vokabeln"><Vokabeln fach=fach.get_value()/></div> })}
            <div data-teil="extra"><Extra fach=fach.get_value() da zettel/></div>
        </aside> }.into_any(),
        }}
    </div> }
}

/// Bevor sich ein Fach mit mehreren Lernzetteln öffnet: Um welchen soll es gehen?
#[component]
fn ZettelWahl(fach: String, alle: Memo<Option<Vec<ZettelKurz>>>, da: Memo<Option<FachKurz>>, neu: Callback<()>) -> impl IntoView {
    let admin = admin();
    let lang = LangDruck::neu();
    let zeile = move |z: ZettelKurz| {
        // Gibt es mehrere Lernpfade dazu, zählt der dringendste.
        let weg = da.with(|d| d.as_ref().and_then(|d| d.pfade.iter().find(|p| p.zettel.contains(&z.id)).map(|p| (p.kurz.fortschritt, p.vorbei()))));
        let stand = match weg { None => "Noch kein Lernpfad", Some((100, _)) => "Lernpfad geschafft ✓", Some((_, true)) => "Die Arbeit ist vorbei", _ => "Lernpfad läuft" };
        // Ohne Lernpfad und ohne Quiz gibt es nichts zu planen, dann gleich zum Lesen oder Üben.
        let reiter = if weg.is_some() || z.lesen && z.quiz { "pfad" } else { "zettel" };
        view! { <HaltZeile id=z.id an=admin lang ziel=adresse_mit(&fach, reiter, 0, z.id)>
            <span class="breit"><strong>{z.titel}</strong><br/><span class="leise">{stand}</span>{wann(z.erstellt)}{z.freigabe.map(|s| view! { <span class="schild" class:gut=s.frei()>{s.text()}</span> })}</span>
            {weg.map(|p| ring(Some(p.0)))}<Symbol name="vor"/></HaltZeile> }
    };
    view! { <div class="zettel"><h2>"Welchen Lernzettel möchtest du lernen?"</h2>
        {admin.then(|| view! { <p class="leise">"Zum Freigeben oder Löschen länger gedrückt halten. Am PC geht auch ein Rechtsklick."</p> })}
        {move || alle.get().map(|l| l.into_iter().map(&zeile).collect_view())}</div>
        <HaltMenue lang neu/> }
}

/// Noch kein Lernpfad: Hier beginnt die Planung, ohne Umweg über eine andere Seite.
#[component]
fn Planen(ohne_pfad: Memo<Option<Vec<(i64, String, i64)>>>, neu: Callback<()>) -> impl IntoView {
    let admin = admin();
    let lang = LangDruck::neu();
    let liste = move || ohne_pfad.get().map(|l| {
        if l.is_empty() { return view! { <div class="planen"><Spricht pose="ruht"><h1>"Hier fehlt noch ein Lernzettel"</h1><p>"Aus einem Lernzettel mit Quiz mache ich dir einen Lernpfad."</p></Spricht>
            {if admin { view! { <a class="knopf" href="#/neu">"Lernzettel erstellen"</a> } } else { view! { <a class="knopf" href="#/anfrage">"Lernzettel anfragen"</a> } }}</div> }.into_any(); }
        let einer = l.len() == 1;
        view! { <div class="planen"><Spricht pose="winkt"><h1>"Sollen wir einen Lernpfad planen?"</h1><p>{if einer { "Du sagst mir, wann die Arbeit ist. Ich teile dir den Stoff ein." } else { "Womit möchtest du anfangen?" }}</p></Spricht>
            {if let [(id, titel, erstellt)] = &l[..] { view! { <p class="leise">{format!("Aus deinem Lernzettel „{titel}“")}{wann(*erstellt)}</p><a class="knopf" href=format!("#/neuer-pfad/{id}")>"Lernpfad planen"</a> }.into_any() } else {
                view! { <div class="zettel">{l.into_iter().map(|(id, titel, erstellt)| view! { <HaltZeile id an=admin lang ziel=format!("#/neuer-pfad/{id}")><span class="breit"><strong>{titel}</strong>{wann(erstellt)}</span><Symbol name="vor"/></HaltZeile> }).collect_view()}</div> }.into_any() }}</div> }.into_any()
    });
    view! { {liste}<HaltMenue lang neu/> }
}

/// Wie gut jedes Thema sitzt, in Prozent.
#[component]
fn Themen(zettel: Memo<Option<Vec<ZettelKurz>>>) -> impl IntoView {
    let stand = lade::<Lernstand>("/api/lernstand");
    // Nach einer Station ändern sich auch die Themen.
    Effect::new(move |davor: Option<()>| { meine().wert.track(); if davor.is_some() { stand.neu() } });
    move || {
        let ids: Vec<i64> = zettel.with(|z| z.as_ref().map(|z| z.iter().map(|z| z.id).collect())).unwrap_or_default();
        let l: Vec<Themenstand> = stand.wert.with(|s| s.as_ref().and_then(|s| s.as_ref().ok()).map(|s| s.themen.iter().filter(|t| ids.contains(&t.zettel)).cloned().collect())).unwrap_or_default();
        l.iter().any(|t| t.zahl > 0).then(|| view! { <div class="zettel"><h2>"Deine Themen"</h2>{l.iter().map(themen_zeile).collect_view()}</div> })
    }
}

#[component]
fn Vokabeln(fach: String) -> impl IntoView {
    let fach = StoredValue::new(fach);
    lade::<Vec<VokabelListe>>("/api/vokabeln").zeige(move |l| {
        let l: Vec<VokabelListe> = fach.with_value(|f| l.into_iter().filter(|l| l.fach == *f).collect());
        let (dran, meiste) = (l.iter().map(|l| l.faellig).sum::<u32>(), l.iter().max_by_key(|l| l.faellig).map(|l| l.id));
        view! {
            {meiste.filter(|_| dran > 0).map(|id| view! { <div class=format!("zettel weiter-held {}", fach.with_value(|f| farbe(f)))><div><span><strong>{if dran == 1 { "1 Wort ist dran".to_string() } else { format!("{dran} Wörter sind dran") }}</strong><small>{format!("etwa {} Min.", minuten_vokabeln(dran).max(1))}</small></span></div>
                <a class="knopf" href=format!("#/vokabel-ueben/{id}")>"Vokabeln üben"</a></div> })}
            <div class="zettel"><h2>"Deine Listen"</h2>
                {l.is_empty().then(|| view! { <p class="leise">"Leg dir eine Liste an: das fremde Wort, dann =, dann das deutsche."</p> })}
                {l.into_iter().map(|l| { let n = l.vokabeln.len(); view! { <a class="zeile" href=format!("#/vokabeln/{}", l.id)><span class="breit"><strong>{l.titel}</strong><br/><span class="leise">{format!("{n} {}{}", if n == 1 { "Wort" } else { "Wörter" }, if l.faellig == 0 { " · heute fertig ✓".to_string() } else { format!(" · {} dran", l.faellig) })}</span></span>{ring(Some((100 * l.sitzt as usize / n.max(1)) as u8))}</a> } }).collect_view()}
                <a class="knopf alt" href=format!("#/vokabeln/neu/{}", fach.with_value(|f| kodiert(f)))>"Neue Liste"</a></div>
        }
    })
}

/// Fächer, zu denen die Bausteine und Diagramme passen.
const SCHREIBEN: &[&str] = &["Deutsch", "Geschichte", "Geographie", "Gemeinschaftskunde", "Wirtschaft", "Religion", "Ethik"];
const DIAGRAMME: &[&str] = &["Geographie", "Gemeinschaftskunde", "Wirtschaft", "Biologie", "Mathematik", "NwT", "Deutsch"];

/// Üben ohne Plan. Eine Probearbeit geht immer, egal wie weit der Lernpfad ist.
#[component]
fn Extra(fach: String, da: Memo<Option<FachKurz>>, zettel: Memo<Option<Vec<ZettelKurz>>>) -> impl IntoView {
    let rechnet = rechnen::THEMEN.iter().any(|t| t.fach == fach);
    let zeile = |ziel: String, symbol: &'static str, farbe: &'static str, titel: &'static str, text: String, rechts: AnyView| view! { <a class="zeile" href=ziel><span class=format!("fach-bild klein {farbe}")><Symbol name=symbol/></span><span class="breit"><strong>{titel}</strong><br/><span class="leise">{text}</span></span>{rechts}</a> };
    let vor = || view! { <Symbol name="vor"/> }.into_any();
    let (name, f2) = (fach.clone(), fach.clone());
    let (schreibt, zeichnet) = (SCHREIBEN.contains(&fach.as_str()), DIAGRAMME.contains(&fach.as_str()));
    view! {
        <div class="zettel"><h2>"Extra"</h2>
            {move || da.with(|d| d.as_ref().map_or(0, |d| d.fehler)).try_into().ok().filter(|n: &usize| *n > 0).map(|n| zeile(format!("#/fehler/{}", kodiert(&name)), "kreislauf", "f-rosa", "Fehler verbessern", if n == 1 { "1 Aufgabe".into() } else { format!("{n} Aufgaben") }, view! { <span class="zahl">{n}</span> }.into_any()))}
            {move || { let mit: Vec<i64> = zettel.with(|z| z.as_ref().map(|z| z.iter().filter(|z| z.quiz).map(|z| z.id).collect())).unwrap_or_default();
                (!mit.is_empty()).then(|| zeile(if let [z] = mit[..] { format!("#/quiz/{z}") } else { "#/quiz".into() }, "quiz", "f-blau", "Quiz", "Teste, was du schon kannst".into(), vor())) }}
            {rechnet.then(|| zeile("#/rechnen".into(), "rechnen", "f-violett", "Rechnen", "Schritt für Schritt".into(), vor()))}
            {schreibt.then(|| zeile("#/schreiben".into(), "stift", "f-gelb", "Schreiben", "Aufsätze und Quellen".into(), vor()))}
            {zeichnet.then(|| zeile("#/diagramme".into(), "fortschritt", "f-tuerkis", "Diagramme", "Ablesen und auswerten".into(), vor()))}
        </div>
        <div class="zettel"><h2>"Probearbeiten"</h2><p class="leise">"Jederzeit möglich, auch wenn dein Lernpfad noch nicht fertig ist."</p>
            <Arbeitsliste fach=f2/>
            {move || { let mit: Vec<i64> = zettel.with(|z| z.as_ref().map(|z| z.iter().filter(|z| z.lesen).map(|z| z.id).collect())).unwrap_or_default();
                (!mit.is_empty()).then(|| view! { <a class="knopf alt" href=if let [z] = mit[..] { format!("#/neue-arbeit/{z}") } else { "#/neue-arbeit".to_string() }>"Neue Probearbeit zusammenstellen"</a> }) }}
        </div>
    }
}

// ── Alte Adressen ─────────────────────────────────────────────────────────

/// Wohin eine Adresse von früher gehört: das Fach mit diesem Lernpfad. Ist es nicht zu finden, bleibt der Weg allein stehen.
#[component]
pub fn ZuPfad(id: i64) -> impl IntoView {
    let ort = RwSignal::new(None::<Option<String>>);
    spawn_local(async move {
        let r = hole::<Vec<FachKurz>>("/api/faecher").await;
        let name = r.as_ref().ok().and_then(|l| l.iter().find(|f| f.pfade.iter().any(|p| p.kurz.id == id)).map(|f| f.name.clone()));
        if r.is_ok() { let _ = meine().wert.try_set(Some(r)); }
        let _ = ort.try_set(Some(name));
    });
    move || match ort.get() {
        None => view! { <p class="leise" role="status">"Lädt …"</p> }.into_any(),
        Some(None) => view! { <crate::pfad::Seite id/> }.into_any(),
        Some(Some(name)) => view! { <Fach name reiter=String::new() pfad=id/> }.into_any(),
    }
}

/// Die frühere Lernseite eines Zettels: jetzt sein Fach.
#[component]
pub fn ZuZettel(id: i64) -> impl IntoView {
    lade::<LernStoff>(format!("/api/lernen/{id}")).zeige(move |s| view! { <Fach name=s.stand.fach.clone() reiter=String::new() pfad=s.pfad.map_or(0, |p| p.id) zettel=id/> })
}

// ── Leiste am PC ──────────────────────────────────────────────────────────

/// Links am großen Bildschirm, statt der Tabs. Auf kleinen blendet sie das Aussehen aus.
#[component]
pub fn Seitenleiste(pfad: RwSignal<Vec<String>>, neues: Signal<u32>) -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let admin = admin();
    // Beim Lesen bleibt das Fach markiert, in dessen Lernpfad der Lernzettel steckt.
    let hier = Memo::new(move |_| { let h = pfad.with(|p| (p.first().cloned().unwrap_or_default(), p.get(1).cloned().unwrap_or_default()));
        if h.0 == "fach" { let n = js_sys::decode_uri_component(&h.1).map_or(h.1, String::from); return (h.0, n); }
        match h.1.parse().ok().filter(|_| h.0 == "zettel").and_then(pfad_zu) { Some((n, _)) => ("fach".into(), n), None => h }
    });
    let ist = move |seiten: &'static [&'static str]| move || hier.with(|h| seiten.contains(&h.0.as_str())).then_some("page");
    view! { <nav class="seitenleiste" aria-label="Hauptmenü">
        <a class="seiten-marke" href="#/">"Lern-O-Mat"</a>
        {move || meine().wert.get().and_then(Result::ok).map(|l| l.into_iter().map(|f| { let n = f.name.clone(); view! { <a class=farbe(&f.name) href=adresse(&f.name, "pfad", 0) aria-current=move || hier.with(|h| h.0 == "fach" && h.1 == n).then_some("page")>{bild(&f.name)}<span>{f.name.clone()}</span>{f.prozent.map(|p| ring(Some(p)))}</a> } }).collect_view())}
        <hr/>
        <a href="#/" aria-current=ist(&["", "faecher", "zettel"])><Symbol name="stapel"/><span>"Alle Fächer"</span></a>
        <a href="#/termine" aria-current=ist(&["termine", "arbeiten"])><Symbol name="kalender"/><span>"Arbeiten"</span></a>
        <a href="#/chat" aria-current=ist(&["chat"])><Symbol name="chat"/><span>"Chat"</span></a>
        {admin.then(|| view! { <a href="#/neu" aria-current=ist(&["neu"])><Symbol name="plus"/><span>"Neuer Lernzettel"</span></a> })}
        <a class="unten" href="#/neues" aria-current=ist(&["neues"])><Symbol name="glocke"/><span>"Neuigkeiten"</span>{move || crate::anfragen::zahl(neues.get())}</a>
        <a href="#/profil" aria-current=ist(&["profil", "konto", "fortschritt", "admin"])><Avatar/><span>{move || wer.with(|w| w.as_ref().map(|i| i.name.clone()))}<small>"Profil und Einstellungen"</small></span></a>
    </nav> }
}

/// Der Kreis mit dem ersten Buchstaben des Namens.
#[component]
pub fn Avatar() -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    view! { <span class="avatar" aria-hidden="true">{move || wer.with(|w| w.as_ref().and_then(|i| i.name.chars().next()).map(|c| c.to_uppercase().to_string()))}</span> }
}

/// Der Stand aller Fächer in Prozent.
#[component]
pub fn Stand() -> impl IntoView {
    move || meine().wert.get().and_then(Result::ok).map(|l| l.into_iter().filter_map(|f| f.prozent.map(|p| (f.name, p))).collect::<Vec<_>>()).filter(|l| !l.is_empty()).map(|l| view! { <div class="zettel"><h2>"Deine Fächer"</h2><div class="ringe">
        {l.into_iter().map(|(n, p)| { let ziel = adresse(&n, "pfad", 0); view! { <a href=ziel>{ring(Some(p))}<span>{n}</span></a> } }).collect_view()}</div></div> })
}

/// Ob diese Seite gerade in der Ansicht nach Fächern steht und der Bildschirm Platz für drei Spalten hat.
pub fn breit() -> bool { window().match_media("(min-width:80rem)").ok().flatten().is_some_and(|m| m.matches()) }
