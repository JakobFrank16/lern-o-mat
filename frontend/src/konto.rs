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

#[component]
pub fn Anmelden() -> impl IntoView {
    let wer = expect_context::<Wer>().0;
    let (name, passwort, fehler, laeuft) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
    let los = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        laeuft.set(true);
        fehler.set(String::new());
        spawn_local(async move {
            match sende::<Ich>("POST", "/api/anmelden", &Anmeldung { name: name.get_untracked(), passwort: passwort.get_untracked() }).await {
                Ok(i) => wer.set(Some(i)),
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
    fn profil(self, thema: String) -> Profil { Profil { land: self.land.get_untracked(), schulart: self.art.get_untracked(), klasse: self.klasse.get_untracked().parse().ok(), thema } }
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
            let r = Registrierung { name: name.get_untracked(), email: email.get_untracked(), passwort: passwort.get_untracked(), nachricht: nachricht.get_untracked(), profil: schule.profil(String::new()) };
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

#[component]
fn MeineSchule() -> impl IntoView {
    lade::<Profil>("/api/profil").zeige(|p| {
        let (schule, thema, stand) = (SchulFelder::neu(&p), RwSignal::new(p.thema.clone()), RwSignal::new(String::new()));
        view! { <form class="zettel" on:submit=move |ev| { ev.prevent_default(); let p = schule.profil(thema.get_untracked());
            spawn_local(async move { let r = sende::<()>("PUT", "/api/profil", &p).await; let _ = stand.try_set(match r { Ok(()) => "Gespeichert ✓".into(), Err(e) => e }); }) }>
            <h2>"Meine Schule"</h2>
            <p class="leise">"Damit die KI im Chat passend antwortet."</p>
            {schule.mit_klasse()}
            <label for="thema">"Woran arbeitest du gerade? (Fach und Thema)"</label>
            <input id="thema" maxlength="120" placeholder="Biologie: Zellatmung" bind:value=thema/>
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
        let (name, passwort, fehler, laeuft) = (RwSignal::new(i.name.clone()), RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(false));
        let los = move |ev: web_sys::SubmitEvent| {
            ev.prevent_default();
            laeuft.set(true);
            fehler.set(String::new());
            spawn_local(async move {
                match sende::<Ich>("POST", "/api/link", &MitLink { link: token.get_value(), name: name.get_untracked(), passwort: passwort.get_untracked() }).await {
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
            <button class="alt" on:click=move |_| stil.blatt.set(true)>"Aussehen und Schriftgröße"</button>
            <button class="alt" disabled=gesperrt on:click=abmelden>"Abmelden"</button>
            {gesperrt.then(|| view! { <p class="leise">"In der Vorschau ausgeschaltet."</p> })}
        </div>
        {admin.then(|| view! { <div class="zettel"><h2>"Verwaltung"</h2><p>"Anfragen, Gruppen, Freigaben, Links und KI."</p><a class="knopf" href="#/admin">"Verwaltung öffnen"</a><a class="knopf alt" href="#/admin/wuensche">"Lernzettel-Anfragen"</a></div> })}
        {(!admin).then(|| view! { <crate::anfragen::Einstieg/> })}
        <MeineSchule/>
    }
}
