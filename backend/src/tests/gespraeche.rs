//! Links auf einzelne Zettel, Gespräche, Arbeiten über mehrere Zettel, Fortschritt.

use super::*;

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
async fn gespraeche_anpinnen_und_umbenennen() {
    let a = App::neu();
    let (admin, kind, _, _) = a.klasse().await;
    let mut ids = vec![];
    for (i, text) in ["Erste", "Zweite", "Dritte"].into_iter().enumerate() {
        let (_, id) = a.ruf("POST", "/api/chats", &kind, json!({"zettel": null})).await;
        assert_eq!(a.ruf("POST", &format!("/api/chats/{id}"), &kind, json!({"text": text, "bilder": []})).await.0, 204);
        a.m.db.tu("UPDATE chats SET am = ? WHERE id = ?", [100 + i as i64, id.as_i64().unwrap()]).unwrap();
        ids.push(id);
    }
    let liste = || async { a.ruf("GET", "/api/chats", &kind, json!(null)).await.1.as_array().unwrap().iter().map(|c| (c["titel"].as_str().unwrap().to_string(), c["oben"].as_bool().unwrap(), c["am"].as_i64().unwrap())).collect::<Vec<_>>() };
    let (w, x) = (format!("/api/chats/{}", ids[0]), |t: &str, oben, am| (t.to_string(), oben, am));
    assert_eq!(liste().await, [x("Dritte", false, 102), x("Zweite", false, 101), x("Erste", false, 100)]);
    assert_eq!(a.ruf("PUT", &w, &kind, json!({"oben": true})).await.0, 204);
    assert_eq!(liste().await, [x("Erste", true, 100), x("Dritte", false, 102), x("Zweite", false, 101)]);
    assert_eq!(a.ruf("PUT", &w, &kind, json!({"titel": "  Mathe \n üben "})).await.0, 204);
    assert_eq!(liste().await[0], x("Mathe üben", true, 100), "bleibt angepinnt, Datum bleibt");
    for t in [" \n ".to_string(), "ä".repeat(61)] { assert_eq!(a.ruf("PUT", &w, &kind, json!({"titel": t})).await.0, 400); }
    assert_eq!(a.ruf("PUT", &w, &kind, json!({"titel": "ä".repeat(60)})).await.0, 204);
    assert_eq!(a.ruf("PUT", &w, &admin, json!({"titel": "Fremd", "oben": false})).await.0, 404, "auch nicht der Admin");
    assert_eq!(a.ruf("PUT", &w, "", json!({"oben": false})).await.0, 401);
    assert_eq!(a.ruf("PUT", &w, &kind, json!({"oben": false})).await.0, 204);
    assert_eq!(liste().await[2], x(&"ä".repeat(60), false, 100));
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
    a.ruf("PUT", &format!("{w}/antworten"), &kind, json!(["weiß nicht"])).await;
    a.ruf("POST", &format!("{w}/abgeben"), &kind, json!(null)).await;
    assert_eq!(a.ruf("POST", &format!("{w}/korrektur"), &admin, json!(null)).await.0, 404);
    for _ in 0..2 { assert_eq!(a.ruf("POST", &format!("{w}/korrektur"), &kind, json!(null)).await.1["korrektur"], json!("wartet")); }
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'korrektur'", []).unwrap(), 1, "nur einmal");
    // „Weiß nicht“ braucht keine KI: 0 Punkte, und die Note steht fest.
    steller::korrektur(&a.m, b["id"].as_i64().unwrap()).await.unwrap();
    a.m.db.tu("UPDATE auftraege SET status = 'fertig'", []).unwrap();
    let (_, b) = a.ruf("GET", &w, &kind, json!(null)).await;
    assert_eq!((&b["korrektur"], &b["punkte"], &b["note"]), (&json!("fertig"), &json!([0.0]), &json!("6")));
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
    // Kommen vielleicht noch Fotos, wartet auch der Weg mit Internet. Ohne Fotos geht es dann nur mit Themen weiter.
    for (themen, soll) in [(json!([]), 400), (json!(["X"]), 204)] {
        let mut d = neu(true, themen, json!(null));
        d["fotos"] = json!(true);
        let (s, v) = a.ruf("POST", "/api/vorhaben", &admin, d).await;
        assert_eq!((s, &v["phase"]), (200, &json!("hochladen")));
        assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{}/hochgeladen", v["id"]), &admin, json!(null)).await.0, soll);
        if soll == 204 { assert_eq!(a.hole(&admin, &format!("/api/vorhaben/{}", v["id"])).await["phase"], json!("erstellen")); }
    }
    // Mit Internet wird gleich geschrieben, danach entsteht der Lernpfad.
    let (_, v) = a.ruf("POST", "/api/vorhaben", &admin, neu(true, json!(["X", "Y"]), json!({"titel": "Test", "datum": morgen, "ziel": 2}))).await;
    assert_eq!((&v["phase"], &v["pfad"]), (&json!("erstellen"), &json!(null)));
    let id = v["id"].as_i64().unwrap();
    let z = a.zettel("Neu", &json!({"erklaerschritte": ["eins"]}));
    a.m.db.tu("UPDATE zettel SET vorhaben = ? WHERE ganz = ?", [id, z]).unwrap();
    a.m.db.tu("UPDATE lernzettel SET vorhaben = ? WHERE id = ?", [id, z]).unwrap();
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
    assert_eq!(a.ruf("GET", &format!("/api/pfade/{p}"), &admin, json!(null)).await.1["kapitel"].as_array().unwrap().len(), 2);
    assert_eq!(a.ruf("GET", &format!("/api/pfade/{p}"), &kind, json!(null)).await.0, 404);
}

#[tokio::test]
async fn fortschritt_ist_der_eigene() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    assert_eq!(a.ruf("GET", "/api/fortschritt", &kind, json!(null)).await.1, json!([]), "nicht freigegeben");
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let karte = |frage: u32, richtig: bool| json!({"frage": {"zettel": z + 100, "frage": frage}, "richtig": richtig});
    for (f, b) in [(0, true), (1, false)] { assert_eq!(a.ruf("POST", "/api/antwort", &kind, karte(f, b)).await.0, 204); }
    let k = a.ruf("GET", "/api/fortschritt", &kind, json!(null)).await.1[0].clone();
    assert_eq!((&k["fragen"], &k["gewusst"], &k["sicher"]), (&json!(2), &json!(1), &json!(0)));
    assert_eq!(a.ruf("GET", "/api/fortschritt", &admin, json!(null)).await.1[0]["gewusst"], json!(0));
}
