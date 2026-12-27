//! Anmelden, Zugang anfragen, Links einlösen und das eigene Profil.
use crate::{Wer, netz::*};
use gemeinsam::*;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Passwort zum Eintippen, auf Wunsch lesbar. Ohne Rechtschreibhilfe, weil manche Browser den Text dafür verschicken.
#[component]
fn PasswortFeld(id: &'static str, #[prop(optional)] neu: bool, wert: RwSignal<String>) -> impl IntoView {
    let lesbar = RwSignal::new(false);
    view! {
        <label for=id>{if neu { "Passwort (mindestens 8 Zeichen)" } else { "Passwort" }}</label>
        <div class="passwort">
            <input id=id type=move || if lesbar.get() { "text" } else { "password" } autocomplete=if neu { "new-password" } else { "current-password" }
                autocapitalize="none" prop:autocorrect=false spellcheck="false" required minlength=neu.then_some("8") bind:value=wert/>
            // Ohne mousedown bleibt der Cursor im Feld und die Tastatur am Handy offen.
            <button type="button" class="rund" aria-controls=id aria-label=move || if lesbar.get() { "Passwort verbergen" } else { "Passwort anzeigen" }
                on:mousedown=|ev| ev.prevent_default() on:click=move |_| lesbar.update(|l| *l = !*l)>{move || view! { <crate::glas::Symbol name=if lesbar.get() { "auge-zu" } else { "auge" }/> }}</button>
        </div>
    }
}

/// Die sechs Ziffern aus der Authenticator-App, auf Wunsch ein Ersatzcode mit Buchstaben.
#[component]
fn CodeFeld(wert: RwSignal<String>, #[prop(optional)] ohne_ersatz: bool) -> impl IntoView {
    let ersatz = RwSignal::new(false);
    let feld = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| { ersatz.track(); if let Some(f) = feld.get() { let _ = f.focus(); } });
    view! {
        <label for="code">{move || if ersatz.get() { "Ersatzcode" } else { "Code aus der Authenticator-App (6 Ziffern)" }}</label>
        <input id="code" class="code" node_ref=feld autocomplete="one-time-code" autocapitalize="characters" spellcheck="false" required maxlength="20"
            inputmode=move || if ersatz.get() { "text" } else { "numeric" } bind:value=wert/>
        {(!ohne_ersatz).then(|| view! { <button type="button" class="alt klein" on:click=move |_| { wert.set(String::new()); ersatz.update(|e| *e = !*e); }>{move || if ersatz.get() { "Code aus der App eingeben" } else { "Handy nicht da? Ersatzcode eingeben" }}</button> })}
    }
}

/// Anmelden mit Authenticator-App einrichten oder ausschalten. Nur beim Admin.
#[component]
fn ZweiterSchritt() -> impl IntoView {
    let stand = lade::<ZweiFaktor>("/api/zweifaktor");
    let (passwort, code, fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
    let neu = RwSignal::new(None::<ZweiFaktorNeu>);
    let codes = RwSignal::new(Vec::<String>::new());
    let kopiert = RwSignal::new(false);
    let fertig = move |r: Result<(), String>| { laeuft.set(false); code.set(String::new()); match r { Ok(()) => { passwort.set(String::new()); stand.neu(); } Err(e) => fehler.set(e) } };
    let los = move |ev: web_sys::SubmitEvent, was: u8| {
        ev.prevent_default();
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            fertig(match was {
                0 => sende("PUT", "/api/zweifaktor", &passwort.get_untracked()).await.map(|n| neu.set(Some(n))),
                1 => sende("POST", "/api/zweifaktor", &code.get_untracked()).await.map(|c| { codes.set(c); neu.set(None); }),
                _ => sende::<()>("DELETE", "/api/zweifaktor", &code.get_untracked()).await,
            });
        });
    };
    view! {
        <div class="zettel">
            <h2>"Anmelden mit Code"</h2>
            {move || if codes.with(|c| !c.is_empty()) { view! {
                <p><strong>"✓ Eingeschaltet."</strong> " Schreib dir diese Ersatzcodes auf. Du brauchst sie, wenn dein Handy weg ist. Jeder gilt einmal."</p>
                <ul class="ersatzcodes">{codes.get().into_iter().map(|c| view! { <li>{c}</li> }).collect_view()}</ul>
                <p class="warnung">"Du siehst sie nur jetzt. Bewahre sie nicht nur auf dem Handy auf."</p>
                <button class="alt" on:click=move |_| { let _ = window().navigator().clipboard().write_text(&codes.with_untracked(|c| c.join("\n"))); kopiert.set(true); }>{move || if kopiert.get() { "Kopiert ✓" } else { "Codes kopieren" }}</button>
                <button on:click=move |_| { codes.set(Vec::new()); kopiert.set(false); }>"Ich habe sie aufgeschrieben"</button>
            }.into_any() } else if let Some(n) = neu.get() { view! {
                <form on:submit=move |ev| los(ev, 1)>
                    <ol><li>"Öffne auf deinem Handy eine Authenticator-App. Beim iPhone geht auch die App „Passwörter“, sonst zum Beispiel Google Authenticator."</li>
                        <li>"Scanne damit dieses Bild."</li><li>"Gib die 6 Ziffern ein, die dann in der App stehen."</li></ol>
                    <img class="qr" src=n.bild alt="QR-Code für die Authenticator-App"/>
                    <a class="knopf alt" href=n.link>"Auf diesem Handy einrichten"</a>
                    <details><summary>"Schlüssel abtippen"</summary><p class="link">{n.schluessel}</p></details>
                    <CodeFeld wert=code ohne_ersatz=true/>
                    <p class="fehler" role="alert">{fehler}</p>
                    <button disabled=laeuft>"Einschalten"</button>
                    <button type="button" class="alt" on:click=move |_| { fehler.set(String::new()); neu.set(None); }>"Abbrechen"</button>
                </form>
            }.into_any() } else { stand.zeige(move |s| if s.an { view! {
                <p>"✓ Eingeschaltet. Beim Anmelden brauchst du dein Passwort und den Code aus der Authenticator-App."</p>
                <p class=if s.ersatz < 3 { "warnung" } else { "leise" }>{format!("Noch {} Ersatzcodes übrig.", s.ersatz)}{(s.ersatz < 3).then_some(" Schalte den Code aus und wieder ein, dann bekommst du neue.")}</p>
                <details><summary>"Ausschalten"</summary><form on:submit=move |ev| los(ev, 2)>
                    <CodeFeld wert=code/>
                    <p class="fehler" role="alert">{fehler}</p>
                    <button class="alt weg" disabled=laeuft>"Code ausschalten"</button>
                </form></details>
            }.into_any() } else { view! {
                <p>"Schützt dein Konto zusätzlich: Beim Anmelden brauchst du dann auch einen Code, der auf deinem Handy alle 30 Sekunden wechselt. Ein gestohlenes Passwort reicht nicht mehr."</p>
                <form on:submit=move |ev| los(ev, 0)>
                    <PasswortFeld id="passwort" wert=passwort/>
                    <p class="fehler" role="alert">{fehler}</p>
                    <button disabled=laeuft>"Einrichten"</button>
                </form>
            }.into_any() }).into_any() }}
        </div>
    }
}

#[component]
pub fn Anmelden() -> impl IntoView {
    let (code, mit_code) = (RwSignal::new(String::new()), RwSignal::new(false));
    let wer = expect_context::<Wer>().0;
    let (name, passwort, fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<Ich>("POST", "/api/anmelden", &Anmeldung { name: name.get_untracked(), passwort: passwort.get_untracked(), code: code.get_untracked() }).await {
                Ok(i) => wer.set(Some(i)),
                Err(e) if e == CODE_FEHLT => { mit_code.set(true); laeuft.set(false); }
                Err(e) => { fehler.set(e); laeuft.set(false); }
            }
        });
    };
    view! {
        <form class="zettel" on:submit=los>
            <h1>"Anmelden"</h1>
            <label for="name">"Name oder E-Mail"</label>
            <input id="name" autocomplete="username" autocapitalize="none" required bind:value=name/>
            <PasswortFeld id="passwort" wert=passwort/>
            {move || mit_code.get().then(|| view! { <CodeFeld wert=code/> })}
            <p class="fehler" role="alert">{fehler}</p>
            <button disabled=laeuft>"Anmelden"</button>
            <p class="leise">"Noch kein Konto? Öffne den Einladungslink aus deiner Klasse oder frag selbst an."</p>
            <a class="knopf alt" href="#/registrieren">"Zugang anfragen"</a>
        </form>
    }
}

fn auswahl(id: &'static str, name: &'static str, werte: Vec<(String, String)>, wert: RwSignal<String>) -> impl IntoView {
    view! { <label for=id>{name}</label><select id=id on:change=move |ev| wert.set(event_target_value(&ev))>
        {werte.into_iter().map(|(w, t)| { let da = wert.with_untracked(|x| *x == w); view! { <option value=w selected=da>{t}</option> } }).collect_view()}</select> }
}

/// Bundesland, Schulart und Klasse: Danach richten sich KI und Bildungsplan.
#[derive(Clone, Copy)]
pub struct SchulFelder { land: RwSignal<String>, art: RwSignal<String>, klasse: RwSignal<String> }

impl SchulFelder {
    pub fn neu(p: &Profil) -> Self { Self { land: RwSignal::new(p.land.clone()), art: RwSignal::new(p.schulart.clone()), klasse: RwSignal::new(p.klasse.map(|k| k.to_string()).unwrap_or_default()) } }
    /// Wie beim letzten Lernzettel, für die Formulare des Admins.
    pub fn gemerkt() -> Self {
        let p = Profil::default();
        Self::neu(&Profil { land: gemerkt("land").unwrap_or(p.land), schulart: gemerkt("schulart").unwrap_or(p.schulart), ..Default::default() })
    }
    pub fn schule(self) -> (String, String) { let s = (self.land.get_untracked(), self.art.get_untracked()); merke("land", &s.0); merke("schulart", &s.1); s }
    fn profil(self, thema: String, noten: Option<Notenschluessel>) -> Profil { Profil { noten, land: self.land.get_untracked(), schulart: self.art.get_untracked(), klasse: self.klasse.get_untracked().parse().ok(), thema } }
    pub fn ohne_klasse(self) -> impl IntoView {
        let l = |w: &[&str]| w.iter().map(|x| (x.to_string(), x.to_string())).collect::<Vec<_>>();
        view! { {auswahl("land", "Bundesland", l(LAENDER), self.land)}{auswahl("schulart", "Schulart", l(SCHULARTEN), self.art)} }
    }
    pub fn mit_klasse(self) -> impl IntoView {
        let klassen = [(String::new(), "Keine Angabe".to_string())].into_iter().chain((5..=13).map(|k| (k.to_string(), format!("Klasse {k}")))).collect();
        view! { {self.ohne_klasse()}{auswahl("meineklasse", "Klasse", klassen, self.klasse)} }
    }
}

#[component]
pub fn Registrieren() -> impl IntoView {
    let leer = || RwSignal::new(String::new());
    let (name, email, passwort, nachricht, fehler) = (leer(), leer(), leer(), leer(), leer());
    let (laeuft, gesendet) = (RwSignal::new(false), RwSignal::new(false));
    let schule = SchulFelder::neu(&Profil::default());
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            let r = Registrierung { name: name.get_untracked(), email: email.get_untracked(), passwort: passwort.get_untracked(), nachricht: nachricht.get_untracked(), profil: schule.profil(String::new(), None) };
            match sende::<()>("POST", "/api/registrieren", &r).await { Ok(()) => gesendet.set(true), Err(e) => fehler.set(e) }
            laeuft.set(false);
        });
    };
    move || if gesendet.get() { view! { <div class="zettel"><h1>"Anfrage gesendet ✓"</h1>
        <p>"Der Admin schaut sie sich an. Danach kannst du dich mit deinem Namen und deinem Passwort anmelden."</p>
        <p class="leise">"Hast du mit dieser E-Mail-Adresse schon ein Konto, bleibt alles, wie es ist. Passwort vergessen? Frag den Admin nach einem Link."</p>
        <a class="knopf" href="#/">"Zur Anmeldung"</a></div> }.into_any() } else { view! {
        <form class="zettel" on:submit=los>
            <h1>"Zugang anfragen"</h1>
            <p>"Der Admin prüft deine Anfrage und schaltet dich frei."</p>
            <label for="rname">"Dein Name oder Spitzname"</label>
            <input id="rname" autocomplete="username" required minlength="2" maxlength="30" bind:value=name/>
            <label for="remail">"E-Mail"</label>
            <input id="remail" type="email" autocomplete="email" required maxlength="200" bind:value=email/>
            <PasswortFeld id="rpasswort" neu=true wert=passwort/>
            {schule.mit_klasse()}
            <label for="rnachricht">"Nachricht an den Admin (freiwillig)"</label>
            <input id="rnachricht" maxlength="300" placeholder="Ich bin Kim aus der 10b" bind:value=nachricht/>
            <p class="leise">"Deine E-Mail-Adresse sieht nur der Admin. Wird die Anfrage abgelehnt, werden deine Angaben gelöscht."</p>
            <p class="fehler" role="alert">{fehler}</p>
            <button disabled=laeuft>"Anfrage senden"</button>
            <a class="knopf alt" href="#/">"Zurück zur Anmeldung"</a>
        </form> }.into_any() }
}

/// Ab wie viel Prozent es welche Note gibt: eine Vorlage oder selbst geändert.
#[component]
fn NotenFelder(n: RwSignal<Notenschluessel>) -> impl IntoView {
    const EIGENER: &str = "Eigener Notenschlüssel";
    let bekannt = Notenschluessel::vorlagen();
    let namen: Vec<String> = bekannt.iter().map(|v| v.name.clone()).chain([EIGENER.to_string()]).collect();
    let aendere = move |tu: &dyn Fn(&mut Notenschluessel)| n.update(|n| { tu(n); n.name = EIGENER.into(); });
    // Nur wenn sich die Zahl der Zeilen ändert, neu zeichnen, sonst verliert das Feld beim Tippen den Fokus.
    let zeilen = Memo::new(move |_| n.with(|n| n.noten.len()));
    view! {
        <label for="notenschluessel">"Notenschlüssel für deine Probearbeiten"</label>
        <select id="notenschluessel" prop:value=move || n.with(|n| n.name.clone()) on:change=move |ev| { let w = event_target_value(&ev); match bekannt.iter().find(|v| v.name == w) { Some(v) => n.set(v.clone()), None => aendere(&|_| ()) } }>
            {namen.into_iter().map(|w| { let da = n.with_untracked(|n| n.name == w); view! { <option value=w.clone() selected=da>{w.clone()}</option> } }).collect_view()}</select>
        <details class="noten"><summary>"Prozente ansehen und ändern"</summary>
            {move || (0..zeilen.get()).map(|i| view! { <div class="noten-zeile">
                <input aria-label=format!("Name der {}. Note", i + 1) maxlength="20" prop:value=move || n.with(|n| n.noten.get(i).map(|x| x.0.clone())) on:input=move |ev| { let w = event_target_value(&ev); aendere(&|n| if let Some(x) = n.noten.get_mut(i) { x.0.clone_from(&w) }) }/>
                <span>"ab"</span><input type="number" min="1" max="100" aria-label=format!("Prozent für die {}. Note", i + 1) prop:value=move || n.with(|n| n.noten.get(i).map(|x| x.1.to_string())) on:change=move |ev| { let w = event_target_value(&ev).parse().unwrap_or(0); aendere(&|n| if let Some(x) = n.noten.get_mut(i) { x.1 = w }) }/><span>"%"</span></div> }).collect_view()}
            <div class="noten-zeile"><input aria-label="Name der letzten Note" maxlength="20" prop:value=move || n.with(|n| n.sonst.clone()) on:input=move |ev| { let w = event_target_value(&ev); aendere(&|n| n.sonst.clone_from(&w)) }/><span>"darunter"</span></div>
            <button type="button" class="alt klein" disabled=move || { zeilen.get() >= 20 } on:click=move |_| aendere(&|n| { let p = n.noten.last().map_or(50, |x| x.1.saturating_sub(1).max(1)); n.noten.push((String::new(), p)) })>"Note hinzufügen"</button>
            <button type="button" class="alt klein" disabled=move || { zeilen.get() < 2 } on:click=move |_| aendere(&|n| { n.noten.pop(); })>"Letzte entfernen"</button>
        </details>
    }
}

#[component]
fn MeineSchule() -> impl IntoView {
    lade::<Profil>("/api/profil").zeige(|p| {
        let (schule, thema, stand) = (SchulFelder::neu(&p), RwSignal::new(p.thema.clone()), RwSignal::new(String::new()));
        let noten = RwSignal::new(p.noten.clone().unwrap_or_default());
        view! { <form class="zettel" on:submit=move |ev| { ev.prevent_default(); let p = schule.profil(thema.get_untracked(), Some(noten.get_untracked()).filter(|n| *n != Notenschluessel::default()));
            spawn_local(async move { let r = sende::<()>("PUT", "/api/profil", &p).await; let _ = stand.try_set(match r { Ok(()) => "Gespeichert ✓".into(), Err(e) => e }); }) }>
            <h2>"Meine Schule"</h2>
            <p class="leise">"Damit die KI im Chat passend antwortet."</p>
            {schule.mit_klasse()}
            <label for="thema">"Woran arbeitest du gerade? (Fach und Thema)"</label>
            <input id="thema" maxlength="120" placeholder="Biologie: Zellatmung" bind:value=thema/>
            <NotenFelder n=noten/>
            <button>"Speichern"</button><span class="leise" role="status">{stand}</span>
        </form> }
    })
}

#[component]
pub fn Link(token: String) -> impl IntoView {
    let info = lade::<LinkInfo>(format!("/api/link/{token}"));
    let wer = expect_context::<Wer>().0;
    let token = StoredValue::new(token);
    info.zeige(move |i| {
        let freischalten = i.art == LinkArt::Einladung;
        let liste = i.zettel.clone();
        let zettel = move || (!liste.is_empty()).then(|| view! { <p>"Damit bekommst du diese Lernzettel:"</p><ul>{liste.iter().map(|z| view! { <li>{z.clone()}</li> }).collect_view()}</ul> });
        let (dazu, hat_konto) = (RwSignal::new(String::new()), RwSignal::new(false));
        let i = StoredValue::new(i);
        let form = move || { let i = i.get_value();
        let neu = i.art != LinkArt::Passwort;
        let (code, mit_code) = (RwSignal::new(String::new()), RwSignal::new(false));
        let (name, passwort, fehler, laeuft) = (RwSignal::new(i.name.clone()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
        let los = move |ev: web_sys::SubmitEvent| {
            ev.prevent_default();
            laeuft.set(true);
            fehler.set(String::new());
            spawn_local(async move {
                match sende::<Ich>("POST", "/api/link", &MitLink { link: token.get_value(), name: name.get_untracked(), passwort: passwort.get_untracked(), code: code.get_untracked() }).await {
                    Err(e) if e == CODE_FEHLT => { mit_code.set(true); laeuft.set(false); }
                    Ok(i) => { wer.set(Some(i)); gehe("/"); }
                    Err(e) => { fehler.set(e); laeuft.set(false); }
                }
            });
        };
        view! {
            <form class="zettel" on:submit=los>
                <h1>{match i.art { LinkArt::Einladung => "Willkommen!", LinkArt::Einrichtung => "Admin-Konto anlegen", LinkArt::Passwort => "Neues Passwort" }}</h1>
                {if neu { view! {
                    <label for="name">"Dein Name oder Spitzname"</label>
                    <input id="name" autocomplete="username" required minlength="2" maxlength="30" bind:value=name/>
                    <p class="leise">"Damit meldest du dich später an."</p>
                }.into_any() } else { view! { <p>"Für: " <strong>{i.name.clone()}</strong></p> }.into_any() }}
                <PasswortFeld id="passwort" neu=true wert=passwort/>
                {move || mit_code.get().then(|| view! { <CodeFeld wert=code/> })}
                <p class="fehler" role="alert">{fehler}</p>
                <button disabled=laeuft>{if neu { "Konto anlegen" } else { "Speichern" }}</button>
                {freischalten.then(|| view! { <button type="button" class="alt" on:click=move |_| hat_konto.set(true)>"Ich habe schon ein Konto"</button> })}
            </form>
        } };
        let ich = Memo::new(move |_| wer.with(|w| w.as_ref().map(|i| i.name.clone())));
        move || match (freischalten, ich.get(), hat_konto.get()) {
            (true, Some(name), _) => view! { <div class="zettel">
                <h1>"Lernzettel freischalten"</h1>
                <p>"Du bist angemeldet als " <strong>{name}</strong> "."</p>
                {zettel()}
                <p class="fehler" role="alert">{dazu}</p>
                <button on:click=move |_| spawn_local(async move { match sende::<()>("POST", &format!("/api/link/{}", token.get_value()), &()).await { Ok(()) => gehe("/zettel"), Err(e) => dazu.set(e) } })>"Freischalten"</button>
            </div> }.into_any(),
            (true, None, true) => view! { <Anmelden/> }.into_any(),
            _ => view! { {zettel()} {form()} }.into_any(),
        }
    })
}

fn link_adresse(token: &str) -> String { format!("{}/#/link/{token}", window().location().origin().unwrap_or_default()) }

#[component]
pub fn ZeigeLink(link: String) -> impl IntoView {
    let kopiert = RwSignal::new(false);
    let a = StoredValue::new(link_adresse(&link));
    view! {
        <p class="link">{a.get_value()}</p>
        <button class="alt klein" on:click=move |_| { let _ = window().navigator().clipboard().write_text(&a.get_value()); kopiert.set(true); }>
            {move || if kopiert.get() { "Kopiert ✓" } else { "Link kopieren" }}
        </button>
        <p class="leise">"Der Link wird nur jetzt angezeigt."</p>
    }
}

/// Knopf, der erst beim zweiten Tippen handelt.
#[component]
pub fn Sicher(text: &'static str, #[prop(default = "Wirklich?")] frage: &'static str, #[prop(default = "alt klein weg")] klasse: &'static str, #[prop(into)] tu: Callback<()>) -> impl IntoView {
    let sicher = RwSignal::new(false);
    view! { <button type="button" class=klasse on:click=move |_| if sicher.get() { sicher.set(false); tu.run(()) } else { sicher.set(true) }>{move || if sicher.get() { frage } else { text }}</button> }
}

#[component]
pub fn Verwaltung(admin: bool) -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let stil = expect_context::<crate::glas::Stil>();
    let gesperrt = vorschau().is_some();
    let abmelden = move |_| spawn_local(async move { let _ = sende::<()>("POST", "/api/abmelden", &()).await; crate::chat::vergiss_offene_frage(); wer.set(None); gehe("/"); });
    view! {
        <div class="zettel">
            <h1>"Profil"</h1>
            <p>"Angemeldet als " <strong>{move || wer.get().map(|i| i.name)}</strong></p>
            {move || crate::gestaltung::nach_faechern().then(|| view! { <a class="knopf alt" href="#/fortschritt">"Dein Fortschritt"</a> })}
            <button class="alt" on:click=move |_| stil.blatt.set(true)>"Aussehen und Schriftgröße"</button>
            <button class="alt" disabled=gesperrt on:click=abmelden>"Abmelden"</button>
            {gesperrt.then(|| view! { <p class="leise">"In der Vorschau ausgeschaltet."</p> })}
        </div>
        <crate::erinnern::Erinnerung/>
        {admin.then(|| view! { <div class="zettel"><h2>"Verwaltung"</h2><p>"Anfragen, Gruppen, Freigaben, Links, KI und Sicherung."</p><a class="knopf" href="#/admin">"Verwaltung öffnen"</a><a class="knopf alt" href="#/admin/wuensche">"Lernzettel-Anfragen"</a></div> })}
        {admin.then(|| view! { <crate::gestaltung::AnsichtWahl/> <ZweiterSchritt/> })}
        {(!admin).then(|| view! { <crate::anfragen::Einstieg/> })}
        <MeineSchule/>
    }
}
