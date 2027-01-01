//! Zentrale Anbindung an KI-Anbieter. Alle KI-Funktionen gehen hier durch; ein neuer Anbieter braucht nur eine neue `Art`.
//!
//! Ohne Angabe gilt eine Anfrage als Heftinhalt und bleibt auf dem eigenen KI-Rechner. In die Cloud geht nur,
//! was `mit(…, false, …)` ausdrücklich freigibt, und nie ein Bild, außer der Betreiber hat es mit `MISTRAL_HEFTE=1` erlaubt.
use crate::db::{Db, jetzt};
use crate::ki::NUR_JSON;
use gemeinsam::Schreiber;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// Gleichzeitige Anfragen an die Cloud; der eigene KI-Rechner arbeitet nacheinander.
pub const ZUGLEICH: usize = 4;
const TAG: i64 = 86400;

#[derive(Debug, PartialEq)]
pub enum KiFehler {
    /// Anbieter nicht da oder überlastet: später noch einmal.
    NichtDa(String),
    /// Antwort unbrauchbar, auch nach Wiederholung.
    Unbrauchbar(String),
}
use KiFehler::*;

pub type K<T> = Result<T, KiFehler>;

impl From<crate::Fehler> for KiFehler {
    fn from(f: crate::Fehler) -> Self { Unbrauchbar(f.1) }
}
impl From<rusqlite::Error> for KiFehler {
    fn from(f: rusqlite::Error) -> Self { Unbrauchbar(format!("Datenbank: {f}")) }
}

#[derive(Clone, Copy)]
struct Lage { zweck: &'static str, heft: bool, eigen: bool, claude: Option<&'static str> }
tokio::task_local! { static LAGE: Lage; }

/// Führt `f` aus und hält fest, wofür die KI gefragt wird und ob dabei Heftinhalte mitgehen.
pub async fn mit<T>(zweck: &'static str, heft: bool, f: impl Future<Output = T>) -> T { LAGE.scope(Lage { zweck, heft, eigen: false, claude: None }, f).await }

/// In `mit(…)`: Ist `eigen` wahr, antwortet der eigene KI-Rechner, auch wenn sonst die Cloud dran wäre.
pub async fn bevorzugt<T>(eigen: bool, f: impl Future<Output = T>) -> T { LAGE.scope(Lage { eigen, ..lage() }, f).await }

/// In `mit(…)`: Dieses Claude-Modell schreibt, soweit keine Heftinhalte dabei sind.
pub async fn mit_claude<T>(modell: Option<&'static str>, f: impl Future<Output = T>) -> T { LAGE.scope(Lage { claude: modell, ..lage() }, f).await }

/// Diese Aufträge brauchen viele Anfragen. Sie schreibt nur der eigene KI-Rechner, nie ein Cloud-Dienst. Ist er aus, warten sie.
pub const NUR_EIGENER: [&str; 5] = ["quizfragen", "eigenarbeit", "probearbeit", "bilder", "anderesbild"];

fn nur_eigener() -> bool { NUR_EIGENER.contains(&lage().zweck) }

fn lage() -> Lage { LAGE.try_with(|l| *l).unwrap_or(Lage { zweck: "sonstiges", heft: true, eigen: false, claude: None }) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// Eigener Rechner mit Ollama hinter dem ai-connector.
    Connector,
    /// Claude Code auf dem eigenen Rechner, mit dem Claude-Konto des Admins. Die Texte gehen dabei an Anthropic.
    Claude,
    /// Dienst im Internet mit OpenAI-Schnittstelle, mit seinem Namen für die Oberfläche.
    Cloud(&'static str),
}

impl Art {
    /// Dienst mit eigenem Schlüssel statt eigenem Rechner hinter dem ai-connector?
    fn cloud(self) -> bool { matches!(self, Self::Cloud(_)) }
}

/// Notbremse, falls ein Fehler in der App immer wieder fragt. Ein Thema braucht etwa 25 Anfragen.
const CLAUDE_ANFRAGEN: i64 = 800;

/// Wie der ai-connector die Modelle nennt. Er lässt sie nur auf dem PC der Person laufen, der auch das Token gehört.
pub fn claude_modell(s: Schreiber) -> Option<&'static str> {
    match s { Schreiber::Lokal => None, Schreiber::Sonnet => Some("claude-code/sonnet"), Schreiber::Opus => Some("claude-code/opus") }
}

/// Kostenlos bis zu einer Tagesmenge, danach lehnt der Dienst bis Mitternacht (UTC) ab. Deshalb nur für das, worauf jemand wartet (`FUER_CLOUDFLARE`),
/// und für Notfall-Bilder (`male`). Alles andere schreibt der eigene KI-Rechner und wartet, wenn er aus ist.
const CLOUDFLARE: Art = Art::Cloud("Cloudflare");
/// So viele „Neurons“ verbraucht die App am Tag höchstens. Frei sind 10.000: Mit dem Abstand kostet es auch dann nichts, wenn jemand das Konto auf einen bezahlten Tarif umstellt.
const NEURONS_HOECHSTENS: i64 = 9_000;
const FUER_CLOUDFLARE: [&str; 2] = ["chat", "korrektur"];
/// Neurons je Million Token, für Eingabe und Ausgabe des eingestellten Modells.
const NEURONS_JE_MIO: (i64, i64) = (9_091, 27_273);
/// Malt im Notfall Bilder. Laut Preisliste 4,8 Neurons je Kachel (512 × 512) und 9,6 je Schritt, also rund 60 je Bild; hier großzügig gerechnet.
const MALER: &str = "@cf/black-forest-labs/flux-1-schnell";
const NEURONS_JE_BILD: i64 = 100;
const GUTHABEN_LEER: &str = "Das Guthaben beim KI-Dienst ist aufgebraucht.";
const MENGE_LEER: &str = "Die kostenlosen KI-Antworten für heute sind aufgebraucht. Morgen geht es weiter.";

pub struct Anbieter {
    pub art: Art,
    pub url: String,
    pub token: String,
    /// Nur Connector: Damit lassen sich Aufträge samt Bildern löschen.
    pub geraet: String,
    pub modell: String,
}

impl Anbieter {
    pub fn name(&self) -> &'static str {
        match self.art { Art::Connector => "Eigener KI-Rechner", Art::Claude => "Claude", Art::Cloud(name) => name }
    }

    /// Cloudflare oder Mistral, sobald ein Schlüssel da ist. Cloudflare geht vor, weil es kostenlos ist.
    pub fn cloud(wert: impl Fn(&str) -> String) -> Option<Self> {
        let konto = format!("https://api.cloudflare.com/client/v4/accounts/{}/ai", wert("CLOUDFLARE_KONTO"));
        [(CLOUDFLARE, "CLOUDFLARE", konto.as_str(), "@cf/google/gemma-4-26b-a4b-it"), (Art::Cloud("Mistral"), "MISTRAL", "https://api.mistral.ai", "mistral-small-latest")].into_iter().find_map(|(art, kurz, url, modell)| {
            let oder = |feld: &str, sonst: &str| Some(wert(&format!("{kurz}_{feld}"))).filter(|w| !w.is_empty()).unwrap_or_else(|| sonst.into());
            let token = oder("API_KEY", "");
            (!token.is_empty()).then(|| Self { art, url: oder("URL", url).trim_end_matches('/').into(), token, geraet: String::new(), modell: oder("MODELL", modell) })
        })
    }

    fn koerper(&self, nachrichten: &Value, laenge: u32, strom: bool) -> Value {
        let mut v = json!({"model": self.modell, "max_tokens": laenge, "messages": nachrichten});
        // Beim Connector zählt gegen die Länge auch, was Claude nur denkt. Ohne Angabe schreibt es zu Ende.
        if self.art == Art::Claude { return json!({"model": self.modell, "messages": nachrichten, "reasoning_effort": "medium"}); }
        if strom { v["stream"] = json!(true); }
        // Ohne langes Nachdenken: Das zählt mit und dauert.
        if self.art == CLOUDFLARE { v["chat_template_kwargs"] = json!({"enable_thinking": false}); }
        // Den JSON-Modus kennt der Connector nicht, bei Cloudflare hängt er vom Modell ab.
        if !matches!(self.art, Art::Connector | CLOUDFLARE) && !strom && nachrichten.to_string().contains(NUR_JSON) { v["response_format"] = json!({"type": "json_object"}); }
        v
    }

    fn fehler(&self, status: u16, v: &Value) -> KiFehler {
        if self.art.cloud() {
            return match status {
                429 if menge_leer(v) => NichtDa(MENGE_LEER.into()),
                401 | 403 => NichtDa("Der KI-Dienst lehnt den Zugang ab. Der Admin muss den Schlüssel prüfen.".into()),
                402 => NichtDa(GUTHABEN_LEER.into()),
                429 => NichtDa("Der KI-Dienst ist gerade überlastet.".into()),
                400..500 => Unbrauchbar(format!("Der KI-Dienst lehnt die Anfrage ab ({status}).")),
                _ => NichtDa("Der KI-Dienst hat gerade ein Problem.".into()),
            };
        }
        let (code, typ) = (v["error"]["code"].as_str().unwrap_or(""), v["error"]["type"].as_str().unwrap_or(""));
        if self.art == Art::Claude && status >= 500 && code != "no_worker" {
            // Den Text selbst nicht zeigen, darin können Einzelheiten zum Konto stehen.
            let t = v["error"]["message"].as_str().unwrap_or("").to_lowercase();
            return if t.contains("not logged in") || t.contains("/login") { NichtDa("Claude Code ist auf dem KI-Rechner nicht angemeldet.".into()) }
                else if t.contains("too long") { Unbrauchbar("Der Text ist zu lang für Claude.".into()) }
                else if t.contains("limit") { NichtDa("Dein Claude-Abo macht gerade Pause, weil das Limit erreicht ist. Später geht es weiter.".into()) }
                else { NichtDa("Claude hat gerade ein Problem.".into()) };
        }
        // Ohne Worker fehlt auch das Modell in der Liste: beides heißt „PC ist aus“.
        match (status, code) {
            (_, "no_worker" | "model_not_found") => NichtDa("Der KI-Rechner ist aus.".into()),
            (401 | 403, _) => NichtDa("Der KI-Server lehnt den Zugang ab. Token prüfen.".into()),
            _ if status == 400 || typ == "invalid_request_error" => Unbrauchbar(format!("KI lehnt die Anfrage ab: {}", v["error"]["message"].as_str().unwrap_or("unbekannt"))),
            _ => NichtDa("Die KI hat gerade ein Problem.".into()),
        }
    }
}

pub struct Ki {
    pub client: reqwest::Client,
    pub lokal: Option<Anbieter>,
    pub cloud: Option<Anbieter>,
    /// Dürfen Heftfotos, abgelesene Seiten und Bilder aus dem Chat in die Cloud?
    pub hefte_in_cloud: bool,
    /// So viele Lernzettel schreibt Claude in 24 Stunden höchstens. Das Abo soll nicht an einem Tag leer sein.
    pub claude_je_tag: u32,
    /// So viele Token gehen in 24 Stunden höchstens in die Cloud. Schützt vor unerwarteten Kosten.
    pub tagesgrenze: i64,
    pub plaetze: Semaphore,
    /// Bis dahin ist die kostenlose Tagesmenge oder das Guthaben der Cloud leer.
    pub leer_bis: AtomicI64,
    pub db: Arc<Db>,
    /// Wahr, solange jemand chattet: Dann pausieren die langen Aufträge auf dem eigenen KI-Rechner.
    pub vorrang: tokio::sync::watch::Sender<bool>,
    /// Letzte Anfrage; nach 5 Minuten Pause entlädt Ollama das Modell.
    pub benutzt: AtomicI64,
}

/// Cloudflare meldet damit das Ende der kostenlosen Tagesmenge, andere 429 gehen schnell vorbei.
fn menge_leer(v: &Value) -> bool { let t = v.to_string(); t.contains("3036") || t.contains("daily free allocation") }

fn hat_bild(nachrichten: &Value) -> bool {
    nachrichten.as_array().into_iter().flatten().any(|n| n["content"].as_array().into_iter().flatten().any(|t| t["type"] == "image_url"))
}

/// Token aus der Antwort; fehlen sie, grob aus der Länge geschätzt, damit die Tagesgrenze trotzdem greift.
fn verbrauch(v: &Value, nachrichten: &Value, text: &str) -> (i64, i64) {
    let zahl = |n: &str, sonst: usize| v["usage"][n].as_i64().unwrap_or(sonst as i64 / 3);
    (zahl("prompt_tokens", nachrichten.to_string().len()), zahl("completion_tokens", text.len()))
}

impl Ki {
    pub fn eingerichtet(&self) -> bool { self.lokal.is_some() || self.cloud.is_some() }

    /// Die Cloud, solange sie noch antwortet. Ist Tagesmenge oder Guthaben leer, springt der eigene KI-Rechner ein.
    pub fn cloud_frei(&self) -> Option<&Anbieter> { self.cloud.as_ref().filter(|_| self.lokal.is_none() || !self.menge_leer()) }

    /// Ist die Tagesmenge oder das Guthaben der Cloud aufgebraucht?
    fn menge_leer(&self) -> bool {
        jetzt() < self.leer_bis.load(Relaxed) || (self.cloud.as_ref().is_some_and(|c| c.art == CLOUDFLARE) && self.neurons_heute() >= NEURONS_HOECHSTENS)
    }

    /// Warum heute niemand mehr fragen kann: Die kostenlose Menge ist leer und der eigene KI-Rechner aus.
    pub async fn heute_zu(&self) -> Option<&'static str> {
        if self.cloud.as_ref().is_none_or(|c| c.art != CLOUDFLARE) || !self.menge_leer() { return None; }
        if self.eigener_an().await { None } else { Some(MENGE_LEER) }
    }

    fn waehle(&self, nachrichten: &Value) -> K<&Anbieter> {
        if nur_eigener() { return self.lokal.as_ref().ok_or_else(|| Unbrauchbar("Das macht nur der eigene KI-Rechner, und der ist nicht eingerichtet.".into())); }
        let heft = lage().heft || hat_bild(nachrichten);
        let wartend = FUER_CLOUDFLARE.contains(&lage().zweck);
        if self.lokal.is_none() && !wartend && self.cloud.as_ref().is_some_and(|c| c.art == CLOUDFLARE) { return Err(Unbrauchbar("Das macht nur der eigene KI-Rechner, und der ist nicht eingerichtet.".into())); }
        let cloud = self.cloud_frei().filter(|c| c.art != CLOUDFLARE || (wartend && (self.lokal.is_none() || !lage().eigen)));
        match (cloud, &self.lokal) {
            (Some(c), _) if !heft || self.hefte_in_cloud => Ok(c),
            (_, Some(l)) => Ok(l),
            (Some(_), None) => Err(Unbrauchbar("Fotos und Heftseiten bleiben auf dem eigenen KI-Rechner, und der ist nicht eingerichtet.".into())),
            (None, None) => Err(NichtDa("Es ist keine KI eingerichtet.".into())),
        }
    }

    /// Wer Chat und Korrektur übernimmt, wenn der eigene KI-Rechner aus ist. Alles andere wartet auf ihn.
    fn ersatz(&self, nachrichten: &Value) -> Option<&Anbieter> {
        self.cloud.as_ref().filter(|c| c.art == CLOUDFLARE && FUER_CLOUDFLARE.contains(&lage().zweck) && (self.hefte_in_cloud || !(lage().heft || hat_bild(nachrichten))))
    }

    /// Der Admin besitzt den KI-Rechner: Seine Korrekturen gehen dorthin, solange er an ist. So bleibt mehr von der kostenlosen Menge.
    /// Seine Fragen im Chat nicht mehr: Das größere Modell in der Cloud antwortet genauer.
    pub fn admin_zuerst_eigen(&self) -> bool { self.lokal.is_some() && self.cloud.as_ref().is_some_and(|c| c.art == CLOUDFLARE) }

    pub async fn eigener_an(&self) -> bool { match &self.lokal { Some(l) => self.da(l).await.is_ok(), None => false } }

    /// Verbrauch der kostenlosen Menge seit Mitternacht (UTC), aus den Token geschätzt.
    fn neurons_heute(&self) -> i64 {
        self.db.zahl("SELECT coalesce(sum(eingabe * ? + ausgabe * ?), 0) / 1000000 FROM ki_protokoll WHERE am >= ? AND anbieter = ?", rusqlite::params![NEURONS_JE_MIO.0, NEURONS_JE_MIO.1, jetzt() / TAG * TAG, "Cloudflare"]).unwrap_or(i64::MAX)
    }

    /// Token, die in den letzten 24 Stunden in die Cloud gingen.
    pub fn heute_verbraucht(&self) -> i64 {
        self.cloud.as_ref().map_or(0, |c| self.db.zahl("SELECT coalesce(sum(eingabe + ausgabe), 0) FROM ki_protokoll WHERE am > ? AND anbieter = ?", rusqlite::params![jetzt() - TAG, c.name()]).unwrap_or(0))
    }

    /// Nur Zahlen, nie Inhalte und nie, wer gefragt hat.
    fn protokolliere(&self, a: &Anbieter, start: Instant, (eingabe, ausgabe): (i64, i64), ergebnis: &str) {
        let _ = self.db.tu("INSERT INTO ki_protokoll (am, zweck, anbieter, modell, dauer, eingabe, ausgabe, ergebnis) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params![jetzt(), lage().zweck, a.name(), a.modell, start.elapsed().as_millis() as i64, eingabe, ausgabe, ergebnis]);
    }

    /// Malen kann nur Cloudflare, der eigene KI-Rechner nicht.
    pub fn kann_malen(&self) -> bool { self.cloud.as_ref().is_some_and(|c| c.art == CLOUDFLARE) }

    /// Malt ein Bild, ohne neuen Versuch: Es ist nur ein Notbehelf, darauf wartet niemand.
    pub async fn male(&self, beschreibung: &str) -> K<Vec<u8>> {
        use base64::Engine;
        let geht_nicht = |g: &str| Unbrauchbar(format!("Malen geht gerade nicht: {g}"));
        let a = self.cloud.as_ref().filter(|c| c.art == CLOUDFLARE && !self.menge_leer()).ok_or_else(|| geht_nicht("kein Dienst oder Tagesmenge leer"))?;
        let start = Instant::now();
        let r = self.client.post(format!("{}/run/{MALER}", a.url)).bearer_auth(&a.token).timeout(Duration::from_secs(90)).json(&json!({"prompt": beschreibung, "steps": 4, "seed": rand::random::<u32>() >> 1})).send().await;
        let v: Value = match r { Ok(r) => { let gut = r.status().is_success(); let v = r.json().await.unwrap_or(Value::Null); if gut { v } else { Value::Null } } Err(_) => Value::Null };
        let bild = v["result"]["image"].as_str().or(v["image"].as_str()).and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
        // Die Kosten stehen als Token da, damit sie in der Tagesmenge mitzählen.
        let _ = self.db.tu("INSERT INTO ki_protokoll (am, zweck, anbieter, modell, dauer, eingabe, ausgabe, ergebnis) VALUES (?, 'malen', ?, ?, ?, 0, ?, ?)", rusqlite::params![jetzt(), a.name(), MALER, start.elapsed().as_millis() as i64, NEURONS_JE_BILD * 1_000_000 / NEURONS_JE_MIO.1, if bild.is_some() { "gut" } else { "fehler" }]);
        bild.ok_or_else(|| geht_nicht("keine brauchbare Antwort"))
    }

    /// Schickt die Anfrage. Bei der Cloud mit neuem Versuch, wenn der Fehler vorübergeht.
    async fn schicke(&self, a: &Anbieter, koerper: &Value) -> K<reqwest::Response> {
        let cloud = a.art.cloud();
        if cloud && self.heute_verbraucht() >= self.tagesgrenze { return Err(NichtDa("Das KI-Kontingent für heute ist aufgebraucht. Später geht es weiter.".into())); }
        if a.art == CLOUDFLARE && self.menge_leer() { return Err(NichtDa(MENGE_LEER.into())); }
        let nicht_da = || NichtDa(if cloud { "Der KI-Dienst ist nicht erreichbar." } else { "Der KI-Server ist nicht erreichbar." }.into());
        for warten in if cloud { &[1000u64, 3000, 0][..] } else { &[0][..] } {
            let mut r = self.client.post(format!("{}/v1/chat/completions", a.url)).bearer_auth(&a.token).json(koerper);
            if cloud { r = r.timeout(Duration::from_secs(180)); }
            let (fehler, pause) = match r.send().await {
                Ok(r) if r.status().is_success() => return Ok(r),
                Ok(r) => {
                    let status = r.status().as_u16();
                    let pause = r.headers().get("retry-after").and_then(|h| h.to_str().ok()?.parse::<u64>().ok()).map(|s| s * 1000);
                    let f = a.fehler(status, &r.json().await.unwrap_or_default());
                    // Guthaben kann jederzeit aufgeladen werden, deshalb bald wieder versuchen.
                    if status == 402 { self.leer_bis.store(jetzt() + 3600, Relaxed); }
                    if f == NichtDa(MENGE_LEER.into()) { self.leer_bis.store((jetzt() / TAG + 1) * TAG, Relaxed); return Err(f); }
                    if !(status == 429 || status >= 500) || pause.is_some_and(|p| p > 20_000) { return Err(f); }
                    (f, pause)
                }
                Err(_) => (nicht_da(), None),
            };
            if *warten == 0 { return Err(fehler); }
            // Etwas Zufall, damit nicht alle zugleich wiederkommen.
            tokio::time::sleep(Duration::from_millis(pause.unwrap_or(*warten) + rand::random::<u64>() % 500)).await;
        }
        Err(nicht_da())
    }

    async fn platz(&self, a: &Anbieter) -> Option<tokio::sync::SemaphorePermit<'_>> {
        if a.art.cloud() { self.plaetze.acquire().await.ok() } else { None }
    }

    /// Dasselbe Zugangstoken wie für den eigenen KI-Rechner, nur ein anderes Modell.
    fn claude(&self, modell: &str) -> Option<Anbieter> {
        self.lokal.as_ref().map(|l| Anbieter { art: Art::Claude, url: l.url.clone(), token: l.token.clone(), geraet: l.geraet.clone(), modell: modell.into() })
    }

    /// Kann Claude gerade schreiben? `None`: Es ist kein KI-Rechner eingerichtet. Ein leerer Text heißt ja, sonst steht darin, was fehlt.
    pub async fn claude_da(&self) -> Option<String> {
        let c = self.claude(claude_modell(Schreiber::Sonnet)?)?;
        let Err(f) = self.da(&c).await else { return Some(String::new()) };
        // Ist der PC an, aber Claude nicht in der Liste, fehlt nur das Programm.
        Some(if self.eigener_an().await { "Auf dem KI-Rechner fehlt Claude Code.".into() } else { f })
    }

    pub async fn frage(&self, inhalt: Value, laenge: u32) -> K<String> {
        // Welche Aufträge an Claude dürfen, entscheidet `ki::claude_modell`. Bilder gehen nie dorthin. Antwortet Claude nicht, wartet der Auftrag: Kein anderer Dienst springt ein.
        if let (Some(modell), false, true) = (lage().claude, nur_eigener(), inhalt.is_string()) {
            let c = self.claude(modell).ok_or_else(|| Unbrauchbar("Für Claude braucht es den eigenen KI-Rechner, und der ist nicht eingerichtet.".into()))?;
            if self.db.zahl("SELECT count(*) FROM ki_protokoll WHERE am > ? AND anbieter = ?", rusqlite::params![jetzt() - TAG, c.name()]).unwrap_or(i64::MAX) >= CLAUDE_ANFRAGEN {
                return Err(NichtDa("Claude hat heute schon sehr viel geschrieben. Später geht es weiter.".into()));
            }
            return self.bei(&c, json!([{"role": "user", "content": inhalt}]), laenge).await;
        }
        let nachrichten = json!([{"role": "user", "content": inhalt}]);
        // Die Cloud schafft Chat und lange Aufträge nebeneinander.
        if self.waehle(&nachrichten)?.art != Art::Connector { return self.gespraech(nachrichten, laenge).await; }
        let mut chat = self.vorrang.subscribe();
        let r = loop {
            let _ = chat.wait_for(|c| !c).await;
            tokio::select! {
                biased;
                // Der Chat geht vor: Die abgebrochene Verbindung beendet auch den Auftrag beim Connector. Danach noch einmal.
                _ = chat.wait_for(|c| *c) => {}
                r = self.gespraech(nachrichten.clone(), laenge) => break r,
            }
        };
        match (&r, self.ersatz(&nachrichten)) {
            (Err(NichtDa(_)), Some(c)) => self.bei(c, nachrichten, laenge).await,
            _ => r,
        }
    }

    /// Lädt das Modell auf dem eigenen Rechner vor, damit die erste Antwort im Chat nicht darauf wartet.
    pub async fn waerme(&self) {
        if self.cloud_frei().is_some() || self.lokal.is_none() || jetzt() - self.benutzt.load(Relaxed) < 240 { return; }
        let _ = mit("vorladen", true, self.gespraech(json!([{"role": "user", "content": "Hallo"}]), 1)).await;
    }

    /// Wie `gespraech`, meldet den Text aber schon, während er entsteht.
    pub async fn stroeme(&self, nachrichten: Value, laenge: u32, mut melde: impl FnMut(&str)) -> K<String> {
        self.benutzt.store(jetzt(), Relaxed);
        let a = self.waehle(&nachrichten)?;
        let _platz = self.platz(a).await;
        let start = Instant::now();
        let mut r = self.schicke(a, &a.koerper(&nachrichten, laenge, true)).await.inspect_err(|_| self.protokolliere(a, start, (0, 0), "abgelehnt"))?;
        let mut s = Strom::default();
        while !s.fertig {
            let schritt = match r.chunk().await { Ok(Some(teil)) => s.nimm(&teil, a), _ => Err(NichtDa("Die Verbindung zur KI ist abgebrochen.".into())) };
            match schritt {
                Ok(true) => melde(&s.text),
                Ok(false) => {}
                Err(f) => { self.protokolliere(a, start, verbrauch(&s.ende, &nachrichten, &s.text), "abgebrochen"); return Err(f); }
            }
        }
        self.protokolliere(a, start, verbrauch(&s.ende, &nachrichten, &s.text), "gut");
        if !s.id.is_empty() { self.loesche(a, &s.id).await; }
        Ok(s.text.trim().to_string())
    }

    pub async fn gespraech(&self, nachrichten: Value, laenge: u32) -> K<String> {
        self.benutzt.store(jetzt(), Relaxed);
        self.bei(self.waehle(&nachrichten)?, nachrichten, laenge).await
    }

    async fn bei(&self, a: &Anbieter, nachrichten: Value, laenge: u32) -> K<String> {
        let _platz = self.platz(a).await;
        let start = Instant::now();
        let r = self.schicke(a, &a.koerper(&nachrichten, laenge, false)).await.inspect_err(|_| self.protokolliere(a, start, (0, 0), "abgelehnt"))?;
        let v: Value = r.json().await.map_err(|_| NichtDa("Der KI-Server antwortet nicht richtig.".into()))?;
        let w = &v["choices"][0];
        let text = w["message"]["content"].as_str().unwrap_or("").trim().to_string();
        let zu_lang = w["finish_reason"] == "length";
        self.protokolliere(a, start, verbrauch(&v, &nachrichten, &text), if zu_lang { "zu lang" } else { "gut" });
        if let Some(id) = v["id"].as_str() { self.loesche(a, id).await; }
        if zu_lang { return Err(Unbrauchbar("Die Antwort der KI wurde zu lang.".into())); }
        Ok(text)
    }

    /// Entfernt den Auftrag samt Bildern vom KI-Rechner. Was hier misslingt, holt `aufraeumen` nach.
    async fn loesche(&self, a: &Anbieter, id: &str) -> bool {
        if a.art.cloud() || a.geraet.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) { return false; }
        self.client.delete(format!("{}/api/jobs/{id}?files=1", a.url)).bearer_auth(&a.geraet).timeout(Duration::from_secs(20)).send().await.is_ok_and(|r| r.status().is_success())
    }

    /// Löscht fertige Aufträge dieser App, die noch auf dem KI-Rechner liegen.
    pub async fn aufraeumen(&self) {
        let Some(a) = &self.lokal else { return };
        // Mit dem App-Token zeigt die Liste nur eigene Aufträge.
        let Ok(r) = self.client.get(format!("{}/api/jobs", a.url)).bearer_auth(&a.token).timeout(Duration::from_secs(20)).send().await else { return };
        let Ok(jobs) = r.json::<Vec<Value>>().await else { return };
        for j in jobs.iter().filter(|j| !j["finished"].is_null()) {
            if let Some(id) = j["id"].as_str() { self.loesche(a, id).await; }
        }
    }

    pub async fn da(&self, a: &Anbieter) -> Result<(), String> {
        // Cloudflare hat keine Liste unter /v1/models, dafür eine Suche.
        let pfad = if a.art == CLOUDFLARE { format!("models/search?search={}", a.modell.rsplit('/').next().unwrap_or_default()) } else { "v1/models".into() };
        let r = self.client.get(format!("{}/{pfad}", a.url)).bearer_auth(&a.token).timeout(Duration::from_secs(5)).send().await.map_err(|_| "Nicht erreichbar.")?;
        if matches!(r.status().as_u16(), 401 | 403) { return Err("Der Zugang wird abgelehnt. Schlüssel prüfen.".into()); }
        if a.art == CLOUDFLARE && r.status().is_client_error() { return Err("Der Zugang wird abgelehnt. Schlüssel und Konto-ID prüfen.".into()); }
        let v: Value = r.json().await.map_err(|_| "Antwortet nicht richtig.")?;
        let (liste, feld) = if a.art == CLOUDFLARE { ("result", "name") } else { ("data", "id") };
        if v[liste].as_array().is_some_and(|d| d.iter().any(|m| m[feld] == a.modell.as_str())) {
            return if a.art.cloud() && self.menge_leer() { Err(if a.art == CLOUDFLARE { MENGE_LEER } else { GUTHABEN_LEER }.into()) } else { Ok(()) };
        }
        Err(if a.art == Art::Claude { "Der KI-Rechner ist aus. Mit Claude geht es weiter, sobald er läuft.".into() } else if a.art == Art::Connector { if self.cloud.is_some() { "Der KI-Rechner ist aus. Neue Lernzettel und Übungen warten, bis er läuft.".into() } else { "Der KI-Rechner ist aus. Aufträge warten, bis er läuft.".into() } } else { format!("Das Modell {} gibt es dort nicht.", a.modell) })
    }

    /// Fragt bis zu dreimal, bis `lies` die Antwort annimmt.
    pub async fn als<T>(&self, inhalt: Value, laenge: u32, lies: impl Fn(&str) -> Result<T, String>) -> K<T> { self.versuche(false, inhalt, laenge, lies).await }

    /// Dasselbe für den Chat: wartet nicht auf den Vorrang, den der Chat selbst hat.
    pub async fn als_im_chat<T>(&self, inhalt: Value, laenge: u32, lies: impl Fn(&str) -> Result<T, String>) -> K<T> { self.versuche(true, inhalt, laenge, lies).await }

    async fn versuche<T>(&self, chat: bool, inhalt: Value, laenge: u32, lies: impl Fn(&str) -> Result<T, String>) -> K<T> {
        let mut grund = String::new();
        for _ in 0..3 {
            let a = if chat { self.gespraech(json!([{"role": "user", "content": inhalt}]), laenge).await } else { self.frage(inhalt.clone(), laenge).await };
            match a.and_then(|a| lies(&a).map_err(Unbrauchbar)) {
                Ok(t) => return Ok(t),
                Err(Unbrauchbar(g)) => grund = g,
                Err(e) => return Err(e),
            }
        }
        Err(Unbrauchbar(grund))
    }
}

/// Setzt eine stückweise Antwort (Server-Sent Events) zusammen. Teile können mitten in einer Zeile oder einem Umlaut enden.
#[derive(Default)]
struct Strom { rest: Vec<u8>, id: String, text: String, fertig: bool, ende: Value }

impl Strom {
    /// Liefert wahr, wenn neuer Text dabei war.
    fn nimm(&mut self, teil: &[u8], a: &Anbieter) -> K<bool> {
        self.rest.extend_from_slice(teil);
        let vorher = self.text.len();
        while let Some(n) = self.rest.iter().position(|b| *b == b'\n') {
            let zeile: Vec<u8> = self.rest.drain(..=n).collect();
            let zeile = String::from_utf8_lossy(&zeile);
            // Zeilen mit „:“ halten nur die Verbindung offen.
            let Some(d) = zeile.trim().strip_prefix("data:").map(str::trim) else { continue };
            if d == "[DONE]" { self.fertig = true; break; }
            let v: Value = serde_json::from_str(d).map_err(|_| NichtDa("Der KI-Server antwortet nicht richtig.".into()))?;
            if !v["error"].is_null() { return Err(a.fehler(500, &v)); }
            if let Some(id) = v["id"].as_str() { self.id = id.into(); }
            let w = &v["choices"][0];
            self.text += w["delta"]["content"].as_str().unwrap_or("");
            if w["finish_reason"] == "length" { self.text += " … (Hier war der Platz zu Ende. Frag nach, wenn etwas fehlt.)"; }
            if v["usage"].is_object() { self.ende = v; }
        }
        Ok(self.text.len() > vorher)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

    pub fn anbieter(art: Art, url: &str) -> Anbieter { Anbieter { art, url: url.into(), token: "geheim-123".into(), geraet: String::new(), modell: "test".into() } }

    pub fn ki(lokal: Option<Anbieter>, cloud: Option<Anbieter>) -> Ki {
        Ki { client: reqwest::Client::new(), lokal, cloud, hefte_in_cloud: false, claude_je_tag: 10, tagesgrenze: 1_000_000, plaetze: Semaphore::new(ZUGLEICH), leer_bis: Default::default(), db: Arc::new(Db::speicher().unwrap()), vorrang: Default::default(), benutzt: Default::default() }
    }

    /// Falscher KI-Server auf einem freien Port.
    pub async fn server(app: axum::Router) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await });
        url
    }

    fn antwortet(text: &'static str) -> axum::Router {
        axum::Router::new().route("/v1/chat/completions", axum::routing::post(move || async move { axum::Json(json!({"choices": [{"message": {"content": text}}], "usage": {"prompt_tokens": 7, "completion_tokens": 3}})) }))
    }

    #[test]
    fn cloud_nur_mit_schluessel_und_die_kostenlose_zuerst() {
        let mit = |w: &'static [(&str, &str)]| Anbieter::cloud(|n| w.iter().find(|x| x.0 == n).map_or(String::new(), |x| x.1.into()));
        assert!(mit(&[("CLOUDFLARE_KONTO", "k1")]).is_none());
        let m = mit(&[("MISTRAL_API_KEY", "m")]).unwrap();
        assert_eq!((m.name(), m.url.as_str(), m.token.as_str()), ("Mistral", "https://api.mistral.ai", "m"));
        let c = mit(&[("MISTRAL_API_KEY", "m"), ("CLOUDFLARE_API_KEY", "c"), ("CLOUDFLARE_KONTO", "k1")]).unwrap();
        assert_eq!((c.name(), c.url.as_str(), c.token.as_str(), c.modell.as_str()), ("Cloudflare", "https://api.cloudflare.com/client/v4/accounts/k1/ai", "c", "@cf/google/gemma-4-26b-a4b-it"));
    }

    #[tokio::test]
    async fn kostenlose_menge_nur_fuer_wartende_und_danach_der_eigene_rechner() {
        let zahl = Arc::new(AtomicU32::new(0));
        let z = zahl.clone();
        let wolke = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(move |axum::Json(v): axum::Json<Value>| { let z = z.clone(); async move {
            assert_eq!(v["chat_template_kwargs"]["enable_thinking"], json!(false));
            assert!(v["response_format"].is_null());
            if z.fetch_add(1, SeqCst) == 0 { (axum::http::StatusCode::OK, axum::Json(json!({"choices": [{"message": {"content": "cloud"}}]}))) }
            else { (axum::http::StatusCode::TOO_MANY_REQUESTS, axum::Json(json!({"errors": [{"code": 3036, "message": "You have used up your daily free allocation"}]}))) }
        } })).route("/models/search", axum::routing::get(|| async { axum::Json(json!({"result": [{"name": "test"}]})) }))).await;
        let l = server(antwortet("lokal")).await;
        let mut k = ki(Some(anbieter(Art::Connector, &l)), Some(anbieter(CLOUDFLARE, &wolke)));
        assert_eq!(k.da(k.cloud.as_ref().unwrap()).await, Ok(()));
        assert_eq!(mit("hilfen", false, k.frage(json!("x"), 5)).await.unwrap(), "lokal", "lange Aufträge nicht");
        assert_eq!(mit("chat", false, k.frage(json!(NUR_JSON), 5)).await.unwrap(), "cloud");
        assert!(matches!(mit("chat", false, k.frage(json!("x"), 5)).await, Err(NichtDa(g)) if g == MENGE_LEER));
        assert_eq!(zahl.load(SeqCst), 2, "eine leere Menge wird nicht wiederholt");
        assert!(k.cloud_frei().is_none() && k.da(k.cloud.as_ref().unwrap()).await.is_err());
        assert_eq!(mit("chat", false, k.frage(json!("x"), 5)).await.unwrap(), "lokal", "der eigene Rechner springt ein");
        k.lokal = None;
        assert!(matches!(mit("chat", false, k.frage(json!("x"), 5)).await, Err(NichtDa(g)) if g == MENGE_LEER));
        assert_eq!(zahl.load(SeqCst), 2);
        k.leer_bis.store(jetzt() - 1, Relaxed);
        assert!(k.cloud_frei().is_some(), "am nächsten Tag geht es weiter");
    }

    #[tokio::test]
    async fn ist_der_rechner_aus_uebernimmt_die_cloud_nur_chat_und_korrektur() {
        let aus = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(|| async { (axum::http::StatusCode::SERVICE_UNAVAILABLE, axum::Json(json!({"error": {"code": "no_worker"}}))) }))).await;
        let c = server(antwortet("cloud")).await;
        let mut k = ki(Some(anbieter(Art::Connector, &aus)), Some(anbieter(CLOUDFLARE, &c)));
        let bild = json!([{"type": "image_url", "image_url": {"url": "data:"}}]);
        let ist_aus = |r: K<String>| matches!(r, Err(NichtDa(g)) if g == "Der KI-Rechner ist aus.");
        for z in ["chat", "korrektur"] { assert_eq!(mit(z, false, bevorzugt(true, k.frage(json!("x"), 5))).await.unwrap(), "cloud", "{z}"); }
        for z in ["zettel", "recherche", "bebildern", "hilfen", "themenliste", "kuerzer", "ausfuehrlicher", "sonstiges"] { assert!(ist_aus(mit(z, false, k.frage(json!("x"), 5)).await), "{z} wartet auf den PC"); }
        assert!(ist_aus(mit("chat", true, k.frage(json!("x"), 5)).await), "Heftseiten warten auf den PC");
        assert!(ist_aus(mit("chat", false, k.frage(bild, 5)).await), "Bilder auch");
        assert!(ist_aus(k.frage(json!("x"), 5).await), "ohne Angabe gilt es als Heft");
        // Quizfragen und Probearbeiten kosten nie etwas von der Cloud, egal welcher Dienst und ob der PC an ist.
        for dienst in [CLOUDFLARE, Art::Cloud("Mistral")] {
            k.cloud = Some(anbieter(dienst, &c));
            for z in NUR_EIGENER { assert!(ist_aus(mit(z, false, k.frage(json!("x"), 5)).await), "{z} wartet auf den PC"); }
        }
        k.cloud = Some(anbieter(CLOUDFLARE, &c));
        let pc = k.lokal.take();
        for z in NUR_EIGENER { assert!(matches!(mit(z, false, k.frage(json!("x"), 5)).await, Err(Unbrauchbar(_))), "{z} geht ohne PC gar nicht"); }
        assert!(matches!(mit("zettel", false, k.frage(json!("x"), 5)).await, Err(Unbrauchbar(_))), "auch ohne eingerichteten PC nicht zu Cloudflare");
        k.lokal = pc;
        assert_eq!(k.db.zahl("SELECT count(*) FROM ki_protokoll WHERE zweck NOT IN ('chat', 'korrektur') AND anbieter IN ('Cloudflare', 'Mistral')", []).unwrap(), 0);
        // Was gestern war, zählt nicht mehr.
        let verbraucht = |k: &Ki, am: i64, ein: i64, aus: i64| k.db.tu("INSERT INTO ki_protokoll (am, zweck, anbieter, modell, dauer, eingabe, ausgabe, ergebnis) VALUES (?, 'chat', 'Cloudflare', 'test', 1, ?, ?, 'gut')", [am, ein, aus]).unwrap();
        verbraucht(&k, jetzt() / TAG * TAG - 1, 900_000, 0);
        k.tagesgrenze = 10_000_000;
        verbraucht(&k, jetzt(), 500_000, 100_000);
        assert_eq!(mit("chat", false, k.frage(json!("x"), 5)).await.unwrap(), "cloud", "der Chat geht weiter");
        // Die eigene Grenze liegt unter der kostenlosen Menge: Danach geht gar nichts mehr hin.
        assert_eq!(k.heute_zu().await, None);
        verbraucht(&k, jetzt(), 200_000, 0);
        let vorher = k.db.zahl("SELECT count(*) FROM ki_protokoll WHERE ergebnis = 'gut'", []).unwrap();
        assert!(matches!(mit("chat", false, k.frage(json!("x"), 5)).await, Err(NichtDa(g)) if g == MENGE_LEER));
        assert!(ist_aus(mit("korrektur", false, k.gespraech(json!([]), 5)).await));
        assert_eq!(k.heute_zu().await, Some(MENGE_LEER));
        let lokal = k.lokal.take();
        assert!(matches!(mit("chat", false, k.frage(json!("x"), 5)).await, Err(NichtDa(g)) if g == MENGE_LEER));
        assert_eq!((k.heute_zu().await, k.db.zahl("SELECT count(*) FROM ki_protokoll WHERE ergebnis = 'gut'", []).unwrap()), (Some(MENGE_LEER), vorher));
        let an = server(axum::Router::new().route("/v1/models", axum::routing::get(|| async { axum::Json(json!({"data": [{"id": "test"}]})) }))).await;
        k.lokal = Some(anbieter(Art::Connector, &an));
        assert_eq!(k.heute_zu().await, None, "der eigene Rechner ist an und kostet nichts");
        k.lokal = lokal;
        // Mistral bekommt lange Aufträge ohnehin, dort springt nichts ein.
        k.cloud = Some(anbieter(Art::Cloud("Mistral"), &c));
        assert!(ist_aus(mit("lesen", true, k.frage(json!("x"), 5)).await));
    }

    #[test]
    fn strom_in_beliebigen_stuecken() {
        let s = ": ping\n\ndata: {\"id\":\"j1\",\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"Schö\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"n!\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":2}}\n\ndata: [DONE]\n\n";
        let a = anbieter(Art::Connector, "");
        for n in [1, 7, 1000] {
            let mut x = Strom::default();
            for t in s.as_bytes().chunks(n) { x.nimm(t, &a).unwrap(); }
            assert_eq!((x.id.as_str(), x.text.as_str(), x.fertig), ("j1", "Schön!", true));
            assert_eq!(verbrauch(&x.ende, &json!([]), &x.text), (5, 2));
        }
        let f = Strom::default().nimm(b"data: {\"error\":{\"code\":\"no_worker\"}}\n", &a);
        assert!(matches!(f, Err(NichtDa(g)) if g.contains("aus")));
    }

    #[tokio::test]
    async fn chat_unterbricht_lange_auftraege() {
        // Die erste Anfrage hängt, die zweite antwortet.
        let zahl = Arc::new(AtomicU32::new(0));
        let z = zahl.clone();
        let url = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(move || { let z = z.clone(); async move {
            if z.fetch_add(1, SeqCst) == 0 { std::future::pending::<()>().await; }
            axum::Json(json!({"choices": [{"message": {"content": "da"}}]}))
        } }))).await;
        let ki = Arc::new(ki(Some(anbieter(Art::Connector, &url)), None));
        let k = ki.clone();
        let lang = tokio::spawn(async move { k.frage(json!("x"), 5).await });
        while zahl.load(SeqCst) == 0 { tokio::time::sleep(Duration::from_millis(5)).await; }
        ki.vorrang.send_replace(true);
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(zahl.load(SeqCst), 1, "wartet, solange jemand chattet");
        ki.vorrang.send_replace(false);
        assert_eq!(tokio::time::timeout(Duration::from_secs(5), lang).await.unwrap().unwrap().unwrap(), "da");
    }

    #[tokio::test]
    async fn hefte_und_bilder_bleiben_auf_dem_eigenen_rechner() {
        let (l, c) = (server(antwortet("lokal")).await, server(antwortet("cloud")).await);
        let mut k = ki(Some(anbieter(Art::Connector, &l)), Some(anbieter(Art::Cloud("Mistral"), &c)));
        let bild = json!([{"type": "text", "text": "x"}, {"type": "image_url", "image_url": {"url": "data:"}}]);
        assert_eq!(mit("chat", false, k.frage(json!("x"), 5)).await.unwrap(), "cloud");
        assert_eq!(mit("lesen", true, k.frage(json!("x"), 5)).await.unwrap(), "lokal");
        assert_eq!(mit("chat", false, k.frage(bild.clone(), 5)).await.unwrap(), "lokal", "Bilder nie");
        assert_eq!(k.frage(json!("x"), 5).await.unwrap(), "lokal", "ohne Angabe gilt es als Heft");
        k.lokal = None;
        assert!(matches!(mit("lesen", true, k.frage(json!("x"), 5)).await, Err(Unbrauchbar(_))));
        k.hefte_in_cloud = true;
        assert_eq!(mit("lesen", true, k.frage(bild, 5)).await.unwrap(), "cloud", "nur mit ausdrücklicher Erlaubnis");
        // Protokoll: Zahlen, aber kein Inhalt und kein Schlüssel.
        let p = k.db.alle("SELECT zweck || anbieter || modell || eingabe || ausgabe || ergebnis FROM ki_protokoll", [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(p[0], "chatMistraltest73gut");
        assert!(!p.join("").contains("geheim"));
    }

    #[tokio::test]
    async fn ohne_guthaben_springt_der_eigene_rechner_ein() {
        let zahl = Arc::new(AtomicU32::new(0));
        let z = zahl.clone();
        let wolke = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(move || { let z = z.clone(); async move { z.fetch_add(1, SeqCst); axum::http::StatusCode::PAYMENT_REQUIRED } }))).await;
        let l = server(antwortet("lokal")).await;
        let mut k = ki(Some(anbieter(Art::Connector, &l)), Some(anbieter(Art::Cloud("Mistral"), &wolke)));
        assert!(matches!(mit("chat", false, k.frage(json!("x"), 5)).await, Err(NichtDa(g)) if g == GUTHABEN_LEER));
        assert_eq!(mit("chat", false, k.frage(json!("x"), 5)).await.unwrap(), "lokal");
        assert_eq!(zahl.load(SeqCst), 1);
        k.lokal = None;
        assert!(matches!(mit("chat", false, k.frage(json!("x"), 5)).await, Err(NichtDa(g)) if g == GUTHABEN_LEER));
        assert_eq!(zahl.load(SeqCst), 2, "ohne eigenen Rechner fragt die App weiter nach, falls jemand auflädt");
    }

    #[tokio::test]
    async fn mistral_wiederholt_und_haelt_die_tagesgrenze() {
        let zahl = Arc::new(AtomicU32::new(0));
        let z = zahl.clone();
        let url = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(move |h: axum::http::HeaderMap, axum::Json(v): axum::Json<Value>| { let z = z.clone(); async move {
            assert_eq!(h["authorization"], "Bearer geheim-123");
            assert_eq!(v["response_format"]["type"], "json_object");
            match z.fetch_add(1, SeqCst) {
                0 => (axum::http::StatusCode::TOO_MANY_REQUESTS, [("retry-after", "0")], axum::Json(json!({}))),
                1 => (axum::http::StatusCode::BAD_GATEWAY, [("retry-after", "0")], axum::Json(json!({}))),
                2 => (axum::http::StatusCode::OK, [("x", "y")], axum::Json(json!({"choices": [{"message": {"content": "{}"}}], "usage": {"prompt_tokens": 90, "completion_tokens": 10}}))),
                _ => (axum::http::StatusCode::UNAUTHORIZED, [("x", "y")], axum::Json(json!({"message": "geheim-123"}))),
            }
        } }))).await;
        let mut k = ki(None, Some(anbieter(Art::Cloud("Mistral"), &url)));
        k.tagesgrenze = 100;
        assert_eq!(mit("chat", false, k.frage(json!(NUR_JSON), 5)).await.unwrap(), "{}");
        assert_eq!((zahl.load(SeqCst), k.heute_verbraucht()), (3, 100));
        assert!(matches!(mit("chat", false, k.frage(json!(NUR_JSON), 5)).await, Err(NichtDa(g)) if g.contains("Kontingent")));
        k.tagesgrenze = 200;
        assert!(matches!(mit("chat", false, k.frage(json!(NUR_JSON), 5)).await, Err(NichtDa(g)) if !g.contains("geheim")), "kein Schlüssel in Meldungen");
        assert_eq!(zahl.load(SeqCst), 4, "abgelehnter Zugang wird nicht wiederholt, und an der Grenze wird gar nicht gefragt");
    }

    #[tokio::test]
    async fn hoechstens_vier_zugleich() {
        let (jetzt, meist) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (j, x) = (jetzt.clone(), meist.clone());
        let url = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(move || { let (j, x) = (j.clone(), x.clone()); async move {
            x.fetch_max(j.fetch_add(1, SeqCst) + 1, SeqCst);
            tokio::time::sleep(Duration::from_millis(30)).await;
            j.fetch_sub(1, SeqCst);
            axum::Json(json!({"choices": [{"message": {"content": "ok"}}]}))
        } }))).await;
        let k = Arc::new(ki(None, Some(anbieter(Art::Cloud("Mistral"), &url))));
        let alle: Vec<_> = (0..20).map(|_| { let k = k.clone(); tokio::spawn(async move { mit("chat", false, k.frage(json!("x"), 5)).await.unwrap() }) }).collect();
        for a in alle { assert_eq!(a.await.unwrap(), "ok"); }
        assert_eq!(meist.load(SeqCst), 4);
    }

    #[tokio::test]
    async fn claude_nur_auf_wunsch_und_nie_mit_bildern() {
        let gesehen = Arc::new(std::sync::Mutex::new(vec![]));
        let g = gesehen.clone();
        let url = server(axum::Router::new().route("/v1/chat/completions", axum::routing::post(move |axum::Json(v): axum::Json<Value>| async move {
            g.lock().unwrap().push(v.clone());
            // So viele Token meldet Claude mit dem Nachdenken.
            axum::Json(json!({"choices": [{"message": {"content": v["model"]}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 7, "completion_tokens": 9000}}))
        })).route("/v1/models", axum::routing::get(|| async { axum::Json(json!({"data": [{"id": "test"}]})) }))).await;
        let k = ki(Some(anbieter(Art::Connector, &url)), Some(anbieter(CLOUDFLARE, "http://127.0.0.1:9")));
        let opus = claude_modell(Schreiber::Opus);
        for (zweck, heft, inhalt) in [("zettel", true, crate::ki::mit_bild("x", &[1])), ("quizfragen", false, json!("x")), ("probearbeit", false, json!("x")), ("zettel", false, crate::ki::mit_bild("x", &[1]))] {
            assert_eq!(mit(zweck, heft, mit_claude(opus, k.frage(inhalt, 5))).await.unwrap(), "test", "{zweck}");
        }
        assert_eq!(mit("zettel", false, mit_claude(claude_modell(Schreiber::Lokal), k.frage(json!("x"), 5))).await.unwrap(), "test");
        assert_eq!(mit("zettel", false, mit_claude(opus, k.frage(json!("x"), 5))).await.unwrap(), "claude-code/opus");
        assert_eq!(mit("zettel", true, mit_claude(opus, k.frage(json!("x"), 5))).await.unwrap(), "claude-code/opus", "abgelesener Text darf mit");
        let v = gesehen.lock().unwrap().last().unwrap().clone();
        assert_eq!((&v["reasoning_effort"], &v["max_tokens"]), (&json!("medium"), &json!(null)));
        assert_eq!(k.heute_verbraucht(), 0, "zählt nicht zur Cloud");
        assert_eq!(k.claude_da().await.unwrap(), "Auf dem KI-Rechner fehlt Claude Code.");
        // Ist der PC aus, wartet Claude. Cloudflare springt nicht ein.
        let k = ki(Some(anbieter(Art::Connector, "http://127.0.0.1:9")), Some(anbieter(CLOUDFLARE, &url)));
        assert!(matches!(mit("zettel", false, mit_claude(opus, k.frage(json!("x"), 5))).await, Err(NichtDa(_))));
        assert_eq!(ki(None, None).claude_da().await, None);
    }

    #[test]
    fn meldungen_von_claude_verraten_nichts() {
        let f = |status: u16, code: &str, t: &str| Anbieter { art: Art::Claude, ..anbieter(Art::Claude, "") }.fehler(status, &json!({"error": {"code": code, "message": t}}));
        for (status, code, t, sagt) in [(503, "no_worker", "offline", "aus"), (404, "model_not_found", "x", "aus"), (502, "worker_error", "Claude Code is not logged in on this worker", "nicht angemeldet"), (502, "worker_error", "You've hit your limit geheim", "Limit"), (502, "worker_error", "geheim", "Problem")] {
            assert!(matches!(f(status, code, t), NichtDa(g) if g.contains(sagt) && !g.contains("geheim")), "{t}");
        }
        assert!(matches!(f(502, "worker_error", "Prompt is too long"), Unbrauchbar(_)));
    }
}
