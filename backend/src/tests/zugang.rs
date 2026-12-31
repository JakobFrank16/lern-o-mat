//! Zugang, Gruppen und Freigaben: Anfragen, Sperren, Verwaltung.

use super::*;

#[tokio::test]
async fn zugang_erst_nach_genehmigung() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    for (n, e) in [("Al", "keine-adresse"), ("a@b.de", "a@b.de"), ("X", "x@example.org")] { assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage(n, e)).await.0, 400, "{n}"); }
    assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage("Alex", "alex@example.org")).await.0, 204);
    // Bekannte Adresse: Nach außen läuft alles gleich ab, auch beim zweiten Versuch mit dem Namen und beim Anmelden. Nur der Admin sieht es.
    for (name, email) in [("Alexa", "ALEX@example.org"), ("Robin", "robin@example.org")] {
        assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage(name, email)).await.0, 204, "{name}");
        assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage(name, "ganz-neu@example.org")).await.0, 409, "{name}: Name vergeben");
        assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage("Kim", email)).await.0, 409, "{name}: vergebener Name");
        assert_eq!(a.sitzung(name, "passwort9").await, Err(403), "{name}");
        assert_eq!(a.sitzung(email, "passwort9").await, Err(401), "{name}: offene Anfragen meldet nur der Name");
    }
    let doppelt: (Option<String>, String) = a.m.db.eins("SELECT email, nachricht FROM nutzer WHERE name = 'Alexa'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().unwrap();
    assert_eq!(doppelt, (None, "Achtung: alex@example.org gehört schon zu einem anderen Konto. Ich bin in der 10b".into()));
    a.m.db.tu("DELETE FROM nutzer WHERE name IN ('Alexa', 'Robin')", []).unwrap();
    assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage("kim", "neu@example.org")).await.0, 409);
    assert_eq!(a.sitzung("Alex", "passwort9").await, Err(403), "noch nicht freigeschaltet");
    assert_eq!(a.sitzung("Alex", "falsch").await, Err(401));
    let gespeichert: String = a.m.db.eins("SELECT passwort FROM nutzer WHERE name = 'Alex'", [], |r| r.get(0)).unwrap().unwrap();
    assert!(gespeichert.starts_with("$argon2id$"));

    let konten = a.ruf("GET", "/api/konten", &admin, json!(null)).await.1;
    assert_eq!((&konten[0]["name"], &konten[0]["stand"], &konten[0]["nachricht"]), (&json!("Alex"), &json!("wartet"), &json!("Ich bin in der 10b")));
    let w = format!("/api/konten/{}/anfrage", konten[0]["id"]);
    assert_eq!(a.ruf("POST", &w, &kind, json!({"annehmen": true})).await.0, 403);
    assert_eq!(a.ruf("POST", &w, &admin, json!({"annehmen": true})).await.0, 204);
    assert_eq!(a.ruf("POST", &w, &admin, json!({"annehmen": false})).await.0, 404, "schon entschieden");
    let s = a.sitzung("alex@example.org", "passwort9").await.expect("Anmelden geht auch mit der Adresse");
    assert_eq!(a.ruf("GET", "/api/profil", &s, json!(null)).await.1["klasse"], json!(10));
    assert_eq!(a.ruf("GET", "/api/zettel", &s, json!(null)).await.1, json!([]), "ohne Freigabe kein Material");

    // Ablehnen löscht die Angaben.
    a.ruf("POST", "/api/registrieren", "", anfrage("Luca", "luca@example.org")).await;
    let id = a.m.db.zahl("SELECT id FROM nutzer WHERE name = 'Luca'", []).unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/konten/{id}/anfrage"), &admin, json!({"annehmen": false})).await.0, 204);
    assert_eq!(a.sitzung("Luca", "passwort9").await, Err(401));
    // Nicht beliebig viele Anfragen.
    a.m.db.tu("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 60) INSERT INTO nutzer (name, passwort, seit, status) SELECT 'n' || i, '', 1, 'wartet' FROM n", []).unwrap();
    assert_eq!(a.ruf("POST", "/api/registrieren", "", anfrage("Mia", "mia@example.org")).await.0, 429);
}

#[tokio::test]
async fn sperren_wirkt_sofort() {
    let a = App::neu();
    let (admin, ..) = a.klasse().await;
    let (s, id, _) = a.mitglied(&admin, "Alex").await;
    let w = format!("/api/konten/{id}/gesperrt");
    assert_eq!(a.ruf("PUT", &w, &s, json!(false)).await.0, 403);
    assert_eq!(a.ruf("PUT", &w, &admin, json!(true)).await.0, 204);
    assert_eq!(a.ruf("GET", "/api/ich", &s, json!(null)).await.0, 401);
    assert_eq!(a.sitzung("Alex", "passwort9").await, Err(403));
    let (_, l) = a.ruf("POST", &format!("/api/konten/{id}/passwort"), &admin, json!(null)).await;
    assert_eq!(a.einloesen(l["link"].as_str().unwrap(), "", "passwort8").await, Err(403), "auch nicht über ein neues Passwort");
    assert_eq!(a.ruf("PUT", &w, &admin, json!(false)).await.0, 204);
    assert!(a.sitzung("Alex", "passwort9").await.is_ok());
    assert_eq!(a.ruf("PUT", "/api/konten/1/gesperrt", &admin, json!(true)).await.0, 400, "nie den Admin");
}

#[tokio::test]
async fn gruppen_sehen_nur_ihre_teile() {
    let a = App::neu();
    let (admin, _, z, p) = a.klasse().await;
    let (eins, _, g1) = a.mitglied(&admin, "Alex").await;
    let (zwei, _, g2) = a.mitglied(&admin, "Luca").await;
    assert_eq!(a.ruf("POST", "/api/gruppen", &admin, json!("gruppe alex")).await.0, 409, "Name doppelt");
    assert_eq!(a.ruf("PUT", &format!("/api/gruppen/{g1}"), &admin, json!("10b")).await.0, 204);
    let zettel = format!("/api/zettel/{z}");
    let karte = json!({"frage": {"zettel": z + 100, "frage": 0}, "richtig": true});
    let start = format!("/api/probearbeiten/{p}/start");

    // Nur lesen: kein Quiz, keine Probearbeit, auch nicht direkt.
    let lesen = a.gib(&admin, g1, z, "lesen", None).await;
    let (s, v) = a.ruf("GET", &zettel, &eins, json!(null)).await;
    assert_eq!((s, &v["kapitel"][0]["inhalt"]["ueberblick"], &v["kapitel"][0]["inhalt"]["fragen"], &v["probearbeiten"], &v["kurz"]["fragen"]), (200, &json!("Ü"), &json!([]), &json!([]), &json!(0)));
    assert_eq!(a.ruf("GET", &zettel, &zwei, json!(null)).await.0, 404, "andere Gruppe");
    assert_eq!(a.ruf("POST", "/api/antwort", &eins, karte.clone()).await.0, 404);
    assert_eq!(a.ruf("POST", "/api/runden", &eins, json!({"zettel": [z], "kapitel": [], "anzahl": 5, "stufe": 1})).await.0, 404);
    assert_eq!(a.ruf("GET", &format!("/api/hilfe/{}/0", z + 100), &eins, json!(null)).await.0, 404);
    assert_eq!(a.ruf("POST", &start, &eins, json!(null)).await.0, 404);
    let datum = (db::heute() + chrono::Duration::days(5)).to_string();
    let pfad = json!({"titel": "Arbeit", "datum": datum, "ziel": 2, "zettel": [z]});
    assert_eq!(a.ruf("POST", "/api/pfade", &eins, pfad.clone()).await.0, 400, "braucht auch das Quiz");
    let html = to_bytes(a.roh("GET", &format!("{zettel}/export"), &eins, Body::empty(), "").await.into_body(), 1_000_000).await.unwrap();
    assert!(!String::from_utf8_lossy(&html).contains("F?"), "Export ohne Quiz");

    // Nur Quiz: kein Lernzettel.
    a.gib(&admin, g2, z, "quiz", None).await;
    let v = a.ruf("GET", &zettel, &zwei, json!(null)).await.1;
    assert_eq!((&v["kapitel"][0]["inhalt"]["ueberblick"], v["kapitel"][0]["inhalt"]["fragen"].as_array().unwrap().len()), (&json!(""), 2));
    assert_eq!(a.ruf("GET", &format!("{zettel}/export"), &zwei, json!(null)).await.0, 404);
    assert_eq!(a.ruf("POST", "/api/antwort", &zwei, karte.clone()).await.0, 204);

    // Probearbeit einzeln, nicht die zweite.
    let p2 = a.m.db.neu("INSERT INTO probearbeiten (titel, zettel, schwer, minuten, aufgaben, gesamt) VALUES ('Schwer', ?, 1, 45, '[]', 1)", [z]).unwrap();
    let probe = a.gib(&admin, g1, z, "probe", Some(p)).await;
    let (_, b) = a.ruf("POST", &start, &eins, json!(null)).await;
    assert!(!b.to_string().contains("GEHEIM") && b["id"].is_i64());
    assert_eq!(a.ruf("POST", &format!("/api/probearbeiten/{p2}/start"), &eins, json!(null)).await.0, 404);
    assert_eq!(a.ruf("GET", &zettel, &eins, json!(null)).await.1["probearbeiten"].as_array().unwrap().len(), 1);
    a.gib(&admin, g1, z, "quiz", None).await;
    let (s, id) = a.ruf("POST", "/api/pfade", &eins, pfad).await;
    assert_eq!(s, 200);
    assert_eq!(a.ruf("GET", &format!("/api/pfade/{id}"), &eins, json!(null)).await.1["probe"]["bereit"], json!(true));

    // Übersicht: wer, was, seit wann.
    let alle = a.ruf("GET", "/api/freigaben", &admin, json!(null)).await.1;
    let f = alle.as_array().unwrap().iter().find(|f| f["id"] == json!(lesen)).unwrap();
    assert_eq!((&f["ziel"], &f["personen"], &f["art"], &f["zurueck"]), (&json!("10b"), &json!(["Alex"]), &json!("lesen"), &json!(null)));
    assert!(f["erstellt"].is_i64());

    // Zurücknehmen wirkt bei der nächsten Anfrage, auch auf Angefangenes.
    for f in [lesen, probe] { assert_eq!(a.ruf("DELETE", &format!("/api/freigaben/{f}"), &admin, json!(null)).await.0, 204); }
    assert_eq!(a.ruf("GET", &format!("/api/bearbeitungen/{}", b["id"]), &eins, json!(null)).await.0, 404);
    assert_eq!(a.ruf("GET", &format!("/api/pfade/{id}"), &eins, json!(null)).await.1["einheiten"], json!([]));
    assert_eq!(a.ruf("GET", &zettel, &eins, json!(null)).await.1["kapitel"][0]["inhalt"]["ueberblick"], json!(""));
    assert!(a.ruf("GET", "/api/freigaben", &admin, json!(null)).await.1.as_array().unwrap().iter().any(|f| f["id"] == json!(lesen) && f["zurueck"].is_i64()));
    // Die Freigabe bleibt fest, auch wenn die Gruppe sich ändert oder verschwindet. Erst Zurücknehmen beendet sie.
    a.ruf("PUT", &format!("/api/gruppen/{g2}/nutzer"), &admin, json!([])).await;
    a.ruf("DELETE", &format!("/api/gruppen/{g2}"), &admin, json!(null)).await;
    assert_eq!(a.ruf("GET", &zettel, &zwei, json!(null)).await.0, 200);
    let f = a.m.db.zahl("SELECT id FROM freigaben WHERE gruppe IS NULL AND zurueck IS NULL", []).unwrap();
    assert_eq!(a.ruf("DELETE", &format!("/api/freigaben/{f}"), &admin, json!(null)).await.0, 204);
    assert_eq!(a.ruf("GET", &zettel, &zwei, json!(null)).await.0, 404);
}

#[tokio::test]
async fn neue_verwaltung_darf_nur_der_admin() {
    let a = App::neu();
    let (admin, _, z, p) = a.klasse().await;
    let (s, id, g) = a.mitglied(&admin, "Alex").await;
    for t in ["lesen", "quiz"] { a.gib(&admin, g, z, t, None).await; }
    a.gib(&admin, g, z, "probe", Some(p)).await;
    let k = z + 100;
    let frei = json!({"gruppe": g, "zettel": z, "art": "lesen"});
    let kapitel = json!({"thema": "x", "ueberblick": "x", "kernpunkte": [], "begriffe": [], "erklaerschritte": ["x"], "hinweis": "", "fragen": []});
    let vorhaben = json!({"fach": "Deutsch", "klasse": 10, "werk": "", "umfang": "mittel", "themen": ["X"], "automatisch": true, "seiten": [], "internet": true});
    for (art, w, d) in [("GET", "/api/gruppen".to_string(), json!(null)), ("POST", "/api/gruppen".into(), json!("X")), ("PUT", format!("/api/gruppen/{g}"), json!("X")), ("DELETE", format!("/api/gruppen/{g}"), json!(null)),
        ("PUT", format!("/api/gruppen/{g}/nutzer"), json!([id])), ("GET", "/api/freigaben".into(), json!(null)), ("POST", "/api/freigaben".into(), frei), ("DELETE", "/api/freigaben/1".into(), json!(null)), ("DELETE", format!("/api/einladungen/1/zettel/{z}"), json!(null)),
        ("GET", format!("/api/zettel/{z}/freigabe"), json!(null)), ("POST", format!("/api/zettel/{z}/freigabe"), json!({"personen": [id]})), ("DELETE", format!("/api/zettel/{z}/freigabe"), json!(null)),
        ("PUT", format!("/api/kapitel/{k}"), kapitel), ("GET", format!("/api/kapitel/{k}/versionen"), json!(null)), ("POST", format!("/api/kapitel/{k}/versionen/1"), json!(null)),
        ("GET", format!("/api/probearbeiten/{p}"), json!(null)), ("PUT", format!("/api/probearbeiten/{p}"), json!({"titel": "x", "aufgaben": []})), ("DELETE", format!("/api/probearbeiten/{p}"), json!(null)),
        ("GET", format!("/api/kapitel/{k}/quizfragen"), json!(null)), ("POST", format!("/api/kapitel/{k}/quizfragen"), json!(null)), ("DELETE", "/api/quizfragen/1".into(), json!(null)), ("POST", format!("/api/zettel/{z}/grafiken"), json!(null)), ("POST", format!("/api/kapitel/{k}/laenge"), json!({"mehr": true})), ("POST", "/api/vorhaben".into(), vorhaben), ("GET", "/api/ki".into(), json!(null))] {
        assert_eq!(a.ruf(art, &w, &s, d.clone()).await.0, 403, "{art} {w}");
        assert_eq!(a.ruf(art, &w, "", d).await.0, 401, "{art} {w}");
    }
}

#[tokio::test]
async fn aenderungen_gelten_sofort_und_lassen_sich_zurueckholen() {
    let a = App::neu();
    let (admin, _, z, p) = a.klasse().await;
    let (s, _, g) = a.mitglied(&admin, "Alex").await;
    for t in ["lesen", "quiz"] { a.gib(&admin, g, z, t, None).await; }
    let f = |id: u32, frage: &str| json!({"id": id, "stufe": 1, "frage": frage, "antwort": "A", "falsch": ["B", "C"]});
    let k = |fragen: Value| json!({"thema": "Neu", "ueberblick": "Anders", "kernpunkte": ["k", " "], "begriffe": [], "erklaerschritte": ["zwei"], "hinweis": "", "fragen": fragen});
    let w = format!("/api/kapitel/{}", z + 100);
    // Karte zu Frage 5, die es nicht mehr gibt: Eine neue Frage darf sie nicht erben.
    a.m.db.tu("INSERT INTO karten VALUES (1, ?, 5, 3, '2026-01-01')", [z + 100]).unwrap();
    a.m.db.tu("INSERT INTO hilfen VALUES (?, 0, '{}')", [z + 100]).unwrap();
    assert_eq!(a.ruf("PUT", &w, &admin, k(json!([{"id": 0, "frage": "F?", "antwort": "A", "falsch": ["A", "A"]}]))).await.0, 400);
    assert_eq!(a.ruf("PUT", &w, &admin, k(json!([f(0, "Neue Frage?"), f(u32::MAX, "Dazu?")]))).await.0, 204);
    let v = a.ruf("GET", &format!("/api/zettel/{z}"), &s, json!(null)).await.1;
    let i = &v["kapitel"][0]["inhalt"];
    assert_eq!((&i["ueberblick"], &i["kernpunkte"], &i["fragen"][0]["id"], &i["fragen"][1]["id"]), (&json!("Anders"), &json!(["k"]), &json!(0), &json!(6)));
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM hilfen", []).unwrap(), 0, "alter Tipp passt nicht mehr");
    let alt = a.ruf("GET", &format!("{w}/versionen"), &admin, json!(null)).await.1;
    assert_eq!(alt[0]["anfang"], json!("Ü"));
    assert_eq!(a.ruf("POST", &format!("{w}/versionen/{}", alt[0]["id"]), &admin, json!(null)).await.0, 204);
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z}"), &s, json!(null)).await.1["kapitel"][0]["inhalt"]["ueberblick"], json!("Ü"));

    // Probearbeit: Text jederzeit, Punkte nur, solange niemand begonnen hat.
    let w = format!("/api/probearbeiten/{p}");
    let auf = |text: &str, punkte: u32| json!({"titel": "Buch", "aufgaben": [{"art": "frei", "teil": false, "titel": "", "material": "", "text": text, "zeilen": "", "loesung": "GEHEIM", "tipp": "", "punkte": punkte, "stufe": 1}]});
    assert_eq!(a.ruf("PUT", &w, &admin, auf("Neu", 8)).await.0, 204);
    a.gib(&admin, g, z, "probe", Some(p)).await;
    let (_, b) = a.ruf("POST", &format!("{w}/start"), &s, json!(null)).await;
    assert_eq!(b["aufgaben"][0]["text"], json!("Neu"));
    assert_eq!(a.ruf("PUT", &w, &admin, auf("Neuer", 9)).await.0, 409);
    assert_eq!(a.ruf("PUT", &w, &admin, auf("Neuer", 8)).await.0, 204);
    assert_eq!(a.ruf("GET", &format!("/api/bearbeitungen/{}", b["id"]), &s, json!(null)).await.1["aufgaben"][0]["text"], json!("Neuer"));
    assert_eq!(a.ruf("DELETE", &w, &admin, json!(null)).await.0, 204);
    assert_eq!(a.ruf("GET", &format!("/api/bearbeitungen/{}", b["id"]), &s, json!(null)).await.0, 404);
}
