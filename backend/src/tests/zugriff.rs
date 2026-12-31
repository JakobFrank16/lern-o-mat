//! Zugriffsrechte: Freigaben, Links, Bremse, Bilder und Fotos.

use super::*;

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
    assert_eq!((b["note"].as_str(), &b["antworten"]), (Some("1"), &json!(["meins"])));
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
async fn gleichzeitiges_raten_umgeht_die_bremse_nicht() {
    let a = App::neu();
    a.klasse().await;
    let versuche = (0..30).map(|_| { let w = wege(a.m.clone()); tokio::spawn(async move {
        let r = Request::builder().method("POST").uri("/api/anmelden").header("content-type", "application/json").body(Body::from(json!({"name": "Chef", "passwort": "falsch"}).to_string())).unwrap();
        w.oneshot(r).await.unwrap().status().as_u16()
    }) }).collect::<Vec<_>>();
    let mut geprueft = 0;
    for v in versuche { if v.await.unwrap() == 401 { geprueft += 1; } }
    assert_eq!(geprueft, 8);
    assert_eq!(a.sitzung(&"x".repeat(201), "falsch").await, Err(401));
}

#[tokio::test]
async fn grosses_nur_bei_bildern_und_schutz_im_kopf() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let gross = |n: usize| Body::from([&[0xFF, 0xD8, 0xFF][..], &vec![0; n][..]].concat());
    for w in ["/api/anmelden", "/api/registrieren", "/api/link"] { assert_eq!(a.roh("POST", w, "", gross(20_000), "application/json").await.status(), 413, "{w}"); }
    assert_eq!(a.roh("POST", "/api/gruppen", &admin, gross(1_100_000), "application/json").await.status(), 413);
    let (_, c) = a.ruf("POST", "/api/chats", &kind, json!({"zettel": null})).await;
    assert_eq!(a.roh("POST", &format!("/api/chats/{c}/bild"), &kind, gross(4_000_000), "image/jpeg").await.status(), 200);
    assert_eq!(a.roh("POST", "/api/themenliste", &admin, gross(4_000_000), "image/jpeg").await.status(), 200);
    let r = a.roh("GET", "/api/gesund", "", Body::empty(), "").await;
    assert!(r.headers().contains_key("strict-transport-security"));

    let regeln = inhaltsregeln("<script type=\"module\">abc</script><script src=\"/start.js\" defer></script><p></p><script>\nx</script>");
    let skripte = regeln.split(';').find(|r| r.contains("script-src")).unwrap();
    // Prüfsumme von „abc“ aus dem Standard zu SHA-256.
    assert!(skripte.contains("'sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0='") && skripte.matches("sha256-").count() == 2 && !skripte.contains("unsafe-inline"));
}

#[tokio::test]
async fn bilder_gehen_mit_dem_konto() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let (_, c) = a.ruf("POST", "/api/chats", &kind, json!({"zettel": null})).await;
    assert_eq!(a.roh("POST", &format!("/api/chats/{c}/bild"), &kind, Body::from(vec![0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg").await.status(), 200);
    assert_eq!(a.ruf("DELETE", "/api/konten/2", &admin, json!(null)).await.0, 204);
    assert_eq!(std::fs::read_dir(a.m.fotos()).unwrap().count(), 0);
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
