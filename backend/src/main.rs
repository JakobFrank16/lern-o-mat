//! Lern-O-Mat: Server mit eingebettetem Frontend.
mod erinnerung;
mod malen;
mod sicherung;
mod abschrift;
mod anbieter;
mod anfragen;
mod api;
mod arbeit;
mod auth;
mod bearbeiten;
mod bilder;
mod chat;
mod db;
mod durchgang;
mod export;
mod fehlerheft;
mod freigabe;
mod internet;
mod ki;
mod koppeln;
mod lernen;
mod meldung;
mod migrationen;
mod muster;
mod pdf;
mod pfad;
mod post;
mod pruefung;
mod quellen;
mod runde;
mod schreiben;
mod stand;
mod steller;
mod termine;
mod themen;
#[cfg(test)]
mod tests;
mod training;
mod verwaltung;
mod vorschau;
mod zweifaktor;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, post, put};
use axum::{Json, Router};
use std::path::PathBuf;
use base64::Engine;
use sha2::Digest;
use std::sync::{Arc, LazyLock};

pub struct Innen {
    pub db: Arc<db::Db>,
    pub ki: anbieter::Ki,
    pub netz: quellen::Netz,
    /// None: E-Mails sind nicht eingerichtet.
    pub post: Option<post::Post>,
    pub pruefer: pruefung::Pruefer,
    pub daten: PathBuf,
    /// Weckt die KI-Aufträge.
    pub neues: tokio::sync::Notify,
    /// Weckt den Chat.
    pub chat: tokio::sync::Notify,
    pub bremse: auth::Bremse,
    pub zaehler: auth::Zaehler,
    pub rechnen: tokio::sync::Semaphore,
    pub leerer_hash: String,
    /// Cookies nur über HTTPS.
    pub sicher: bool,
    /// Sekunden bis zum nächsten Versuch, wenn die KI nicht da ist.
    pub pause: u64,
    /// Die gerade geöffnete Vorschau der Nutzeransicht.
    pub vorschau: std::sync::Mutex<Option<Arc<vorschau::Buehne>>>,
    /// Offener Code, mit dem sich ein PC verbindet.
    pub koppler: koppeln::Koppler,
    /// Dasselbe für den PC, der die Sicherung abholt, und immer nur eine Sicherung zugleich.
    pub sicherer: koppeln::Koppler,
    pub sichern: tokio::sync::Semaphore,
}

pub type Mitte = Arc<Innen>;

impl Innen {
    pub fn fotos(&self) -> PathBuf { self.daten.join("fotos") }
}

#[derive(Debug)]
pub struct Fehler(pub StatusCode, pub String);
pub type R<T> = Result<T, Fehler>;

impl Fehler {
    pub fn eingabe(s: &str) -> Self { Self(StatusCode::BAD_REQUEST, s.into()) }
    pub fn fehlt() -> Self { Self(StatusCode::NOT_FOUND, "Das gibt es nicht (mehr).".into()) }
    pub fn anmelden() -> Self { Self(StatusCode::UNAUTHORIZED, "Bitte melde dich an.".into()) }
    pub fn intern(was: &str) -> Self { Self(StatusCode::INTERNAL_SERVER_ERROR, format!("Interner Fehler: {was}")) }
}

impl From<rusqlite::Error> for Fehler {
    fn from(f: rusqlite::Error) -> Self { eprintln!("Datenbank: {f}"); Self::intern("Datenbank") }
}

impl IntoResponse for Fehler {
    fn into_response(self) -> Response { (self.0, Json(serde_json::json!({"fehler": self.1}))).into_response() }
}

#[derive(rust_embed::RustEmbed)]
#[folder = "../frontend/dist"]
struct Seiten;

async fn seite(uri: Uri) -> Response {
    let pfad = uri.path().trim_start_matches('/');
    let (name, datei) = match Seiten::get(pfad).filter(|_| !pfad.is_empty()) {
        Some(d) => (pfad, d),
        None if pfad.contains('.') => return StatusCode::NOT_FOUND.into_response(),
        None => match Seiten::get("index.html") { Some(d) => ("index.html", d), None => return (StatusCode::NOT_FOUND, "Frontend fehlt: make frontend").into_response() },
    };
    // Dateien mit Prüfsumme oder Fassung im Namen ändern sich nie, alles andere wird jedes Mal geprüft.
    let fest = name.starts_with("frontend-") || name.starts_with("stil-") || name.starts_with("geraet-ki/") || name.starts_with("pdf-leser/");
    let puffer = if fest { "public, max-age=31536000, immutable" } else { "no-cache" };
    ([(header::CONTENT_TYPE, datei.metadata.mimetype().to_string()), (header::CACHE_CONTROL, puffer.to_string())], datei.data).into_response()
}

/// Verbindungen gehen nur zum eigenen Server und zu Hugging Face, wo die Modelldateien der KI auf dem Gerät liegen (geraet-ki.js).
/// Erlaubt an Skripten nur eigene Dateien und das eine eingebettete, das Trunk zum Starten in die Seite schreibt, erkannt an seiner Prüfsumme.
fn inhaltsregeln(index: &str) -> String {
    let skript = regex::Regex::new(r"(?s)<script(?:\s[^>]*)?>(.*?)</script>").unwrap();
    let summen: String = skript.captures_iter(index).filter(|c| !c[1].trim().is_empty()).map(|c| format!(" 'sha256-{}'", base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(c[1].as_bytes())))).collect();
    format!("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'{summen}; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self' https://huggingface.co https://*.hf.co; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'")
}
static REGELN: LazyLock<HeaderValue> = LazyLock::new(|| {
    let index = Seiten::get("index.html").map(|d| String::from_utf8_lossy(&d.data).into_owned()).unwrap_or_default();
    HeaderValue::from_str(&inhaltsregeln(&index)).expect("nur ASCII")
});

/// Ändernde Anfragen nur von der eigenen Seite; dazu Schutz-Kopfzeilen.
async fn schutz(State(m): State<Mitte>, anfrage: Request, weiter: Next) -> Response {
    let fremd = !matches!(*anfrage.method(), Method::GET | Method::HEAD)
        && anfrage.headers().get("sec-fetch-site").is_some_and(|v| v != "same-origin" && v != "none");
    if fremd { return Fehler(StatusCode::FORBIDDEN, "Anfrage von fremder Seite.".into()).into_response(); }
    let api = ["/api/", "/vorschau/"].iter().any(|w| anfrage.uri().path().starts_with(w));
    let mut r = weiter.run(anfrage).await;
    let h = r.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert("content-security-policy", REGELN.clone());
    // Ein Jahr lang nur noch verschlüsselt, auch wenn jemand die Adresse ohne https eintippt.
    if m.sicher { h.insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000")); }
    if api { h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store")); }
    r
}

/// Ohne Anmeldung nimmt der Server nur Kleines an, Großes nur, wo Bilder ankommen. Sonst füllen ein paar Anfragen den Speicher.
const KLEIN: usize = 16_000;
const NORMAL: usize = 1_000_000;
const BILD: usize = 6_000_000;

pub fn wege(m: Mitte) -> Router {
    let bild = || DefaultBodyLimit::max(BILD);
    let klein = || DefaultBodyLimit::max(KLEIN);
    Router::new()
        .route("/api/gesund", get(|| async { "ok" }))
        .route("/api/ich", get(auth::ich))
        .route("/api/anmelden", post(auth::anmelden).layer(klein()))
        .route("/api/zweifaktor", get(zweifaktor::stand).put(zweifaktor::beginne).post(zweifaktor::bestaetige).delete(zweifaktor::schalte_aus))
        .route("/api/abmelden", post(auth::abmelden))
        .route("/api/link", post(auth::link_nutzen).layer(klein()))
        .route("/api/link/{token}", get(auth::link_info).post(auth::link_dazu))
        .route("/api/einladungen", get(auth::einladungen).post(auth::einladen))
        .route("/api/einladungen/{id}", delete(auth::einladung_sperren).put(auth::einladung_zettel))
        .route("/api/konten", get(auth::konten))
        .route("/api/konten/{id}", delete(auth::konto_loeschen))
        .route("/api/konten/{id}/passwort", post(auth::passwort_link))
        .route("/api/konten/{id}/anfrage", post(verwaltung::entscheide))
        .route("/api/konten/{id}/gesperrt", put(verwaltung::sperre))
        .route("/api/registrieren", post(verwaltung::registrieren).layer(klein()))
        .route("/api/profil", get(verwaltung::profil).put(verwaltung::profil_setzen))
        .route("/api/gruppen", get(verwaltung::gruppen).post(verwaltung::gruppe_neu))
        .route("/api/gruppen/{id}", put(verwaltung::gruppe_umbenennen).delete(verwaltung::gruppe_weg))
        .route("/api/gruppen/{id}/nutzer", put(verwaltung::gruppe_nutzer))
        .route("/api/freigaben", get(verwaltung::freigaben).post(verwaltung::freigabe_neu))
        .route("/api/freigaben/{id}", delete(verwaltung::freigabe_zurueck))
        .route("/api/einladungen/{id}/zettel/{zettel}", delete(verwaltung::link_zettel_weg))
        .route("/api/ki", get(api::ki_status))
        .route("/api/ki/pcs", get(koppeln::liste).post(koppeln::neuer_code))
        .route("/api/ki/pcs/{id}", delete(koppeln::trenne))
        .route("/api/ki/verbinden", post(koppeln::einloesen).layer(klein()))
        .route("/api/ki/malen", put(malen::setzen))
        .route("/api/sicherung", get(sicherung::stand).post(sicherung::einrichten).delete(sicherung::trennen))
        .route("/api/sicherung/verbinden", post(sicherung::verbinden).layer(klein()))
        .route("/api/sicherung/datei", get(sicherung::datei))
        .route("/api/sicherung/fertig", post(sicherung::fertig).layer(klein()))
        .route("/api/erinnerung", get(erinnerung::text))
        .route("/api/erinnerungen", get(erinnerung::stand).put(erinnerung::setzen).post(erinnerung::probe).delete(erinnerung::aus))
        .route("/api/ki/schreiber", put(api::schreiber_setzen))
        .route("/api/ki/hinweis", get(api::ki_hinweis))
        .route("/api/vorhaben", get(api::vorhaben_liste).post(api::vorhaben_neu))
        .route("/api/vorhaben/{id}", get(api::vorhaben_eins).delete(api::vorhaben_weg))
        .route("/api/vorhaben/{id}/foto", post(api::foto).layer(bild()))
        .route("/api/vorhaben/{id}/hochgeladen", post(api::hochgeladen))
        .route("/api/vorhaben/{id}/geprueft", post(api::geprueft))
        .route("/api/vorhaben/{id}/themen", post(api::themen_fertig))
        .route("/api/vorhaben/{id}/nochmal", post(api::nochmal))
        .route("/api/themenliste", post(api::themenliste).layer(bild()))
        .route("/api/themenliste/{id}", get(api::themenliste_stand))
        .route("/api/neues", get(anfragen::neues))
        .route("/api/anfragen", get(anfragen::liste).post(anfragen::neu))
        .route("/api/anfragen/material", post(anfragen::material).layer(bild()))
        .route("/api/anfragen/material/{id}", get(anfragen::material_zeigen))
        .route("/api/anfragen/{id}", get(anfragen::eins))
        .route("/api/anfragen/{id}/nachricht", post(anfragen::nachricht))
        .route("/api/anfragen/{id}/gelesen", put(anfragen::gelesen))
        .route("/api/anfragen/{id}/stand", put(anfragen::stand))
        .route("/api/anfragen/{id}/zettel", put(anfragen::verknuepfe))
        .route("/api/anfragen/{id}/erstellen", post(anfragen::erstellen))
        .route("/api/seiten", get(api::seiten))
        .route("/api/seiten/{id}", put(api::seite_aendern).delete(api::seite_weg))
        .route("/api/stimmt", post(api::stimmt))
        .route("/api/werk", get(api::werk).put(api::werk_setzen))
        .route("/api/zettel", get(api::zettel_liste))
        .route("/api/zettel/{id}", get(api::zettel_eins).delete(api::zettel_weg))
        .route("/api/kapitel/{id}/{art}/{schritt}", delete(api::zusatz_weg))
        .route("/api/bild/{id}", get(bilder::zeige))
        .route("/api/zettel/{id}/bilder", get(bilder::stand))
        .route("/api/kapitel/{id}/bild", post(bilder::hochladen).layer(bild()))
        .route("/api/bild/{id}/anderes", post(bilder::anderes))
        .route("/api/bild/{id}/punkte", put(bilder::punkte))
        .route("/api/bildvorschlaege/{id}", post(bilder::nehmen).delete(bilder::ablehnen))
        .route("/api/kapitel/{id}/ueben/{nr}", post(runde::aus_darstellung))
        .route("/api/kapitel/{id}", put(bearbeiten::kapitel))
        .route("/api/kapitel/{id}/laenge", post(api::laenge))
        .route("/api/kapitel/{id}/versionen", get(bearbeiten::versionen))
        .route("/api/kapitel/{id}/versionen/{version}", post(bearbeiten::zurueckholen))
        .route("/api/hilfe/{id}/{frage}", get(bearbeiten::hilfe))
        .route("/api/zettel/{id}/titel", put(api::umbenennen))
        .route("/api/zettel/{id}/freigabe", get(freigabe::zeige).put(api::freigeben).post(freigabe::setze).delete(freigabe::beende))
        .route("/api/zettel/{id}/export", get(api::export))
        .route("/api/zettel/{id}/grafiken", post(api::grafiken_neu))
        .route("/api/fortschritt", get(api::fortschritt))
        .route("/api/antwort", post(api::antwort))
        .route("/api/probearbeiten/{id}", get(bearbeiten::probe).put(bearbeiten::probe_aendern).delete(bearbeiten::probe_weg))
        .route("/api/probearbeiten/{id}/start", post(arbeit::start))
        .route("/api/bearbeitungen/{id}", get(arbeit::eine))
        .route("/api/arbeiten", get(arbeit::alle).post(arbeit::neu))
        .route("/api/arbeiten/{id}", delete(arbeit::weg))
        .route("/api/arbeitswuensche/{id}", delete(arbeit::wunsch_weg))
        .route("/api/lernstand", get(stand::alles))
        .route("/api/lernstand/{id}", get(stand::eins))
        .route("/api/runden", post(runde::neu))
        .route("/api/runden/{id}", get(runde::eins))
        .route("/api/runden/{id}/antwort", post(runde::antwort))
        .route("/api/runden/{id}/selbst", post(runde::selbst))
        .route("/api/runden/{id}/fehler", post(runde::fehler))
        .route("/api/kapitel/{id}/quizfragen", get(runde::vorrat).post(runde::vorrat_mehr))
        .route("/api/quizfragen/{id}", put(runde::vorrat_aendern).delete(runde::vorrat_weg))
        .route("/api/bearbeitungen/{id}/beginnen", post(arbeit::beginnen))
        .route("/api/bearbeitungen/{id}/antworten", put(arbeit::antworten))
        .route("/api/bearbeitungen/{id}/abgeben", post(arbeit::abgeben))
        .route("/api/bearbeitungen/{id}/korrektur", post(arbeit::korrektur))
        .route("/api/bearbeitungen/{id}/punkte", put(arbeit::punkte))
        .route("/api/bearbeitungen/{id}/pdf", get(arbeit::pdf))
        .route("/api/bearbeitungen/{id}/abschrift", get(abschrift::stand).post(abschrift::hochladen).delete(abschrift::abbrechen).layer(bild()))
        .route("/api/bearbeitungen/{id}/abschrift/uebernehmen", post(abschrift::uebernehmen))
        .route("/api/lernen", get(lernen::liste))
        .route("/api/lernen/{id}", get(lernen::eins))
        .route("/api/pfade", get(pfad::pfade).post(pfad::pfad_neu))
        .route("/api/pfade/themen", get(pfad::themen))
        .route("/api/pfade/entwurf", post(pfad::entwurf))
        .route("/api/pfade/{id}", get(pfad::pfad_eins).put(pfad::pfad_aendern).delete(pfad::pfad_weg))
        .route("/api/pfade/{id}/probe", post(pfad::pfad_probe))
        .route("/api/pfade/{id}/durchgang", post(durchgang::oeffne))
        .route("/api/pfade/{id}/antwort", post(durchgang::antworte))
        .route("/api/pfade/{id}/station", post(durchgang::schliesse))
        .route("/api/heute", get(termine::uebersicht))
        .route("/api/faecher", get(termine::faecher))
        .route("/api/termine", post(termine::neu))
        .route("/api/termine/{id}", put(termine::aendern).delete(termine::weg))
        .route("/api/fehlerheft", get(fehlerheft::liste).post(fehlerheft::ueben))
        .route("/api/meldungen", get(meldung::liste).post(meldung::neu))
        .route("/api/meldungen/{id}", delete(meldung::erledigt))
        .route("/api/meldungen/{id}/aufgabe", delete(meldung::aufgabe_weg))
        .route("/api/vokabeln", get(training::alle).post(training::neu))
        .route("/api/vokabeln/{id}", get(training::eine).put(training::aendern).delete(training::weg))
        .route("/api/vokabeln/{id}/runde", get(training::runde))
        .route("/api/vokabeln/{id}/antwort", post(training::antwort))
        .route("/api/texte", get(schreiben::alle).post(schreiben::neu))
        .route("/api/texte/{id}", put(schreiben::aendern).delete(schreiben::weg))
        .route("/api/texte/{id}/rueckmeldung", post(schreiben::rueckmeldung))
        .route("/api/rechnen", get(training::rechenstand).post(training::gerechnet))
        .route("/api/chats", get(chat::liste).post(chat::neu))
        .route("/api/chats/{id}", get(chat::eins).post(chat::sende).put(chat::aendere).delete(chat::weg))
        .route("/api/chats/{id}/letzte", get(chat::letzte))
        .route("/api/chats/{id}/stoff", get(chat::stoff))
        .route("/api/chats/{id}/einfuegen", post(chat::einfuegen))
        .route("/api/chats/{id}/bild", post(chat::bild).layer(bild()))
        .route("/api/chatbild/{id}", get(chat::bild_zeigen))
        .route("/api/gestaltung", get(vorschau::gestaltung).put(vorschau::gestaltung_setzen))
        .route("/api/vorschau", get(vorschau::personen).post(vorschau::starte).delete(vorschau::beende))
        .route("/vorschau/{nr}/{*rest}", any(vorschau::weiter))
        .route("/api/{*rest}", get(|State(_): State<Mitte>| async { Fehler::fehlt() }))
        .fallback(get(seite))
        .layer(DefaultBodyLimit::max(NORMAL))
        .layer(middleware::from_fn_with_state(m.clone(), schutz))
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(m)
}

pub fn umgebung(name: &str, sonst: &str) -> String { std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| sonst.into()) }

/// Geheimnisse dürfen auch in einer Datei stehen (NAME_DATEI).
pub fn geheim(name: &str) -> String {
    let datei = umgebung(&format!("{name}_DATEI"), "");
    if datei.is_empty() { return umgebung(name, ""); }
    std::fs::read_to_string(&datei).map(|s| s.trim().to_string()).unwrap_or_else(|e| { eprintln!("{datei}: {e}"); String::new() })
}

#[tokio::main]
async fn main() {
    // Zuerst: Dafür braucht es keine Datenbank.
    if let [_, was, datei, ziel] = &std::env::args().collect::<Vec<_>>()[..] && was == "sicherung-oeffnen" {
        eprintln!("Wiederherstellungscode eintippen und Enter drücken:");
        let mut code = String::new();
        let _ = std::io::stdin().read_line(&mut code);
        match sicherung::oeffne(std::path::Path::new(datei), std::path::Path::new(ziel), &code) { Ok(()) => println!("Fertig: {ziel}"), Err(f) => { eprintln!("{f}"); std::process::exit(1); } }
        return;
    }
    let daten = PathBuf::from(umgebung("DATEN_DIR", "daten"));
    std::fs::create_dir_all(daten.join("fotos")).expect("Datenordner anlegen");
    let db = Arc::new(db::Db::oeffne(&daten.join("lern-o-mat.db")).expect("Datenbank öffnen"));
    if let [_, was, name] = &std::env::args().collect::<Vec<_>>()[..] && was == "zweifaktor-aus" {
        match zweifaktor::notausgang(&db, name) { Ok(()) => println!("Der Code ist ausgeschaltet. {name} meldet sich nur mit dem Passwort an."), Err(f) => { eprintln!("{f}"); std::process::exit(1); } }
        return;
    }
    vorschau::aufraeumen(&daten);
    sicherung::aufraeumen(&daten.join("sicherung"));
    let adresse_von = |name: &str, sonst: &str| umgebung(name, sonst).trim_end_matches('/').to_string();
    let lokal = Some(anbieter::Anbieter { art: anbieter::Art::Connector, url: adresse_von("KI_URL", ""), token: geheim("KI_TOKEN"), geraet: geheim("KI_GERAETE_TOKEN"), modell: umgebung("KI_MODELL", "ollama/lern-o-mat-vl:8b") }).filter(|a| !a.url.is_empty());
    // Ohne Schlüssel geht nichts in die Cloud.
    let cloud = anbieter::Anbieter::cloud(geheim);
    let m: Mitte = Arc::new(Innen {
        ki: anbieter::Ki {
            client: reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(10)).timeout(std::time::Duration::from_secs(900)).build().unwrap(),
            lokal,
            cloud,
            claude_je_tag: umgebung("CLAUDE_JE_TAG", "10").parse().expect("CLAUDE_JE_TAG ist keine Zahl"),
            hefte_in_cloud: umgebung("MISTRAL_HEFTE", "0") == "1",
            tagesgrenze: umgebung("MISTRAL_TOKEN_JE_TAG", "1000000").parse().expect("MISTRAL_TOKEN_JE_TAG ist keine Zahl"),
            plaetze: tokio::sync::Semaphore::new(anbieter::ZUGLEICH),
            leer_bis: Default::default(),
            db: db.clone(),
            vorrang: Default::default(),
            benutzt: Default::default(),
        },
        db,
        netz: quellen::Netz::neu(None),
        post: post::Post::aus_umgebung(),
        pruefer: pruefung::Pruefer::lade(&PathBuf::from(umgebung("WOERTERBUCH_DIR", "woerterbuch"))),
        daten,
        neues: tokio::sync::Notify::new(),
        chat: tokio::sync::Notify::new(),
        bremse: Default::default(),
        zaehler: Default::default(),
        rechnen: tokio::sync::Semaphore::new(2),
        leerer_hash: "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        sicher: umgebung("COOKIE_SICHER", "0") == "1",
        pause: umgebung("KI_PAUSE", "20").parse().unwrap_or(20),
        vorschau: Default::default(),
        koppler: Default::default(),
        sicherer: Default::default(),
        sichern: tokio::sync::Semaphore::new(1),
    });
    let adresse = format!("{}:{}", umgebung("HOST", "127.0.0.1"), umgebung("PORT", "3005"));
    if let Ok(Some(l)) = auth::einrichtungslink(&m) {
        println!("Noch kein Admin. Konto anlegen (24 Stunden gültig): {}/#/link/{l}", umgebung("BASIS_URL", &format!("http://{adresse}")));
    }
    tokio::spawn(ki::arbeite(m.clone()));
    tokio::spawn(chat::arbeite(m.clone()));
    tokio::spawn(erinnerung::arbeite(m.clone()));
    let horcher = tokio::net::TcpListener::bind(&adresse).await.expect("Adresse belegt");
    println!("Lern-O-Mat läuft auf http://{adresse}");
    let ende = async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    };
    axum::serve(horcher, wege(m)).with_graceful_shutdown(ende).await.unwrap();
}
