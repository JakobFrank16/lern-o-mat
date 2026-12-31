//! Gestaltung und Freigaben: feste Empfänger, Neustart bei neuem Zettel.

use super::*;

#[tokio::test]
async fn gestaltung_gilt_fuer_alle_und_aendert_nur_das_aussehen() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let vorher = alles(&a.m.db, &["gestaltung"]);
    assert_eq!(a.ruf("GET", "/api/gestaltung", "", json!(null)).await.0, 401);
    assert_eq!(a.ruf("PUT", "/api/gestaltung", &kind, json!({"farbe": 2})).await.0, 403);
    assert_eq!(a.ruf("GET", "/api/gestaltung", &kind, json!(null)).await.1["farbe"], json!(0));
    assert_eq!(a.ruf("PUT", "/api/gestaltung", &admin, json!({"farbe": 2, "abstand": 77, "texte": {"gespraech": "Los geht's"}})).await.0, 200);
    let g = a.ruf("GET", "/api/gestaltung", &kind, json!(null)).await.1;
    assert_eq!((&g["farbe"], &g["abstand"], &g["texte"]["gespraech"]), (&json!(2), &json!(1), &json!("Los geht's")));
    let (_, v) = a.ruf("POST", "/api/vorschau", &admin, json!(0)).await;
    assert_eq!(a.ruf("GET", &format!("/vorschau/{}/api/gestaltung", v["nr"].as_str().unwrap()), &admin, json!(null)).await.1, g);
    assert_eq!(alles(&a.m.db, &["gestaltung"]), vorher);
}

#[tokio::test]
async fn freigabe_gilt_fest_fuer_die_ausgewaehlten() {
    let a = App::neu();
    let (admin, kim, z, p) = a.klasse().await;
    let (alex, id_alex, g1) = a.mitglied(&admin, "Alex").await;
    let (luca, id_luca, g2) = a.mitglied(&admin, "Luca").await;
    let (noa, id_noa, _) = a.mitglied(&admin, "Noa").await;
    // Alex ist in beiden Gruppen.
    assert_eq!(a.ruf("PUT", &format!("/api/gruppen/{g2}/nutzer"), &admin, json!([id_alex, id_luca])).await.0, 204);
    let (zettel, w) = (format!("/api/zettel/{z}"), format!("/api/zettel/{z}/freigabe"));
    let karte = json!({"frage": {"zettel": z + 100, "frage": 0}, "richtig": true});
    // Jeder Weg zum Zettel, nicht nur die Liste.
    let sieht = async |s: &str| {
        let mut l = vec![!a.ruf("GET", "/api/zettel", s, json!(null)).await.1.as_array().unwrap().is_empty()];
        for (art, w, d) in [("GET", zettel.clone(), json!(null)), ("GET", format!("{zettel}/export"), json!(null)), ("POST", "/api/antwort".into(), karte.clone()), ("GET", format!("/api/lernen/{z}"), json!(null)),
            ("POST", format!("/api/probearbeiten/{p}/start"), json!(null)), ("POST", "/api/chats".into(), json!({"zettel": z}))] { l.push(a.ruf(art, &w, s, d).await.0 < 300); }
        assert!(l.iter().all(|x| *x == l[0]), "uneinheitlich: {l:?}");
        l[0]
    };
    let stand = async || a.ruf("GET", "/api/zettel", &admin, json!(null)).await.1[0]["freigabe"].clone();
    assert_eq!(stand().await, json!({"alle": false, "link": false, "personen": 0, "gruppen": 0}));

    // Ungültiges ändert nichts.
    let wartet = a.m.db.neu("INSERT INTO nutzer (name, passwort, admin, seit, status) VALUES ('Wartet', '', 0, 1, 'wartet')", []).unwrap();
    let chef = a.m.db.zahl("SELECT id FROM nutzer WHERE admin", []).unwrap();
    for l in [json!([]), json!([999]), json!([chef]), json!([id_alex, wartet])] { assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": l})).await.0, 400, "{l}"); }
    assert_eq!(a.ruf("POST", "/api/zettel/999/freigabe", &admin, json!({"personen": [id_alex]})).await.0, 404);
    assert!(!sieht(&alex).await);

    // Zwei Gruppen, Alex doppelt und dazu einzeln: ein Eintrag.
    assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": [id_alex, id_luca, id_alex], "gruppen": [g1, g2]})).await.0, 204);
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM freigabe_nutzer", []).unwrap(), 2);
    assert_eq!(stand().await, json!({"alle": false, "link": false, "personen": 2, "gruppen": 2}));
    let f = a.ruf("GET", &w, &admin, json!(null)).await.1;
    assert_eq!((&f["empfaenger"][0]["name"], &f["empfaenger"][0]["gruppen"], &f["empfaenger"][0]["teile"], &f["bearbeitet"]), (&json!("Alex"), &json!(["Gruppe Alex", "Gruppe Luca"]), &json!([]), &json!(null)));
    assert!(sieht(&alex).await && sieht(&luca).await && !sieht(&noa).await && !sieht(&kim).await);
    assert!(a.ruf("GET", "/api/zettel", &alex, json!(null)).await.1[0].get("freigabe").is_none(), "Mitschüler erfahren nicht, wer ihn noch hat");

    // Regel: Neue Mitglieder sehen Altes nicht, entfernte behalten es, auch ohne die Gruppe.
    a.ruf("PUT", &format!("/api/gruppen/{g2}/nutzer"), &admin, json!([id_noa])).await;
    assert!(sieht(&luca).await && !sieht(&noa).await);
    a.ruf("DELETE", &format!("/api/gruppen/{g2}"), &admin, json!(null)).await;
    assert!(sieht(&luca).await && !sieht(&noa).await);
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.1["empfaenger"][1]["gruppen"], json!(["Gruppe Luca"]));

    // Bearbeiten: Noa dazu, Luca weg, Alex bleibt mit Herkunft.
    assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": [id_alex, id_noa], "einzeln": [id_noa]})).await.0, 204);
    let f = a.ruf("GET", &w, &admin, json!(null)).await.1;
    assert!(f["bearbeitet"].is_i64() && f["empfaenger"][0]["gruppen"] == json!(["Gruppe Alex", "Gruppe Luca"]) && f["empfaenger"][1]["einzeln"] == json!(true));
    assert!(sieht(&alex).await && !sieht(&luca).await && sieht(&noa).await);
    assert_eq!((stand().await["personen"].clone(), stand().await["gruppen"].clone()), (json!(2), json!(0)));

    // Zurücknehmen löscht noch nichts.
    let vorher = a.m.db.zahl("SELECT count(*) FROM karten", []).unwrap();
    assert_eq!(a.ruf("DELETE", &w, &admin, json!(null)).await.0, 204);
    assert!(!sieht(&alex).await && !sieht(&noa).await);
    assert_eq!(stand().await["personen"], json!(0));
    assert_eq!((a.m.db.zahl("SELECT count(*) FROM karten", []).unwrap(), a.m.db.zahl("SELECT count(*) FROM lernzettel", []).unwrap()), (vorher, 1));
    assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": [id_luca]})).await.0, 204);
    assert!(sieht(&luca).await && !sieht(&alex).await);
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.1["bearbeitet"], json!(null), "eine neue Freigabe");

    // „Für alle“, Link und einzelne Teile enden, sobald genaue Personen gewählt sind.
    a.ruf("DELETE", &w, &admin, json!(null)).await;
    a.ruf("PUT", &w, &admin, json!({"freigegeben": true})).await;
    let link = a.m.db.zahl("SELECT link FROM link_nutzer", []).unwrap();
    a.ruf("PUT", &format!("/api/einladungen/{link}"), &admin, json!([z])).await;
    a.gib(&admin, g1, z, "quiz", None).await;
    let f = a.ruf("GET", &w, &admin, json!(null)).await.1;
    assert_eq!((f["empfaenger"].as_array().unwrap().len(), &f["links"], &f["alle"]), (4, &json!([link]), &json!(true)));
    assert!(sieht(&kim).await);
    assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": [id_noa], "einzeln": [id_noa]})).await.0, 204);
    assert!(sieht(&noa).await && !sieht(&kim).await && !sieht(&alex).await && !sieht(&luca).await);
    // Gelöschtes Konto: fällt aus der Liste.
    assert_eq!(a.ruf("DELETE", &format!("/api/konten/{id_noa}"), &admin, json!(null)).await.0, 204);
    assert_eq!(stand().await["personen"], json!(0));
}

#[tokio::test]
async fn wer_einen_zettel_neu_bekommt_faengt_bei_null_an() {
    let a = App::neu();
    let (admin, _, z, p) = a.klasse().await;
    let (alex, id_alex, g) = a.mitglied(&admin, "Alex").await;
    let (luca, id_luca, _) = a.mitglied(&admin, "Luca").await;
    let kapitel = z + 100;
    let anderer = a.zettel("Anderer", &json!({"ueberblick": "Ü", "erklaerschritte": ["eins"], "fragen": [{"id": 0, "stufe": 1, "frage": "F?", "antwort": "A", "falsch": ["B", "C", "D"]}]}));
    let (w, zettel) = (format!("/api/zettel/{z}/freigabe"), format!("/api/zettel/{z}"));
    let frei = async |personen: serde_json::Value| assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": personen})).await.0, 204);
    let zahl = |sql: &str, n: i64| a.m.db.zahl(sql, [n]).unwrap();
    // Alles, was von einer Person zu diesem Zettel da ist.
    let stand = |n: i64| [zahl(&format!("SELECT count(DISTINCT zettel) FROM karten WHERE nutzer = ? AND zettel = {kapitel}"), n), zahl("SELECT count(*) FROM runden WHERE nutzer = ?", n),
        zahl(&format!("SELECT count(*) FROM pfade WHERE nutzer = ? AND auto = {z}"), n), zahl("SELECT count(*) FROM bearbeitungen WHERE nutzer = ?", n), zahl("SELECT count(*) FROM abschriften a JOIN bearbeitungen b ON b.id = a.bearbeitung WHERE b.nutzer = ?", n)];
    let lerne = async |s: &str, n: i64| {
        assert_eq!(a.ruf("POST", "/api/antwort", s, json!({"frage": {"zettel": kapitel, "frage": 0}, "richtig": true})).await.0, 204);
        quizze(&a, s, z).await;
        plane(&a, s, z).await;
        let b = a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), s, json!(null)).await.1["id"].as_i64().unwrap();
        a.m.db.tu("UPDATE bearbeitungen SET abgegeben = 1, punkte = '[10]' WHERE id = ?", [b]).unwrap();
        let foto = a.m.db.neu("INSERT INTO abschriften (bearbeitung, am) VALUES (?, 1)", [b]).unwrap();
        std::fs::create_dir_all(a.m.fotos()).unwrap();
        std::fs::write(a.m.fotos().join(format!("p{foto}.jpg")), "x").unwrap();
        assert_eq!(stand(n), [1; 5]);
        a.m.fotos().join(format!("p{foto}.jpg"))
    };
    let beginn = async |s: &str| a.ruf("GET", &zettel, s, json!(null)).await.1["beginn"].as_i64().unwrap();

    frei(json!([id_alex, id_luca])).await;
    let foto = lerne(&alex, id_alex).await;
    lerne(&luca, id_luca).await;
    // Ein eigener Pfad über zwei Lernzettel: Nur der Teil aus diesem zählt neu.
    let pfad = a.m.db.neu("INSERT INTO pfade (nutzer, titel, datum, ziel, zettel, erstellt) VALUES (?, 'Beide', '2099-01-01', 2, ?, 1)", rusqlite::params![id_alex, json!([kapitel, anderer + 100]).to_string()]).unwrap();
    for k in [kapitel, anderer + 100] { a.m.db.tu("INSERT INTO gelesen (pfad, zettel, schritt) VALUES (?, ?, 0)", [pfad, k]).unwrap(); }
    a.m.db.tu("INSERT INTO karten VALUES (?, ?, 0, 3, '2026-01-01')", [id_alex, anderer + 100]).unwrap();

    // Wer den Zettel durchgehend hat, behält alles, auch wenn sich der Weg ändert.
    let vorher = beginn(&alex).await;
    frei(json!([id_alex, id_luca])).await;
    a.gib(&admin, g, z, "lesen", None).await;
    a.ruf("PUT", &w, &admin, json!({"freigegeben": true})).await;
    frei(json!([id_alex])).await;
    assert_eq!((stand(id_alex), beginn(&alex).await), ([1; 5], vorher));

    // Luca war draußen und fängt bei null an. Alex bleibt unberührt.
    assert_eq!(stand(id_luca), [1; 5], "Entziehen allein löscht nichts");
    frei(json!([id_alex, id_luca])).await;
    assert_eq!((stand(id_luca), stand(id_alex)), ([0; 5], [1; 5]));
    assert!(foto.exists());

    // Zurücknehmen und wieder freigeben: alles weg, auch Note und Foto. Anderes bleibt.
    a.ruf("DELETE", &w, &admin, json!(null)).await;
    frei(json!([id_alex])).await;
    assert_eq!(stand(id_alex), [0; 5]);
    assert!(!foto.exists() && beginn(&alex).await > vorher);
    assert_eq!(a.m.db.alle("SELECT zettel FROM gelesen WHERE pfad = ?", [pfad], |r| r.get::<_, i64>(0)).unwrap(), [anderer + 100]);
    assert_eq!(zahl("SELECT count(*) FROM karten WHERE nutzer = ?", id_alex), 1);
    let e = a.ruf("GET", &zettel, &alex, json!(null)).await.1;
    assert_eq!((&e["quiz"], &e["schwierig"], &e["probearbeiten"][0]["bearbeitungen"]), (&json!([]), &json!([]), &json!([])));
    // Der Lernpfad kommt nicht von selbst wieder, und nichts gilt als weggeräumt.
    let l = a.ruf("GET", &format!("/api/lernen/{z}"), &alex, json!(null)).await.1;
    assert_eq!((&l["weg"], &l["pfad"]), (&json!(false), &json!(null)));

    // Dasselbe über die anderen Wege: einzelne Teile, „Für alle“, Auswahl eines Links und Einlösen eines Links.
    let (_, e) = a.ruf("POST", "/api/einladungen", &admin, json!([])).await;
    let (link, marke) = (e["id"].as_i64().unwrap(), e["link"].as_str().unwrap().to_string());
    for weg in ["teil", "alle", "einloesen", "auswahl"] {
        lerne(&alex, id_alex).await;
        a.ruf("DELETE", &w, &admin, json!(null)).await;
        assert_eq!((a.ruf("GET", &zettel, &alex, json!(null)).await.0, stand(id_alex)), (404, [1; 5]), "{weg}");
        match weg {
            "teil" => { a.gib(&admin, g, z, "quiz", None).await; }
            "alle" => { a.ruf("PUT", &w, &admin, json!({"freigegeben": true})).await; }
            "einloesen" => {
                a.ruf("PUT", &format!("/api/einladungen/{link}"), &admin, json!([z])).await;
                assert_eq!(stand(id_alex), [1; 5], "den Link hat Alex noch nicht");
                assert_eq!(a.ruf("POST", &format!("/api/link/{marke}"), &alex, json!(null)).await.0, 204);
            }
            _ => { a.ruf("PUT", &format!("/api/einladungen/{link}"), &admin, json!([z])).await; }
        }
        assert_eq!((a.ruf("GET", &zettel, &alex, json!(null)).await.0, stand(id_alex)), (200, [0; 5]), "{weg}");
        // Für die nächste Runde den ganzen Zettel, ohne Unterbrechung.
        frei(json!([id_alex])).await;
    }
}

#[tokio::test]
async fn teile_werden_beim_bearbeiten_zur_ganzen_freigabe() {
    let a = App::neu();
    let (admin, _, z, _) = a.klasse().await;
    let (alex, id, g) = a.mitglied(&admin, "Alex").await;
    let (_, luca, _) = a.mitglied(&admin, "Luca").await;
    let w = format!("/api/zettel/{z}/freigabe");
    a.gib(&admin, g, z, "lesen", None).await;
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.1["empfaenger"][0]["teile"], json!(["lesen"]));
    // Wer später in die Gruppe kommt, sieht auch einzelne Teile nicht.
    a.ruf("PUT", &format!("/api/gruppen/{g}/nutzer"), &admin, json!([id, luca])).await;
    assert_eq!(a.ruf("GET", &w, &admin, json!(null)).await.1["empfaenger"].as_array().unwrap().len(), 1);
    a.m.db.tu("UPDATE freigaben SET erstellt = 100", []).unwrap();
    a.m.db.tu("UPDATE freigabe_nutzer SET seit = 100", []).unwrap();
    assert_eq!(a.ruf("POST", &w, &admin, json!({"personen": [id]})).await.0, 204);
    let f = a.ruf("GET", &w, &admin, json!(null)).await.1;
    assert_eq!((&f["erstellt"], f["bearbeitet"].is_i64(), &f["empfaenger"][0]["gruppen"], &f["empfaenger"][0]["seit"], &f["empfaenger"][0]["teile"]), (&json!(100), true, &json!(["Gruppe Alex"]), &json!(100), &json!([])));
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z}"), &alex, json!(null)).await.1["kurz"]["quiz"], json!(true));
    let l = a.ruf("GET", "/api/freigaben", &admin, json!(null)).await.1;
    assert_eq!((&l[0]["weg"], &l[0]["ziel"], &l[0]["art"]), (&json!("personen"), &json!("Ausgewählt über Gruppe Alex"), &json!(null)));
    // Eine leere Gruppe lässt sich nicht freigeben.
    let (_, leer) = a.ruf("POST", "/api/gruppen", &admin, json!("Leer")).await;
    assert_eq!(a.ruf("POST", "/api/freigaben", &admin, json!({"gruppe": leer, "zettel": z, "art": "quiz"})).await.0, 400);
}
