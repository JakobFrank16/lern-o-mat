//! Zweiter Schritt, PC verbinden, Tagesgrenze für Claude.

use super::*;

#[tokio::test]
async fn admin_meldet_sich_mit_code_aus_der_app_an() {
    use zweifaktor::tests::code_jetzt;
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let zweite = a.sitzung("Chef", "passwort1").await.unwrap();
    let w = "/api/zweifaktor";
    for art in ["GET", "PUT", "POST", "DELETE"] { assert_eq!(a.ruf(art, w, &kind, json!("x")).await.0, 403, "{art}"); assert_eq!(a.ruf(art, w, "", json!("x")).await.0, 401, "{art}"); }
    assert_eq!(a.ruf("PUT", w, &admin, json!("falsch")).await.0, 400, "erst das Passwort");
    let (_, neu) = a.ruf("PUT", w, &admin, json!("passwort1")).await;
    assert!(neu["link"].as_str().unwrap().contains(neu["schluessel"].as_str().unwrap()) && neu["link"].as_str().unwrap().starts_with("otpauth://totp/Lern-O-Mat:Chef?"));
    // Noch nicht bestätigt: Niemand ist ausgesperrt.
    assert!(a.sitzung("Chef", "passwort1").await.is_ok());
    assert_eq!(a.ruf("POST", w, &admin, json!("000")).await.0, 401);
    let erster = code_jetzt(&a.m, 0);
    let (s, codes) = a.ruf("POST", w, &admin, json!(erster)).await;
    assert_eq!((s, codes.as_array().unwrap().len()), (200, 8));
    assert_eq!(a.ruf("GET", w, &admin, json!(null)).await.1, json!({"an": true, "ersatz": 8}));
    assert_eq!(a.ruf("GET", "/api/ich", &zweite, json!(null)).await.0, 401, "andere Geräte sind abgemeldet");
    assert_eq!(a.ruf("PUT", w, &admin, json!("passwort1")).await.0, 400, "läuft schon, kein neues Geheimnis");

    let melde_an = |passwort: &str, code: &str| { let d = json!({"name": "Chef", "passwort": passwort, "code": code}); let a = &a; async move { a.ruf("POST", "/api/anmelden", "", d).await } };
    assert_eq!(melde_an("passwort1", "").await, (401, json!({"fehler": gemeinsam::CODE_FEHLT})));
    assert_ne!(melde_an("falsch", "").await.1, json!({"fehler": gemeinsam::CODE_FEHLT}), "ohne Passwort verrät nichts, dass es den Code gibt");
    assert_eq!(melde_an("passwort1", &erster).await.0, 401, "jeder Code gilt nur einmal");
    assert_eq!(melde_an("passwort1", &code_jetzt(&a.m, 1)).await.0, 200);
    a.m.zaehler.vergiss();
    let ersatz = codes[0].as_str().unwrap().to_lowercase();
    assert_eq!(melde_an("passwort1", &ersatz).await.0, 200);
    assert_eq!(melde_an("passwort1", &ersatz).await.0, 401, "Ersatzcode verbraucht");

    // Ein Link für ein neues Passwort umgeht den Code nicht.
    let id = a.m.db.zahl("SELECT id FROM nutzer WHERE admin", []).unwrap();
    let l = a.ruf("POST", &format!("/api/konten/{id}/passwort"), &admin, json!(null)).await.1["link"].clone();
    assert_eq!(a.einloesen(l.as_str().unwrap(), "", "passwort3").await, Err(401));
    assert_eq!(a.ruf("POST", "/api/link", "", json!({"link": l, "name": "", "passwort": "passwort3", "code": codes[1]})).await.0, 200);

    // Raten ist gebremst, auch mit richtigem Passwort.
    a.m.zaehler.vergiss();
    let mut letzter = 0;
    for _ in 0..7 { letzter = melde_an("passwort3", "123").await.0; }
    assert_eq!(letzter, 429);
    a.m.zaehler.vergiss();
    let neu = a.m.db.zahl("SELECT count(*) FROM ersatzcodes", []).unwrap();
    assert_eq!(neu, 6);
    zweifaktor::notausgang(&a.m.db, "Chef").unwrap();
    assert!(zweifaktor::notausgang(&a.m.db, "Niemand").is_err());
    a.m.bremse.vergiss();
    assert_eq!(melde_an("passwort3", "").await.0, 200);
}

#[tokio::test]
async fn pc_verbindet_sich_mit_einmaligem_code() {
    let pcs = Arc::new(std::sync::Mutex::new(vec![json!({"id": "alt1", "name": "PC-A", "connected": false}), json!({"id": "b2", "name": "PC-B", "connected": true})]));
    let (p1, p2, p3) = (pcs.clone(), pcs.clone(), pcs.clone());
    let app = Router::new()
        .route("/api/workers", get(move || async move { Json(json!(*p1.lock().unwrap())) }).post(move |h: axum::http::HeaderMap, Json(v): Json<Value>| async move {
            assert_eq!(h["authorization"], "Bearer geraet");
            p2.lock().unwrap().push(json!({"id": "neu", "name": v["name"], "connected": false}));
            Json(json!({"worker": {"id": "neu"}, "token": "worker-token"}))
        }))
        .route("/api/workers/{id}", delete(move |axum::extract::Path(id): axum::extract::Path<String>| async move { p3.lock().unwrap().retain(|w| w["id"] != id.as_str()); StatusCode::NO_CONTENT }));
    let mut l = anbieter::tests::anbieter(anbieter::Art::Connector, &anbieter::tests::server(app).await);
    l.geraet = "geraet".into();
    let a = App::mit(anbieter::tests::ki(Some(l), None), None);
    let (admin, kind, ..) = a.klasse().await;
    for (art, w) in [("GET", "/api/ki/pcs"), ("POST", "/api/ki/pcs"), ("DELETE", "/api/ki/pcs/b2")] { assert_eq!(a.ruf(art, w, &kind, json!(null)).await.0, 403); assert_eq!(a.ruf(art, w, "", json!(null)).await.0, 401); }
    let loese = |code: &str| { let d = json!({"code": code, "name": "PC-A"}); let a = &a; async move { a.ruf("POST", "/api/ki/verbinden", "", d).await } };
    assert_eq!(loese("").await.0, 401, "ohne Code nie");
    let c = a.ruf("POST", "/api/ki/pcs", &admin, json!(null)).await.1["code"].as_str().unwrap().to_string();
    assert_eq!(loese("AAAA-AAAA").await.0, 401);
    assert_eq!(loese(&c.to_lowercase().replace('-', " ")).await, (200, json!({"token": "worker-token", "id": "neu"})));
    assert_eq!(loese(&c).await.0, 401, "gilt nur einmal");
    let l = a.ruf("GET", "/api/ki/pcs", &admin, json!(null)).await.1;
    assert_eq!(l, json!([{"id": "b2", "name": "PC-B", "verbunden": true}, {"id": "neu", "name": "PC-A", "verbunden": false}]), "der alte Zugang desselben PCs ist weg");
    assert_eq!(a.ruf("DELETE", "/api/ki/pcs/b2", &admin, json!(null)).await.0, 204);
    assert_eq!(a.ruf("DELETE", "/api/ki/pcs/..%2Fdevices", &admin, json!(null)).await.0, 404);
    let c = a.ruf("POST", "/api/ki/pcs", &admin, json!(null)).await.1["code"].as_str().unwrap().to_string();
    a.m.koppler.laeuft_ab();
    assert_eq!(loese(&c).await.0, 401, "abgelaufen");
}

#[tokio::test]
async fn claude_hat_eine_tagesgrenze() {
    let mut ki = anbieter::tests::ki(Some(anbieter::tests::anbieter(anbieter::Art::Connector, "http://127.0.0.1:9")), None);
    ki.claude_je_tag = 2;
    let a = App::mit(ki, None);
    let (admin, ..) = a.klasse().await;
    let neu = |schreiber: &str| { let d = json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["X"], "automatisch": true, "seiten": [], "internet": true}); let (a, admin, wer) = (&a, &admin, schreiber.to_string()); async move { a.schreibt(admin, &wer).await; a.ruf("POST", "/api/vorhaben", admin, d).await.0 } };
    assert_eq!((neu("sonnet").await, neu("lokal").await, neu("opus").await, neu("sonnet").await, neu("lokal").await), (200, 200, 200, 400, 200));
    assert_eq!(a.ruf("GET", "/api/ki", &admin, json!(null)).await.1["claude_heute"], json!([2, 2]));
    a.m.db.tu("UPDATE vorhaben SET erstellt = erstellt - 90000", []).unwrap();
    assert_eq!(neu("opus").await, 200, "morgen geht es weiter");
}
