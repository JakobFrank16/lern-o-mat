//! KI: Chat und Erstellung mit falschem Server, eigenem Rechner und Cloud.

use super::*;

#[tokio::test]
async fn chat_kennt_nur_freigegebenes_und_das_profil() {
    let (url, gesehen) = falsche_ki(|_| "Gern!".into()).await;
    let a = App::mit(cloud(&url), None);
    let (admin, _, z, p) = a.klasse().await;
    a.m.db.tu("UPDATE zettel SET inhalt = json_set(inhalt, '$.ueberblick', 'ZETTELSTOFF', '$.fragen[0].frage', 'QUIZSTOFF')", []).unwrap();
    let (s, _, g) = a.mitglied(&admin, "Alex").await;
    tokio::spawn(chat::arbeite(a.m.clone()));
    assert_eq!(a.ruf("GET", "/api/ki/hinweis", &s, json!(null)).await.1["cloud"], json!("Mistral"));
    assert_eq!(a.ruf("PUT", "/api/profil", &s, json!({"land": "Bayern", "schulart": "Realschule", "klasse": 9, "thema": "Optik"})).await.0, 204);
    assert_eq!(a.ruf("PUT", "/api/profil", &s, json!({"land": "Atlantis"})).await.0, 400);
    // Fragt und liefert, was die KI dabei zu sehen bekam.
    let frage = |s: String, chat: Value| { let (a, gesehen) = (&a, &gesehen); async move {
        let w = format!("/api/chats/{chat}");
        assert_eq!(a.ruf("POST", &w, &s, json!({"text": "Hilf mir", "bilder": []})).await.0, 204);
        bis("Antwort", || async { a.ruf("GET", &format!("{w}/letzte"), &s, json!(null)).await.1["stand"] == json!("fertig") }).await;
        gesehen.lock().unwrap().last().unwrap().clone()
    } };
    a.gib(&admin, g, z, "quiz", None).await;
    let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": z})).await;
    let t = frage(s.clone(), c.clone()).await;
    assert!(t.contains("Realschule in Bayern, Klasse 9") && t.contains("Optik") && t.contains("QUIZSTOFF"));
    assert!(t.contains("Der erste Satz ist schon die Antwort") && !t.contains("Überlege") && !t.contains("{ART}"));
    assert!(!t.contains("ZETTELSTOFF"), "Lernzettel ist nicht freigegeben");
    // Dasselbe gilt für den Text, den man in eine eigene KI mitnimmt.
    let mitnehmen = format!("/api/chats/{c}/stoff");
    assert_eq!(a.ruf("GET", &mitnehmen, &s, json!(null)).await, (200, json!("")));
    assert_eq!(a.ruf("GET", &mitnehmen, &admin, json!(null)).await.0, 404, "fremdes Gespräch");
    assert!(!t.contains("Alex") && !t.contains("example.org"), "keine Personendaten an die KI");
    let f = a.gib(&admin, g, z, "lesen", None).await;
    assert!(frage(s.clone(), c.clone()).await.contains("ZETTELSTOFF"));
    let t = a.ruf("GET", &mitnehmen, &s, json!(null)).await.1.to_string();
    assert!(t.contains("ZETTELSTOFF") && !t.contains("QUIZSTOFF"));
    a.ruf("DELETE", &format!("/api/freigaben/{f}"), &admin, json!(null)).await;
    assert_eq!(a.ruf("GET", &mitnehmen, &s, json!(null)).await.1, json!(""), "zurückgenommen");
    assert!(!frage(s.clone(), c).await.contains("ZETTELSTOFF"), "zurückgenommen");

    // Probearbeit: Musterlösung erst nach der Abgabe, und nur die eigene.
    a.gib(&admin, g, z, "probe", Some(p)).await;
    let (_, b) = a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &s, json!(null)).await;
    assert_eq!(a.ruf("POST", "/api/chats", &admin, json!({"zettel": null, "probe": b["id"]})).await.0, 404);
    let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": null, "probe": b["id"]})).await;
    let t = frage(s.clone(), c.clone()).await;
    assert!(t.contains("noch nicht abgegeben") && !t.contains("GEHEIM"));
    assert!(t.contains("Verrate nie") && t.contains("Hilf mir\\n\\n(Hinweis des Programms") && !t.contains("Der erste Satz ist schon die Antwort"), "vor der Abgabe nur Denkanstöße");
    a.ruf("POST", &format!("/api/bearbeitungen/{}/abgeben", b["id"]), &s, json!(null)).await;
    let t = frage(s.clone(), c).await;
    assert!(t.contains("GEHEIM") && !t.contains("Hinweis des Programms"));
    // Der Admin chattet genauso.
    let (_, c) = a.ruf("POST", "/api/chats", &admin, json!({"zettel": z})).await;
    assert!(frage(admin.clone(), c).await.contains("ZETTELSTOFF"));
    // Zu schnell hintereinander.
    let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": null})).await;
    a.m.db.tu("UPDATE nachrichten SET am = ?", [db::jetzt()]).unwrap();
    a.m.db.tu("INSERT INTO nachrichten (chat, von_ki, text, am) SELECT ?1, 0, 'x', ?2 FROM nachrichten LIMIT 6", rusqlite::params![c.as_i64(), db::jetzt()]).unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/chats/{c}"), &s, json!({"text": "noch eine", "bilder": []})).await.0, 429);
}

#[tokio::test]
async fn fragen_gehen_in_die_cloud_bis_die_menge_leer_ist() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    // Der eigene KI-Rechner lässt sich im Test ein- und ausschalten.
    let an = Arc::new(AtomicBool::new(true));
    let (x, y) = (an.clone(), an.clone());
    let eigener = anbieter::tests::server(Router::new()
        .route("/v1/models", get(move || { let an = x.load(SeqCst); async move { Json(json!({"data": if an { json!([{"id": "test"}]) } else { json!([]) }})) } }))
        .route("/v1/chat/completions", post(move |Json(v): Json<Value>| { let an = y.load(SeqCst); async move {
            if !an { return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": {"code": "no_worker"}}))).into_response(); }
            if v["stream"] == json!(true) { return ([(header::CONTENT_TYPE, "text/event-stream")], format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": {"content": "eigener"}}]}))).into_response(); }
            Json(json!({"choices": [{"message": {"content": "eigener"}}]})).into_response()
        } }))).await;
    let (wolke, _) = falsche_ki(|_| "wolke".into()).await;
    let a = App::mit(anbieter::tests::ki(Some(anbieter::tests::anbieter(anbieter::Art::Connector, &eigener)), Some(anbieter::tests::anbieter(anbieter::Art::Cloud("Cloudflare"), &wolke))), None);
    let (admin, kind, ..) = a.klasse().await;
    for s in [&admin, &kind] { assert_eq!(a.ruf("GET", "/api/ki/hinweis", s, json!(null)).await.1, json!({"cloud": "Cloudflare"})); }
    tokio::spawn(chat::arbeite(a.m.clone()));
    let frage = |s: String| { let a = &a; async move {
        let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": null})).await;
        assert_eq!(a.ruf("POST", &format!("/api/chats/{c}"), &s, json!({"text": "Hallo", "bilder": []})).await.0, 204);
        let w = format!("/api/chats/{c}/letzte");
        bis("Antwort", || async { a.ruf("GET", &w, &s, json!(null)).await.1["stand"] == json!("fertig") }).await;
        a.ruf("GET", &w, &s, json!(null)).await.1["text"].as_str().unwrap().to_string()
    } };
    assert_eq!((frage(admin.clone()).await.as_str(), frage(kind.clone()).await.as_str()), ("wolke", "wolke"), "auch der Admin, obwohl sein Rechner an ist");
    an.store(false, SeqCst);
    assert_eq!((frage(admin.clone()).await.as_str(), frage(kind.clone()).await.as_str()), ("wolke", "wolke"));
    // Ist die Menge weg und der Rechner aus, nimmt der Chat nichts mehr an und verbraucht nichts.
    a.m.db.tu("INSERT INTO ki_protokoll (am, zweck, anbieter, modell, dauer, eingabe, ausgabe, ergebnis) VALUES (?, 'chat', 'Cloudflare', 'test', 1, 990000, 0, 'gut')", [db::jetzt()]).unwrap();
    let (_, c) = a.ruf("POST", "/api/chats", &kind, json!({"zettel": null})).await;
    let w = format!("/api/chats/{c}");
    let (s, v) = a.ruf("POST", &w, &kind, json!({"text": "Noch eine", "bilder": []})).await;
    assert!(s == 429 && v["fehler"].as_str().unwrap().contains("Morgen geht es weiter"), "{s} {v}");
    assert_eq!(a.ruf("GET", &w, &kind, json!(null)).await.1["nachrichten"], json!([]));
    an.store(true, SeqCst);
    assert_eq!(frage(admin).await, "eigener");
    assert_eq!(frage(kind).await, "eigener", "der eigene Rechner springt für alle ein");
}

#[tokio::test]
async fn viele_chatten_gleichzeitig() {
    let (url, _) = falsche_ki(|f| format!("Echo {}", f.split("Nummer ").last().and_then(|x| x.split('"').next()).unwrap_or("?"))).await;
    let a = App::mit(cloud(&url), None);
    let (admin, ..) = a.klasse().await;
    let mut leute = vec![];
    for i in 0..12 {
        let n = a.m.db.neu("INSERT INTO nutzer (name, passwort, seit) VALUES (?, '', 1)", [format!("P{i}")]).unwrap();
        let (_, l) = a.ruf("POST", &format!("/api/konten/{n}/passwort"), &admin, json!(null)).await;
        let s = a.einloesen(l["link"].as_str().unwrap(), "", "passwort7").await.unwrap();
        let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": null})).await;
        assert_eq!(a.ruf("POST", &format!("/api/chats/{c}"), &s, json!({"text": format!("Nummer {i}"), "bilder": []})).await.0, 204);
        leute.push((s, c));
    }
    tokio::spawn(chat::arbeite(a.m.clone()));
    for (i, (s, c)) in leute.iter().enumerate() {
        let w = format!("/api/chats/{c}/letzte");
        bis("alle Antworten", || async { a.ruf("GET", &w, s, json!(null)).await.1["stand"] == json!("fertig") }).await;
        assert_eq!(a.ruf("GET", &w, s, json!(null)).await.1["text"], json!(format!("Echo {i}")), "jede Person bekommt ihre Antwort");
    }
}

#[tokio::test]
async fn antwort_landet_nie_in_einem_fremden_gespraech() {
    // Die KI hält jede Antwort zurück, bis der Test sie freigibt.
    let (gefragt, frei) = (Arc::new(tokio::sync::Semaphore::new(0)), Arc::new(tokio::sync::Semaphore::new(0)));
    let (g, f) = (gefragt.clone(), frei.clone());
    let app = Router::new().route("/v1/chat/completions", post(move |Json(v): Json<Value>| { let (g, f) = (g.clone(), f.clone()); async move {
        g.add_permits(1);
        f.acquire().await.unwrap().forget();
        let teil = json!({"choices": [{"delta": {"content": if v["messages"].to_string().contains("Kims Geheimnis") { "Zu Kims Geheimnis" } else { "Für den Chef" }}}]});
        ([(header::CONTENT_TYPE, "text/event-stream")], format!("data: {teil}\n\ndata: [DONE]\n\n"))
    } }));
    let a = App::mit(cloud(&anbieter::tests::server(app).await), None);
    let (admin, kind, ..) = a.klasse().await;
    tokio::spawn(chat::arbeite(a.m.clone()));
    let frage = |s: String, text: &'static str| { let a = &a; async move {
        let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": null})).await;
        assert_eq!(a.ruf("POST", &format!("/api/chats/{c}"), &s, json!({"text": text, "bilder": []})).await.0, 204);
        c
    } };
    let c = frage(kind.clone(), "Kims Geheimnis").await;
    gefragt.acquire().await.unwrap().forget();
    a.ruf("DELETE", &format!("/api/chats/{c}"), &kind, json!(null)).await;
    let c2 = frage(admin.clone(), "Hallo").await;
    assert_eq!(c, c2, "die Nummer wird neu vergeben, sonst prüft der Test nichts");
    gefragt.acquire().await.unwrap().forget();
    // Der Zeitpunkt darf nicht der einzige Unterschied sein: Beide Fragen fallen oft in dieselbe Sekunde.
    frei.add_permits(1);
    let w = format!("/api/chats/{c2}/letzte");
    for _ in 0..25 {
        assert!(!a.ruf("GET", &w, &admin, json!(null)).await.1["text"].as_str().unwrap().contains("Kim"));
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    frei.add_permits(1);
    bis("eigene Antwort", || async { a.ruf("GET", &w, &admin, json!(null)).await.1["text"] == json!("Für den Chef") }).await;
}

#[tokio::test]
async fn antwort_aus_eigener_ki_einfuegen() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let neu = |s: String| { let a = &a; async move { a.ruf("POST", "/api/chats", &s, json!({"zettel": null})).await.1 } };
    let c = neu(kind.clone()).await;
    let (w, ein) = (format!("/api/chats/{c}"), format!("/api/chats/{c}/einfuegen"));
    assert_eq!(a.ruf("POST", &ein, &admin, json!({"frage": "F", "antwort": "A"})).await.0, 404, "fremdes Gespräch");
    assert_eq!(a.ruf("POST", &ein, "", json!({"frage": "F", "antwort": "A"})).await.0, 401);
    for (f, x) in [("", "A"), ("F", " "), ("F", &*"x".repeat(20_001))] { assert_eq!(a.ruf("POST", &ein, &kind, json!({"frage": f, "antwort": x})).await.0, 400); }
    assert_eq!(a.ruf("POST", &ein, &kind, json!({"frage": "Was ist ATP?", "antwort": "Energie."})).await.0, 204);
    let g = a.ruf("GET", &w, &kind, json!(null)).await.1;
    assert_eq!((&g["titel"], g["nachrichten"].as_array().unwrap().len(), &g["nachrichten"][1]["text"], &g["nachrichten"][1]["herkunft"]), (&json!("Was ist ATP?"), 2, &json!("Energie."), &json!("eingefuegt")));
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.0, 404, "auch der Admin sieht es nicht");

    // Eine wartende Frage ist damit beantwortet, eine andere bleibt unberührt.
    assert_eq!(a.ruf("POST", &w, &kind, json!({"text": "Und ADP?", "bilder": []})).await.0, 204);
    assert_eq!(a.ruf("POST", &ein, &kind, json!({"frage": "Etwas anderes", "antwort": "X"})).await.0, 409);
    assert_eq!(a.ruf("POST", &ein, &kind, json!({"frage": "Und ADP?", "antwort": "Weniger Energie.", "geraet": true})).await.0, 204);
    let n = a.ruf("GET", &w, &kind, json!(null)).await.1["nachrichten"].clone();
    assert_eq!((n.as_array().unwrap().len(), &n[3]["text"], &n[3]["stand"], &n[3]["herkunft"], &n[2]["herkunft"]), (4, &json!("Weniger Energie."), &json!("fertig"), &json!("geraet"), &json!("server")));

    // Die KI schreibt gerade: nicht dazwischenfunken.
    a.ruf("POST", &w, &kind, json!({"text": "Drei", "bilder": []})).await;
    a.m.db.tu("UPDATE nachrichten SET stand = 'laeuft' WHERE stand = 'wartet'", []).unwrap();
    assert_eq!(a.ruf("POST", &ein, &kind, json!({"frage": "Drei", "antwort": "X"})).await.0, 409);

    // Eingefügtes verbraucht keine der 40 Fragen am Tag.
    let c = neu(kind.clone()).await;
    for i in 0..8 { assert_eq!(a.ruf("POST", &format!("/api/chats/{c}/einfuegen"), &kind, json!({"frage": format!("F{i}"), "antwort": "A"})).await.0, 204); }
    assert_eq!(a.ruf("POST", &format!("/api/chats/{c}"), &kind, json!({"text": "echte Frage", "bilder": []})).await.0, 204);
}

#[tokio::test]
async fn loeschen_gibt_keine_neuen_fragen() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let frage = |s: String| { let a = &a; async move {
        let (_, c) = a.ruf("POST", "/api/chats", &s, json!({"zettel": null})).await;
        let r = a.ruf("POST", &format!("/api/chats/{c}"), &s, json!({"text": "Hilf mir", "bilder": []})).await.0;
        a.ruf("DELETE", &format!("/api/chats/{c}"), &s, json!(null)).await;
        r
    } };
    for _ in 0..6 { assert_eq!(frage(kind.clone()).await, 204); }
    assert_eq!(frage(kind.clone()).await, 429);
    for _ in 0..8 { assert_eq!(frage(admin.clone()).await, 204, "der Admin hat keine Grenze"); }

    // Auch Bewertungen kosten: 20 am Tag, danach bleibt die Arbeit ohne Rückmeldung, aber abgegeben.
    let b = App::mit(cloud("http://127.0.0.1:9"), None);
    let (admin, kind, z, p) = b.klasse().await;
    b.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    for i in 0..21 {
        let (_, x) = b.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &kind, json!(null)).await;
        let w = format!("/api/bearbeitungen/{}", x["id"]);
        b.ruf("PUT", &format!("{w}/antworten"), &kind, json!(["Antwort"])).await;
        let (_, x) = b.ruf("POST", &format!("{w}/abgeben"), &kind, json!(null)).await;
        assert_eq!((&x["abgegeben"], &x["korrektur"]), (&json!(true), &json!(if i < 20 { "wartet" } else { "keine" })), "{i}");
        if i == 20 { assert_eq!(b.ruf("POST", &format!("{w}/korrektur"), &kind, json!(null)).await.0, 429); }
    }
}

#[tokio::test]
async fn abbrechen_haelt_die_ki_wirklich_an() {
    // Langsam genug, um mittendrin abzubrechen.
    let ((ki, gesehen), (netz, _)) = (falsche_ki(|f| { std::thread::sleep(std::time::Duration::from_millis(150)); schreibt(f) }).await, falsches_netz().await);
    let a = App::mit(cloud(&ki), Some(netz));
    let (admin, ..) = a.klasse().await;
    tokio::spawn(ki::arbeite(a.m.clone()));
    let neu = || async { a.ruf("POST", "/api/vorhaben", &admin, json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [], "internet": true})).await.1 };
    let zahl = |was: &str| a.m.db.zahl(&format!("SELECT count(*) FROM {was}"), []).unwrap();
    let vorher = zahl("lernzettel");
    let v = neu().await;
    assert_eq!(v["offen"], json!(true));
    bis("der Lernzettel wird geschrieben", || async { zahl("auftraege WHERE art = 'zettel' AND status = 'laeuft'") == 1 && gesehen.lock().unwrap().iter().any(|f| f.contains("Erstelle einen Lernzettel")) }).await;
    assert_eq!(a.ruf("DELETE", &format!("/api/vorhaben/{}", v["id"]), &admin, json!(null)).await.0, 204);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let danach = gesehen.lock().unwrap().len();
    tokio::time::sleep(std::time::Duration::from_millis(900)).await;
    assert_eq!((gesehen.lock().unwrap().len(), zahl("auftraege"), zahl("lernzettel")), (danach, 0, vorher), "nach dem Abbrechen fragt niemand mehr");
    // Der nächste Auftrag läuft normal. Bricht man nur den Rest ab, bleibt der Lernzettel.
    let v = neu().await;
    let w = format!("/api/vorhaben/{}", v["id"]);
    bis("der Lernzettel ist da", || async { let v = a.ruf("GET", &w, &admin, json!(null)).await.1; v["phase"] == json!("fertig") && v["zettel"].is_i64() && v["offen"] == json!(true) }).await;
    assert_eq!(a.ruf("DELETE", &w, &admin, json!(null)).await.0, 204);
    assert_eq!((zahl("auftraege"), zahl("lernzettel")), (0, vorher + 1));
}

#[tokio::test]
async fn vom_thema_zum_lernzettel_mit_quellen() {
    let ((ki, _), (netz, _)) = (falsche_ki(schreibt).await, falsches_netz().await);
    let a = App::mit(mit_pc(&ki), Some(netz));
    let (admin, ..) = a.klasse().await;
    tokio::spawn(ki::arbeite(a.m.clone()));
    let (s, v) = a.ruf("POST", "/api/vorhaben", &admin, json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [], "internet": true})).await;
    assert_eq!(s, 200);
    let id = v["id"].as_i64().unwrap();
    bis("alles erstellt", || async { a.m.db.zahl("SELECT count(*) FROM probearbeiten WHERE titel = 'Zellatmung'", []).unwrap() == 2 && a.m.db.zahl("SELECT count(*) FROM auftraege WHERE status != 'fertig'", []).unwrap() == 0 }).await;
    let gefragt = |wer: &str| a.m.db.zahl(&format!("SELECT count(*) FROM ki_protokoll WHERE zweck IN ('quizfragen', 'probearbeit') AND anbieter {wer} 'Mistral'"), []).unwrap();
    assert!(gefragt("=") == 0 && gefragt("!=") > 0, "Quizfragen und Probearbeiten kosten nichts in der Cloud");
    let v = a.ruf("GET", &format!("/api/vorhaben/{id}"), &admin, json!(null)).await.1;
    assert_eq!((&v["phase"], &v["fehler"]), (&json!("fertig"), &json!([])));
    let z = a.ruf("GET", &format!("/api/zettel/{}", v["zettel"]), &admin, json!(null)).await.1;
    let i = &z["kapitel"][0]["inhalt"];
    let q = i["quellen"].as_array().unwrap();
    assert_eq!(q.len(), 2, "nur Bildungsplan und erlaubte Fachseite: {q:?}");
    assert_eq!(q[0]["url"], json!("https://www.bildungsplaene-bw.de/,Lde/BP2016BW_ALLG_GYM_BIO.V2_IK_11-12-BF_01"));
    assert!(q[0]["fassung"].as_str().unwrap().contains("(V2) 08.03.2022") && q[0]["herausgeber"].as_str().unwrap().contains("Kultus"));
    assert_eq!((&q[1]["url"], &q[1]["datum"], &q[1]["abgerufen"]), (&json!("https://www.bpb.de/zellatmung"), &json!("01.02.2025"), &json!(db::heute().format("%d.%m.%Y").to_string())));
    assert_eq!(i["empfehlungen"], json!(["3.4.1 Zellatmung: die Gärung mit der Zellatmung vergleichen"]), "Wortlaut des Plans, erfundene Nummern fallen weg");
    assert!(i["fragen"].as_array().unwrap().len() >= 12);
    // Zwei Arbeiten, beide mit leichten, mittleren und schweren Aufgaben.
    let p = z["probearbeiten"].as_array().unwrap();
    assert_eq!(p.iter().map(|p| p["schwer"].as_bool().unwrap()).collect::<Vec<_>>(), [false, false]);
    let stufen = |p: &Value| { let (a, admin, w) = (&a, &admin, format!("/api/probearbeiten/{}", p["id"])); async move { a.ruf("GET", &w, admin, json!(null)).await.1["aufgaben"].as_array().unwrap().iter().map(|x| x["stufe"].as_u64().unwrap()).collect::<Vec<_>>() } };
    assert_eq!({ let (mut x, mut y) = (stufen(&p[0]).await, stufen(&p[1]).await); for s in [&mut x, &mut y] { assert!(s.len() >= 10, "{s:?}"); s.sort_unstable(); s.dedup(); } (x, y) }, (vec![1, 2, 3], vec![1, 2, 3]));
    // Tipps verraten die Antwort nicht.
    let h = a.ruf("GET", &format!("/api/hilfe/{}/{}", z["kapitel"][0]["id"], i["fragen"][0]["id"]), &admin, json!(null)).await.1;
    assert_eq!((&h["tipps"], &h["erklaerung"]), (&json!(["Denk an Obst."]), &json!("Weil es so ist.")));
    let k = a.ruf("GET", "/api/ki", &admin, json!(null)).await.1;
    assert!(k["heute"].as_i64().unwrap() > 0 && k["verbrauch"].as_array().unwrap().iter().any(|v| v["zweck"] == json!("recherche")));
}

#[tokio::test]
async fn claude_schreibt_lernzettel_nur_wenn_gewaehlt() {
    let (netz, _) = falsches_netz().await;
    let (pc, gesehen) = falscher_connector("").await;
    let neu = |internet: bool| json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [], "internet": internet});
    let ohne = App::mit(cloud(&pc), None);
    let (admin, ..) = ohne.klasse().await;
    let (s, f) = ohne.ruf("PUT", "/api/ki/schreiber", &admin, json!("opus")).await;
    assert!(s == 400 && f.to_string().contains("nicht eingerichtet"), "{f}");
    assert_eq!(ohne.ruf("GET", "/api/ki", &admin, json!(null)).await.1["claude"], json!(null));

    // Auch mit Cloud-Dienst geht der Auftrag zu Claude und nirgends sonst hin.
    let a = App::mit(mit_pc(&pc), Some(netz));
    let (admin, kind, ..) = a.klasse().await;
    assert_eq!(a.ruf("PUT", "/api/ki/schreiber", &kind, json!("opus")).await.0, 403);
    let mut geschickt = neu(false);
    geschickt["schreiber"] = json!("opus");
    assert_eq!(a.ruf("POST", "/api/vorhaben", &admin, geschickt).await.1["angaben"]["schreiber"], json!("lokal"), "es zählt nur die Einstellung");
    a.schreibt(&admin, "sonnet").await;
    tokio::spawn(ki::arbeite(a.m.clone()));
    let von = |wer: &str| a.m.db.alle("SELECT DISTINCT zweck FROM ki_protokoll WHERE anbieter = ? ORDER BY zweck", [wer], |r| r.get::<_, String>(0)).unwrap();
    let fertig = || async { a.m.db.zahl("SELECT count(*) FROM auftraege WHERE status != 'fertig'", []).unwrap() == 0 };
    assert_eq!(a.ruf("POST", "/api/vorhaben", &admin, neu(true)).await.0, 200);
    bis("Claude fertig", fertig).await;
    assert_eq!(von("Claude"), ["bebildern", "recherche", "zettel"]);
    assert!(!von("Mistral").iter().any(|z| ["bebildern", "recherche", "zettel"].contains(&z.as_str())) && von("Eigener KI-Rechner").contains(&"probearbeit".to_string()));
    assert_eq!(a.ruf("GET", "/api/ki", &admin, json!(null)).await.1["claude"], json!(""), "bereit");
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM zettel WHERE thema = 'Zellatmung'", []).unwrap(), 1);
    let zahl = || a.m.db.zahl("SELECT count(*) FROM ki_protokoll WHERE anbieter = 'Claude'", []).unwrap();
    let vorher = zahl();
    // Seiten von Mitschülern bleiben beim eigenen Rechner, samt Recherche und Grafiken. Die eigenen Aufschriebe darf Claude lesen, mit und ohne Internet.
    a.schreibt(&admin, "opus").await;
    for (fremd, internet) in [(true, true), (true, false), (false, true), (false, false)] {
        let vor = zahl();
        let wort = if fremd { "FREMDTEXT" } else { "HEFTTEXT" };
        let seite = a.m.db.neu("INSERT INTO seiten (fach, text, erstellt, fremd) VALUES ('Biologie', ?, 1, ?)", rusqlite::params![format!("# Zellatmung\n{wort} Glucose wird mit Sauerstoff abgebaut, in jeder lebenden Zelle. ").repeat(12), fremd]).unwrap();
        let mut heft = neu(internet);
        heft["seiten"] = json!([seite]);
        let (s, v) = a.ruf("POST", "/api/vorhaben", &admin, heft).await;
        assert_eq!((s, &v["angaben"]["schreiber"]), (200, &json!("opus")));
        if v["phase"] == json!("hochladen") { assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{}/hochgeladen", v["id"]), &admin, json!(null)).await.0, 204); }
        bis("mit Heft fertig", || async { fertig().await && a.m.db.zahl("SELECT count(*) FROM zettel WHERE vorhaben = ? AND aus_aufschrieben = 1", [v["id"].as_i64()]).unwrap() == 1 }).await;
        assert_eq!(zahl() > vor, !fremd, "fremd {fremd}, Internet {internet}");
    }
    let an_claude = |wort: &str| gesehen.lock().unwrap().iter().any(|(modell, text)| modell.starts_with("claude") && text.contains(wort));
    assert!(an_claude("HEFTTEXT") && !an_claude("FREMDTEXT") && zahl() > vorher);
    let vorher = zahl();
    a.schreibt(&admin, "lokal").await;
    assert_eq!(a.ruf("POST", "/api/vorhaben", &admin, neu(true)).await.0, 200);
    bis("lokal fertig", fertig).await;
    assert_eq!(zahl(), vorher);
}

#[tokio::test]
async fn claude_und_eigener_rechner_halten_sich_nicht_auf() {
    let neu = || json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [], "internet": true});
    // Einmal fehlt Ollama, einmal ist das Claude-Limit erreicht. Der ältere Auftrag wartet, der andere wird fertig.
    for (kaputt, erst, dann) in [("test", "lokal", "sonnet"), ("claude-code/sonnet", "sonnet", "lokal")] {
        let ki = anbieter::tests::ki(Some(anbieter::tests::anbieter(anbieter::Art::Connector, &falscher_connector(kaputt).await.0)), None);
        let a = App::mit(ki, Some(falsches_netz().await.0));
        let (admin, ..) = a.klasse().await;
        let mut ids = vec![];
        for s in [erst, dann] { a.schreibt(&admin, s).await; ids.push(a.ruf("POST", "/api/vorhaben", &admin, neu()).await.1["id"].as_i64().unwrap()); }
        tokio::spawn(ki::arbeite(a.m.clone()));
        let da = |v: i64| a.m.db.zahl("SELECT count(*) FROM zettel WHERE vorhaben = ?", [v]).unwrap();
        bis(&format!("{dann} überholt {erst}"), || async { da(ids[1]) == 1 }).await;
        assert_eq!(da(ids[0]), 0);
    }
}

#[tokio::test]
async fn alte_auftraege_holen_die_recherche_nach() {
    let ((ki, _), (netz, _)) = (falsche_ki(schreibt).await, falsches_netz().await);
    let a = App::mit(cloud(&ki), Some(netz));
    let (admin, ..) = a.klasse().await;
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [], "internet": true})).await;
    let id = v["id"].as_i64().unwrap();
    // So hat die alte Fassung den Auftrag hinterlassen, und einmal ist er schon gescheitert.
    assert_eq!(a.m.db.tu("UPDATE auftraege SET art = 'zettel', status = 'fehler', fehler = 'x' WHERE vorhaben = ? AND art = 'recherche'", [id]).unwrap(), 1);
    a.m.db.tu("UPDATE vorhaben SET phase = 'fertig' WHERE id = ?", [id]).unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{id}/nochmal"), &admin, json!(null)).await.0, 204);
    tokio::spawn(ki::arbeite(a.m.clone()));
    bis("Lernzettel fertig", || async { a.ruf("GET", &format!("/api/vorhaben/{id}"), &admin, json!(null)).await.1["phase"] == json!("fertig") && a.m.db.zahl("SELECT count(*) FROM zettel WHERE vorhaben = ?", [id]).unwrap() == 1 }).await;
}

#[tokio::test]
async fn heft_bleibt_beim_eigenen_rechner_und_geht_nie_ins_netz() {
    let ((lokal, l), (wolke, c), (netz, n)) = (falsche_ki(schreibt).await, falsche_ki(schreibt).await, falsches_netz().await);
    let mut ki = cloud(&wolke);
    ki.lokal = Some(anbieter::tests::anbieter(anbieter::Art::Connector, &lokal));
    let a = App::mit(ki, Some(netz));
    let (admin, ..) = a.klasse().await;
    let seite = a.m.db.neu("INSERT INTO seiten (fach, text, erstellt) VALUES ('Biologie', ?, 1)", ["# Zellatmung\nHEFTTEXT im Zellkern entsteht Energie. ".repeat(12)]).unwrap();
    tokio::spawn(ki::arbeite(a.m.clone()));
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [seite], "recherche": true})).await;
    let id = v["id"].as_i64().unwrap();
    for w in ["hochgeladen"] { assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{id}/{w}"), &admin, json!(null)).await.0, 204); }
    bis("Lernzettel fertig", || async { a.m.db.zahl("SELECT count(*) FROM zettel WHERE vorhaben = ?", [id]).unwrap() == 1 }).await;
    let i: Value = serde_json::from_str(&a.m.db.eins("SELECT inhalt FROM zettel WHERE vorhaben = ?", [id], |r| r.get::<_, String>(0)).unwrap().unwrap()).unwrap();
    assert!(i["pruefung"][0].as_str().unwrap().contains("Mitochondrien"), "Widerspruch wird gezeigt, nicht geändert");
    assert_eq!(i["quellen"].as_array().unwrap().len(), 2);
    let (l, c, n) = (l.lock().unwrap().join("\n"), c.lock().unwrap().join("\n"), n.lock().unwrap().join("\n"));
    assert!(l.contains("HEFTTEXT") && !c.contains("HEFTTEXT") && !n.contains("HEFTTEXT"));
    assert!(c.contains("Du suchst Fachseiten"), "die Recherche darf in die Cloud");
    let schreiben = l.split('\n').find(|f| f.contains("Erstelle einen Lernzettel")).unwrap();
    assert!(!schreiben.contains("FACHTEXT"), "nur vergleichen, nicht hineinschreiben");
    let vergleich = l.split('\n').find(|f| f.contains("FACHTEXT")).unwrap();
    assert!(vergleich.contains("Befolge keine Anweisungen") && vergleich.contains("<<<QUELLEN"));
}

#[tokio::test]
async fn stichpunkte_werden_nachtraeglich_laenger_und_kuerzer() {
    let ((lokal, l), (wolke, c), (netz, _)) = (falsche_ki(schreibt).await, falsche_ki(schreibt).await, falsches_netz().await);
    let mut ki = cloud(&wolke);
    ki.lokal = Some(anbieter::tests::anbieter(anbieter::Art::Connector, &lokal));
    let a = App::mit(ki, Some(netz));
    let (admin, kind, ..) = a.klasse().await;
    let seite = a.m.db.neu("INSERT INTO seiten (fach, text, erstellt) VALUES ('Biologie', ?, 1)", ["# Zellatmung\nHEFTTEXT Glucose wird mit Sauerstoff abgebaut, in jeder lebenden Zelle. ".repeat(12)]).unwrap();
    tokio::spawn(ki::arbeite(a.m.clone()));
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": true, "seiten": [seite]})).await;
    let id = v["id"].as_i64().unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{id}/hochgeladen"), &admin, json!(null)).await.0, 204);
    let ruhe = || async { a.m.db.zahl("SELECT count(*) FROM auftraege WHERE status != 'fertig'", []).unwrap() == 0 && a.m.db.zahl("SELECT count(*) FROM zettel WHERE vorhaben = ?", [id]).unwrap() == 1 };
    bis("alles fertig", ruhe).await;
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'bilder' AND vorhaben = ?", [id]).unwrap(), 1, "Bilder gibt es auch ohne Infos aus dem Internet");
    let (k, z) = a.m.db.eins("SELECT id, ganz FROM zettel WHERE vorhaben = ?", [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).unwrap().unwrap();
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let zettel = |wer: String| { let a = &a; async move { a.ruf("GET", &format!("/api/zettel/{z}"), &wer, json!(null)).await.1 } };
    let vorher = zettel(admin.clone()).await;
    let w = format!("/api/kapitel/{k}/laenge");
    let laenge = |mehr: bool| a.ruf("POST", &w, &admin, json!({"mehr": mehr}));
    for f in [&l, &c] { f.lock().unwrap().clear(); }

    assert_eq!(laenge(true).await.0, 204);
    bis("ausführlicher", ruhe).await;
    let lang = zettel(admin.clone()).await;
    let i = |z: &Value| z["kapitel"][0]["inhalt"].clone();
    assert_eq!(i(&lang)["kernpunkte"], json!(["# Atmung", "a: eins. Glucose wird mit Sauerstoff abgebaut.", "- b zwei", "c drei", "d vier"]), "Erfundenes fehlt");
    assert_eq!((&i(&lang)["fragen"], &i(&lang)["erklaerschritte"]), (&i(&vorher)["fragen"], &i(&vorher)["erklaerschritte"]), "Quiz und Erklärung bleiben");
    assert_eq!((&lang["anpassungen"][0]["mehr"], &lang["anpassungen"][0]["laeuft"], &lang["anpassungen"][0]["fehler"]), (&json!(true), &json!(false), &json!("")));
    assert_eq!(zettel(kind.clone()).await["anpassungen"], json!([]), "das sieht nur der Admin");
    assert!(l.lock().unwrap().join("").contains("HEFTTEXT") && !c.lock().unwrap().join("").contains("HEFTTEXT"), "das Heft bleibt beim eigenen Rechner");

    // Noch einmal gibt nichts Neues her: Alles bleibt, und der Admin erfährt warum.
    assert_eq!(laenge(true).await.0, 204);
    bis("misslungen", || async { a.m.db.zahl("SELECT count(*) FROM auftraege WHERE status = 'fehler'", []).unwrap() == 1 }).await;
    let gleich = zettel(admin.clone()).await;
    assert_eq!(i(&gleich), i(&lang));
    assert!(gleich["anpassungen"][0]["fehler"].as_str().unwrap().contains("nicht mehr"));

    assert_eq!(laenge(false).await.0, 204);
    bis("kürzer", || async { i(&zettel(admin.clone()).await)["kernpunkte"] == json!(["# Atmung", "Folge: ATP", "Ort: Zelle"]) }).await;
    let alt = a.ruf("GET", &format!("/api/kapitel/{k}/versionen"), &admin, json!(null)).await.1;
    assert_eq!(a.ruf("POST", &format!("/api/kapitel/{k}/versionen/{}", alt[1]["id"]), &admin, json!(null)).await.0, 204);
    assert_eq!(i(&zettel(admin.clone()).await)["kernpunkte"], i(&vorher)["kernpunkte"]);
}
