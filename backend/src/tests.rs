//! Zugriffsrechte und Abläufe über die echte Schnittstelle, ohne KI.
use super::*;
use axum::body::{Body, to_bytes};
use serde_json::{Value, json};
use tower::ServiceExt;

struct App { m: Mitte, ordner: PathBuf }
impl Drop for App { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.ordner); } }

impl App {
    fn neu() -> Self {
        let ordner = std::env::temp_dir().join(format!("lern-o-mat-{}", auth::zufall()));
        std::fs::create_dir_all(ordner.join("fotos")).unwrap();
        let m = Arc::new(Innen {
            db: db::Db::speicher(),
            ki: ki::Ki { client: reqwest::Client::new(), url: String::new(), token: String::new(), geraet: String::new(), modell: String::new(), vorrang: Default::default(), benutzt: Default::default() },
            pruefer: pruefung::Pruefer::lade(std::path::Path::new("gibt-es-nicht")),
            daten: ordner.clone(), neues: tokio::sync::Notify::new(), chat: tokio::sync::Notify::new(), bremse: Default::default(), rechnen: tokio::sync::Semaphore::new(2),
            leerer_hash: String::new(), sicher: true, pause: 20,
        });
        Self { m, ordner }
    }

    async fn roh(&self, art: &str, pfad: &str, sitzung: &str, body: Body, typ: &str) -> Response {
        let r = Request::builder().method(art).uri(pfad).header("cookie", format!("sitzung={sitzung}")).header("content-type", typ).body(body).unwrap();
        wege(self.m.clone()).oneshot(r).await.unwrap()
    }

    async fn ruf(&self, art: &str, pfad: &str, sitzung: &str, daten: Value) -> (u16, Value) {
        let r = self.roh(art, pfad, sitzung, Body::from(daten.to_string()), "application/json").await;
        let status = r.status().as_u16();
        (status, serde_json::from_slice(&to_bytes(r.into_body(), 10_000_000).await.unwrap()).unwrap_or(Value::Null))
    }

    /// Löst einen Link ein und liefert die Sitzung oder den Fehlercode.
    async fn einloesen(&self, link: &str, name: &str, passwort: &str) -> Result<String, u16> {
        let r = self.roh("POST", "/api/link", "", Body::from(json!({"link": link, "name": name, "passwort": passwort}).to_string()), "application/json").await;
        if !r.status().is_success() { return Err(r.status().as_u16()); }
        let c = r.headers()["set-cookie"].to_str().unwrap().to_string();
        assert!(c.contains("HttpOnly") && c.contains("Secure") && c.contains("SameSite=Lax"));
        Ok(c.trim_start_matches("sitzung=").split(';').next().unwrap().to_string())
    }

    /// Lernzettel mit einem Kapitel. Die Nummer des Kapitels ist absichtlich eine andere (+100).
    fn zettel(&self, titel: &str, inhalt: &Value) -> i64 {
        let z = self.m.db.neu("INSERT INTO lernzettel (titel, fach, klasse, erstellt) VALUES (?, 'Deutsch', 10, 1)", [titel]).unwrap();
        self.m.db.neu("INSERT INTO zettel (id, ganz, thema, fach, klasse, aus_aufschrieben, inhalt, erstellt) VALUES (?, ?, 'Kapitel', 'Deutsch', 10, 1, ?, 1)", rusqlite::params![z + 100, z, inhalt.to_string()]).unwrap();
        z
    }

    /// Admin, ein Mitschüler und ein Zettel mit einer Probearbeit.
    async fn klasse(&self) -> (String, String, i64, i64) {
        let l = auth::einrichtungslink(&self.m).unwrap().unwrap();
        let admin = self.einloesen(&l, "Chef", "passwort1").await.unwrap();
        let (_, e) = self.ruf("POST", "/api/einladungen", &admin, json!([])).await;
        let kind = self.einloesen(e["link"].as_str().unwrap(), "Kim", "passwort2").await.unwrap();
        let inhalt = json!({"ueberblick": "Ü", "erklaerschritte": ["eins", "zwei"], "fragen": [{"id": 0, "stufe": 1, "frage": "F?", "antwort": "A", "falsch": ["B", "C", "D"]}, {"id": 1, "stufe": 1, "frage": "G?", "antwort": "A", "falsch": ["B", "C", "D"]}]});
        let z = self.zettel("Buch", &inhalt);
        let p = self.m.db.neu("INSERT INTO probearbeiten (titel, zettel, schwer, minuten, aufgaben, gesamt) VALUES ('Buch', ?, 0, 45, ?, 1)", rusqlite::params![z, json!([{"text": "T", "punkte": 10, "loesung": "GEHEIM"}]).to_string()]).unwrap();
        (admin, kind, z, p)
    }
}

#[tokio::test]
async fn mitschueler_sehen_nur_freigegebenes() {
    let a = App::neu();
    let (admin, kind, z, p) = a.klasse().await;
    let wege_ = [("GET", format!("/api/zettel/{z}")), ("GET", format!("/api/zettel/{z}/export")), ("POST", format!("/api/probearbeiten/{p}/start"))];
    for (art, w) in &wege_ { assert_eq!(a.ruf(art, w, &kind, json!(null)).await.0, 404, "{w}"); }
    assert_eq!(a.ruf("GET", "/api/zettel", &kind, json!(null)).await.1, json!([]));
    assert_eq!(a.ruf("POST", "/api/antwort", &kind, json!({"frage": {"zettel": z + 100, "frage": 0}, "richtig": true})).await.0, 404);

    assert_eq!(a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &kind, json!({"freigegeben": true})).await.0, 403);
    assert_eq!(a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await.0, 204);
    for (art, w) in &wege_ { assert_eq!(a.ruf(art, w, &kind, json!(null)).await.0, 200, "{w}"); }

    // Zurückgezogen: wieder unsichtbar, auch die angefangene Arbeit.
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": false})).await;
    assert_eq!(a.ruf("GET", "/api/bearbeitungen/1", &kind, json!(null)).await.0, 404);
}

#[tokio::test]
async fn erstellen_und_verwalten_darf_nur_der_admin() {
    let a = App::neu();
    let (_, kind, z, _) = a.klasse().await;
    for (art, w) in [("GET", "/api/vorhaben"), ("GET", "/api/seiten"), ("GET", "/api/konten"), ("GET", "/api/einladungen"), ("GET", "/api/ki"), ("POST", "/api/einladungen"),
        ("DELETE", "/api/konten/1"), ("POST", "/api/konten/1/passwort"), ("GET", "/api/vorhaben/1"), ("DELETE", "/api/vorhaben/1"), ("POST", "/api/vorhaben/1/foto"), ("POST", "/api/vorhaben/1/hochgeladen"),
        ("POST", "/api/vorhaben/1/geprueft"), ("POST", "/api/vorhaben/1/nochmal"), ("POST", "/api/themenliste"), ("GET", "/api/themenliste/1"), ("DELETE", "/api/seiten/1"), ("GET", "/api/werk?titel=x"),
        ("DELETE", &format!("/api/zettel/{z}")), ("PUT", &format!("/api/zettel/{z}/titel")), ("PUT", "/api/einladungen/1"), ("DELETE", "/api/kapitel/101/grafik/0")] {
        assert_eq!(a.ruf(art, w, &kind, json!(null)).await.0, 403, "{art} {w}");
        assert_eq!(a.ruf(art, w, "falsch", json!(null)).await.0, 401, "{art} {w}");
    }
    for w in ["/api/ich", "/api/zettel", "/api/pfade", "/api/chats"] { assert_eq!(a.ruf("GET", w, "", json!(null)).await.0, 401); }
}

#[tokio::test]
async fn musterloesung_erst_nach_abgabe() {
    let a = App::neu();
    let (admin, kind, z, p) = a.klasse().await;
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let (_, b) = a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &kind, json!(null)).await;
    assert!(!b.to_string().contains("GEHEIM"));
    assert!(!a.ruf("GET", &format!("/api/zettel/{z}"), &kind, json!(null)).await.1.to_string().contains("GEHEIM"));
    let w = format!("/api/bearbeitungen/{}", b["id"]);
    assert_eq!(a.ruf("PUT", &format!("{w}/punkte"), &kind, json!([5.0])).await.0, 400);
    assert_eq!(a.ruf("PUT", &format!("{w}/antworten"), &kind, json!(["meins"])).await.0, 204);
    // Noch einmal öffnen setzt dieselbe Arbeit fort.
    assert_eq!(a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &kind, json!(null)).await.1["antworten"], json!(["meins"]));
    // Antworten sieht nur die Person selbst, auch der Admin nicht.
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.0, 404);
    assert!(a.ruf("POST", &format!("{w}/abgeben"), &kind, json!(null)).await.1.to_string().contains("GEHEIM"));
    assert_eq!(a.ruf("PUT", &format!("{w}/antworten"), &kind, json!(["neu"])).await.0, 409);
    assert_eq!(a.ruf("PUT", &format!("{w}/punkte"), &kind, json!([11.0])).await.0, 400);
    let (_, b) = a.ruf("PUT", &format!("{w}/punkte"), &kind, json!([10.0])).await;
    assert_eq!((b["note"].as_f64(), &b["antworten"]), (Some(1.0), &json!(["meins"])));
}

#[tokio::test]
async fn links_haben_grenzen() {
    let a = App::neu();
    let (admin, ..) = a.klasse().await;
    let (_, e) = a.ruf("POST", "/api/einladungen", &admin, json!([])).await;
    let l = e["link"].as_str().unwrap().to_string();
    assert_eq!(a.einloesen(&l, "kim", "passwort3").await, Err(409), "Name ohne Groß/Klein doppelt");
    assert_eq!(a.einloesen(&l, "Alex", "kurz").await, Err(400));
    a.m.db.tu("UPDATE links SET genutzt = 34 WHERE id = ?", [e["id"].as_i64()]).unwrap();
    let neu = a.einloesen(&l, "Alex", "passwort4").await.unwrap();
    assert_eq!(a.ruf("GET", "/api/ich", &neu, json!(null)).await.1["admin"], json!(false));
    assert_eq!(a.einloesen(&l, "Luca", "passwort5").await, Err(410), "36. Anmeldung");

    let (_, e) = a.ruf("POST", "/api/einladungen", &admin, json!([])).await;
    a.ruf("DELETE", &format!("/api/einladungen/{}", e["id"]), &admin, json!(null)).await;
    assert_eq!(a.einloesen(e["link"].as_str().unwrap(), "Luca", "passwort5").await, Err(410), "gesperrt");
    let (_, e) = a.ruf("POST", "/api/einladungen", &admin, json!([])).await;
    a.m.db.tu("UPDATE links SET bis = 1 WHERE id = ?", [e["id"].as_i64()]).unwrap();
    assert_eq!(a.einloesen(e["link"].as_str().unwrap(), "Luca", "passwort5").await, Err(410), "abgelaufen");

    // Neues Passwort: Link gilt einmal, alte Sitzungen enden.
    let (_, k) = a.ruf("POST", "/api/konten/2/passwort", &admin, json!(null)).await;
    let l = k["link"].as_str().unwrap();
    assert!(a.einloesen(l, "", "ganz-neu-1").await.is_ok());
    assert_eq!(a.einloesen(l, "", "ganz-neu-2").await, Err(410));
    assert_eq!(a.ruf("POST", "/api/anmelden", "", json!({"name": "KIM", "passwort": "ganz-neu-1"})).await.0, 200);
    assert_eq!(a.ruf("POST", "/api/anmelden", "", json!({"name": "Kim", "passwort": "passwort2"})).await.0, 401);
    assert!(auth::einrichtungslink(&a.m).unwrap().is_none());
}

#[tokio::test]
async fn raten_wird_gebremst_und_fremde_seiten_abgelehnt() {
    let a = App::neu();
    a.klasse().await;
    for _ in 0..8 { assert_eq!(a.ruf("POST", "/api/anmelden", "", json!({"name": "Kim", "passwort": "falsch"})).await.0, 401); }
    assert_eq!(a.ruf("POST", "/api/anmelden", "", json!({"name": "Kim", "passwort": "passwort2"})).await.0, 429);
    let r = Request::builder().method("POST").uri("/api/abmelden").header("sec-fetch-site", "cross-site").body(Body::empty()).unwrap();
    assert_eq!(wege(a.m.clone()).oneshot(r).await.unwrap().status(), 403);
}

#[tokio::test]
async fn fotos_werden_geprueft_und_mit_dem_auftrag_geloescht() {
    let a = App::neu();
    let (admin, ..) = a.klasse().await;
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, json!({"fach": "Deutsch", "klasse": 10, "werk": "", "umfang": "mittel", "themen": [], "automatisch": false, "seiten": []})).await;
    let w = format!("/api/vorhaben/{}", v["id"]);
    assert_eq!(a.ruf("POST", &format!("{w}/hochgeladen"), &admin, json!(null)).await.0, 400, "weder Foto noch Thema");
    assert_eq!(a.roh("POST", &format!("{w}/foto"), &admin, Body::from("kein Bild"), "image/jpeg").await.status(), 400);
    assert_eq!(a.roh("POST", &format!("{w}/foto"), &admin, Body::from(vec![0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg").await.status(), 200);
    assert_eq!(std::fs::read_dir(a.m.fotos()).unwrap().count(), 1);
    assert_eq!(a.ruf("POST", &format!("{w}/hochgeladen"), &admin, json!(null)).await.0, 204);
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.1["phase"], json!("lesen"));
    assert_eq!(a.ruf("DELETE", &w, &admin, json!(null)).await.0, 204);
    assert_eq!(std::fs::read_dir(a.m.fotos()).unwrap().count(), 0);
}

#[tokio::test]
async fn lernpfad_gehoert_nur_einer_person() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    let datum = (db::heute() + chrono::Duration::days(5)).to_string();
    let neu = json!({"titel": "Arbeit", "datum": datum, "ziel": 2, "zettel": [z]});
    assert_eq!(a.ruf("POST", "/api/pfade", &kind, neu.clone()).await.0, 404, "nicht freigegeben");
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let (_, id) = a.ruf("POST", "/api/pfade", &kind, neu).await;
    let w = format!("/api/pfade/{id}");
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.0, 404);
    let lade = || async { a.ruf("GET", &w, &kind, json!(null)).await.1 };
    let p = lade().await;
    assert!(p["kurz"]["heute_offen"].as_u64().unwrap() > 0);
    let staende = |p: &Value| p["stationen"].as_array().unwrap().iter().map(|s| s["stand"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(staende(&p), ["dran", "gesperrt"]);
    let s = |i: usize| p["stationen"][i]["schritt"].clone();
    let f = |i: usize| p["stationen"][i]["fragen"][0].clone();
    let fertig = |s: Value, richtig: u32, gesamt: u32| { let (a, w, kind) = (&a, &w, &kind); async move { a.ruf("POST", &format!("{w}/station"), kind, json!({"schritt": s, "richtig": richtig, "gesamt": gesamt})).await } };
    let antworte = |f: Value, ok: bool| { let (a, kind) = (&a, &kind); async move { assert_eq!(a.ruf("POST", "/api/antwort", kind, json!({"frage": f, "richtig": ok})).await.0, 204) } };
    // Neues Material bleibt zu, auch wenn man es direkt anfragt.
    assert_eq!(fertig(s(1), 1, 1).await.0, 409);
    assert_eq!(fertig(s(0), 1, 1).await.1, json!(0), "ohne Antwort nicht geschafft");
    antworte(f(0), false).await;
    antworte(f(0), true).await;
    assert_eq!(fertig(s(0), 0, 1).await.1, json!(0), "beim ersten Versuch falsch: noch einmal");
    assert_eq!(fertig(s(0), 1, 1).await.1, json!(3));
    let p2 = lade().await;
    assert_eq!(staende(&p2), ["geschafft", "dran"]);
    assert!(p2["kurz"]["fortschritt"].as_u64().unwrap() > 0);
    assert_eq!(p2["probe"]["frei"], json!(false));
    assert_eq!(a.ruf("POST", &format!("{w}/probe"), &kind, json!(null)).await.0, 409, "auch direkt gesperrt");
    antworte(f(1), true).await;
    assert_eq!(p2["stationen"][1]["auffrischen"], json!([f(0)]), "alte Frage zum Festigen");
    assert_eq!(fertig(s(1), 9, 9).await.0, 400, "mehr Fragen als gestellt");
    assert_eq!(fertig(s(1), 2, 3).await.1, json!(1));
    assert_eq!(fertig(s(1), 4, 4).await.1, json!(3), "noch einmal für mehr Sterne");
    assert_eq!(fertig(s(1), 2, 3).await.1, json!(1));
    let k = lade().await["kurz"].clone();
    assert_eq!((&k["sterne"], &k["sterne_moeglich"]), (&json!(6), &json!(6)), "der beste Versuch zählt");
    let probe = || async { a.ruf("POST", &format!("{w}/probe"), &kind, json!(null)).await };
    assert_eq!(lade().await["probe"], json!({"bereit": true, "geschrieben": false, "frei": true, "note": null}));
    let (_, b) = probe().await;
    assert_eq!(b["thema"], json!("Buch"));
    a.ruf("POST", &format!("/api/bearbeitungen/{}/abgeben", b["id"]), &kind, json!(null)).await;
    assert_eq!(lade().await["probe"]["geschrieben"], json!(true));
    // Am nächsten Tag kommt erst die Wiederholung, dann Neues.
    a.m.db.tu("DELETE FROM etappen", []).unwrap();
    a.m.db.tu("DELETE FROM gelesen WHERE schritt = 1", []).unwrap();
    a.m.db.tu("UPDATE karten SET zuletzt = ?", [(db::heute() - chrono::Duration::days(3)).to_string()]).unwrap();
    let p3 = lade().await;
    assert_eq!((staende(&p3), p3["wiederholen"].as_array().unwrap().len()), (vec!["geschafft".to_string(), "gesperrt".into()], 1));
    antworte(f(0), true).await;
    assert_eq!(staende(&lade().await), ["geschafft", "dran"]);
    // Zurückgezogener Zettel verschwindet, der Pfad bleibt benutzbar.
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": false})).await;
    assert_eq!(a.ruf("GET", &w, &kind, json!(null)).await.1["kurz"]["heute_offen"], json!(0));
}

#[tokio::test]
async fn link_gibt_nur_gewaehlte_zettel_frei() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    let z2 = a.zettel("Anderes", &json!({}));
    let (_, e) = a.ruf("POST", "/api/einladungen", &admin, json!([z])).await;
    let link = e["link"].as_str().unwrap();
    assert_eq!(a.ruf("GET", &format!("/api/link/{link}"), "", json!(null)).await.1["zettel"], json!(["Buch"]));
    let titel = |s: String| { let a = &a; async move { a.ruf("GET", "/api/zettel", &s, json!(null)).await.1.as_array().unwrap().iter().map(|z| z["titel"].as_str().unwrap().to_string()).collect::<Vec<_>>() } };
    let neu = a.einloesen(link, "Alex", "passwort4").await.unwrap();
    assert_eq!(titel(neu.clone()).await, ["Buch"]);
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z2}"), &neu, json!(null)).await.0, 404);
    // Wer schon ein Konto hat, schaltet mit dem Link frei; mehrfaches Öffnen zählt nur einmal.
    assert!(titel(kind.clone()).await.is_empty());
    for _ in 0..2 { assert_eq!(a.ruf("POST", &format!("/api/link/{link}"), &kind, json!(null)).await.0, 204); }
    assert_eq!(titel(kind.clone()).await, ["Buch"]);
    let (_, alle) = a.ruf("GET", "/api/einladungen", &admin, json!(null)).await;
    assert_eq!((&alle[0]["genutzt"], &alle[0]["zettel"]), (&json!(2), &json!([z])));
    // Auswahl nachträglich ändern wirkt sofort.
    assert_eq!(a.ruf("PUT", &format!("/api/einladungen/{}", e["id"]), &admin, json!([z2])).await.0, 204);
    assert_eq!(titel(kind.clone()).await, ["Anderes"]);
    // Gesperrt: niemand Neues, Freigaben bleiben.
    a.ruf("DELETE", &format!("/api/einladungen/{}", e["id"]), &admin, json!(null)).await;
    assert_eq!(a.ruf("POST", &format!("/api/link/{link}"), &admin, json!(null)).await.0, 410);
    assert_eq!(titel(kind).await, ["Anderes"]);
}

#[tokio::test]
async fn chat_sieht_nur_die_person_selbst() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    assert_eq!(a.ruf("POST", "/api/chats", &kind, json!({"zettel": z})).await.0, 404, "nicht freigegeben");
    let (_, id) = a.ruf("POST", "/api/chats", &kind, json!({"zettel": null})).await;
    let w = format!("/api/chats/{id}");
    assert_eq!(a.roh("POST", &format!("{w}/bild"), &kind, Body::from("kein Bild"), "image/jpeg").await.status(), 400);
    let jpeg = || Body::from(vec![0xFF, 0xD8, 0xFF, 0xE0]);
    assert_eq!(a.roh("POST", &format!("{w}/bild"), &admin, jpeg(), "image/jpeg").await.status(), 404);
    assert_eq!(a.roh("POST", &format!("{w}/bild"), &kind, jpeg(), "image/jpeg").await.status(), 200);
    assert_eq!(a.ruf("POST", &w, &kind, json!({"text": " ", "bilder": []})).await.0, 400);
    assert_eq!(a.ruf("POST", &w, &kind, json!({"text": "Was ist das?", "bilder": [1]})).await.0, 204);
    assert_eq!(a.ruf("POST", &w, &kind, json!({"text": "Und?", "bilder": []})).await.0, 409, "erst die Antwort abwarten");
    let (_, c) = a.ruf("GET", &w, &kind, json!(null)).await;
    assert_eq!((&c["titel"], &c["nachrichten"][0]["bilder"], &c["nachrichten"][1]["stand"]), (&json!("Was ist das?"), &json!([1]), &json!("wartet")));
    assert_eq!(a.ruf("GET", "/api/chatbild/1", &kind, json!(null)).await.0, 200);
    for (art, w) in [("GET", w.as_str()), ("POST", &w), ("DELETE", &w), ("GET", "/api/chats/1/letzte"), ("GET", "/api/chatbild/1")] {
        assert_eq!(a.ruf(art, w, &admin, json!({"text": "x", "bilder": []})).await.0, 404, "{art} {w}");
    }
    assert_eq!(a.ruf("GET", "/api/chats", &admin, json!(null)).await.1, json!([]));
    assert_eq!(a.ruf("DELETE", &w, &kind, json!(null)).await.0, 204);
    assert_eq!(std::fs::read_dir(a.m.fotos()).unwrap().count(), 0);
}

#[tokio::test]
async fn eine_arbeit_ueber_mehrere_zettel() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    let z2 = a.zettel("Anderes", &json!({}));
    for z in [z, z2] { a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await; }
    let morgen = (db::heute() + chrono::Duration::days(1)).to_string();
    let (_, id) = a.ruf("POST", "/api/pfade", &kind, json!({"titel": "Arbeit", "datum": morgen, "ziel": 2, "zettel": [z, z2]})).await;
    let w = format!("/api/pfade/{id}/probe");
    assert_eq!(a.ruf("POST", &w, &kind, json!(null)).await.0, 409, "zweiter Zettel hat noch keine Arbeit");
    let auf = json!([{"text": "Neu", "punkte": 5, "loesung": "GEHEIM", "stufe": 3, "thema": "K"}]).to_string();
    a.m.db.tu("INSERT INTO probearbeiten (titel, zettel, schwer, minuten, aufgaben, gesamt) VALUES ('X', ?, 0, 45, ?, 1)", rusqlite::params![z2, auf]).unwrap();
    assert_eq!(a.ruf("POST", &w, &admin, json!(null)).await.0, 404);
    let (_, b) = a.ruf("POST", &w, &kind, json!(null)).await;
    assert_eq!((b["thema"].as_str(), b["aufgaben"].as_array().unwrap().len()), (Some("Arbeit"), 2));
    assert!(!b.to_string().contains("GEHEIM"));
    assert_eq!(a.ruf("POST", &w, &kind, json!(null)).await.1["id"], b["id"], "setzt fort");
    // Die zusammengesetzte Arbeit gehört nur zu diesem Pfad.
    let nr = a.m.db.zahl("SELECT id FROM probearbeiten WHERE pfad IS NOT NULL", []).unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/probearbeiten/{nr}/start"), &admin, json!(null)).await.0, 404);
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z}"), &admin, json!(null)).await.1["probearbeiten"].as_array().unwrap().len(), 1);
    // Ein Zettel zurückgezogen: Auch die Aufgaben daraus sind weg.
    a.ruf("PUT", &format!("/api/zettel/{z2}/freigabe"), &admin, json!({"freigegeben": false})).await;
    assert_eq!(a.ruf("GET", &format!("/api/bearbeitungen/{}", b["id"]), &kind, json!(null)).await.0, 404);
}

#[tokio::test]
async fn rueckmeldung_sieht_nur_die_person_selbst() {
    let a = App::neu();
    let (admin, kind, z, p) = a.klasse().await;
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let (_, b) = a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &kind, json!(null)).await;
    let w = format!("/api/bearbeitungen/{}", b["id"]);
    assert_eq!(a.ruf("POST", &format!("{w}/korrektur"), &kind, json!(null)).await.0, 400, "erst abgeben");
    a.ruf("POST", &format!("{w}/abgeben"), &kind, json!(null)).await;
    assert_eq!(a.ruf("POST", &format!("{w}/korrektur"), &admin, json!(null)).await.0, 404);
    for _ in 0..2 { assert_eq!(a.ruf("POST", &format!("{w}/korrektur"), &kind, json!(null)).await.1["korrektur"], json!("wartet")); }
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'korrektur'", []).unwrap(), 1, "nur einmal");
    // Leere Antworten brauchen keine KI: 0 Punkte, und die Note steht fest.
    ki::korrektur(&a.m, b["id"].as_i64().unwrap()).await.unwrap();
    let (_, b) = a.ruf("GET", &w, &kind, json!(null)).await;
    assert_eq!((&b["korrektur"], &b["punkte"], &b["note"]), (&json!("fertig"), &json!([0.0]), &json!(6.0)));
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.0, 404);
}

#[tokio::test]
async fn mit_internet_braucht_es_themen_aber_keine_fotos() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let morgen = (db::heute() + chrono::Duration::days(1)).to_string();
    let neu = |internet: bool, themen: Value, pfad: Value| json!({"fach": "Deutsch", "klasse": 10, "werk": "", "umfang": "mittel", "themen": themen, "automatisch": true, "seiten": [], "internet": internet, "pfad": pfad});
    assert_eq!(a.ruf("POST", "/api/vorhaben", &admin, neu(true, json!([" "]), json!(null))).await.0, 400, "Thema ist Pflicht");
    assert_eq!(a.ruf("POST", "/api/vorhaben", &kind, neu(true, json!(["X"]), json!(null))).await.0, 403);
    assert_eq!(a.ruf("POST", "/api/vorhaben", &admin, neu(true, json!(["X"]), json!({"titel": "", "datum": "2020-01-01", "ziel": 2}))).await.0, 400, "Datum vorbei");
    // Ohne Internet geht es ohne Fotos nicht weiter.
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, neu(false, json!(["X"]), json!(null))).await;
    assert_eq!(v["phase"], json!("hochladen"));
    assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{}/hochgeladen", v["id"]), &admin, json!(null)).await.0, 400);
    // Mit Internet wird gleich geschrieben, danach entsteht der Lernpfad.
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, neu(true, json!(["X", "Y"]), json!({"titel": "Test", "datum": morgen, "ziel": 2}))).await;
    assert_eq!((&v["phase"], &v["pfad"]), (&json!("erstellen"), &json!(null)));
    let id = v["id"].as_i64().unwrap();
    let z = a.zettel("Neu", &json!({"erklaerschritte": ["eins"]}));
    a.m.db.tu("UPDATE zettel SET vorhaben = ? WHERE ganz = ?", [id, z]).unwrap();
    let fertig = || async {
        a.m.db.tu("UPDATE auftraege SET status = 'fertig' WHERE vorhaben = ?", [id]).unwrap();
        a.m.db.tu("UPDATE vorhaben SET phase = 'erstellen' WHERE id = ?", [id]).unwrap();
        ki::weiter(&a.m, id).unwrap();
        a.ruf("GET", &format!("/api/vorhaben/{id}"), &admin, json!(null)).await.1["pfad"].clone()
    };
    let p = fertig().await;
    assert!(p.is_i64());
    a.m.db.tu("INSERT INTO zettel (id, vorhaben, ganz, thema, fach, klasse, aus_aufschrieben, inhalt, erstellt) SELECT 900, vorhaben, ganz, 'Y', fach, klasse, 0, inhalt, 1 FROM zettel WHERE ganz = ?", [z]).unwrap();
    assert_eq!(fertig().await, p, "ergänzt statt doppelt");
    assert_eq!(a.ruf("GET", &format!("/api/pfade/{p}"), &admin, json!(null)).await.1["stationen"].as_array().unwrap().len(), 2);
    assert_eq!(a.ruf("GET", &format!("/api/pfade/{p}"), &kind, json!(null)).await.0, 404);
}

#[tokio::test]
async fn fortschritt_ist_der_eigene() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    assert_eq!(a.ruf("GET", "/api/fortschritt", &kind, json!(null)).await.1, json!([]), "nicht freigegeben");
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let karte = |frage: u32, bewertung: u8| json!({"frage": {"zettel": z + 100, "frage": frage}, "richtig": true, "bewertung": bewertung});
    assert_eq!(a.ruf("POST", "/api/antwort", &kind, karte(0, 5)).await.0, 400);
    for (f, b) in [(0, 4), (1, 1)] { assert_eq!(a.ruf("POST", "/api/antwort", &kind, karte(f, b)).await.0, 204); }
    let k = a.ruf("GET", "/api/fortschritt", &kind, json!(null)).await.1[0].clone();
    assert_eq!((&k["fragen"], &k["gewusst"], &k["sicher"]), (&json!(2), &json!(1), &json!(0)));
    assert_eq!(a.ruf("GET", "/api/fortschritt", &admin, json!(null)).await.1[0]["gewusst"], json!(0));
}
