//! Lernpfad und Durchgang: Stationen, Fehler wiederholen, ältere Pfade.

use super::*;

#[tokio::test]
async fn lernpfad_station_fuer_station() {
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
    assert_eq!(weg(&p), ["1 lernen dran", "2 lernen gesperrt", "0 pruefen gesperrt", "0 aufgaben offen"], "die Probearbeit ist immer offen");
    assert_eq!((&p["kurz"]["einheiten"], &p["kurz"]["einheiten_fertig"], &p["kurz"]["heute_offen"], &p["kurz"]["fortschritt"]), (&json!(2), &json!(0), &json!(1), &json!(0)));
    let tag = |t: i64| json!((db::heute() + chrono::Duration::days(t)).to_string());
    assert_eq!((&p["einheiten"][0]["tag"], &p["einheiten"][1]["tag"]), (&tag(0), &tag(1)));
    let s = |e: usize, i: usize| p["einheiten"][e]["stationen"][i].clone();

    // Gesperrtes bleibt zu, auch wenn man es direkt anfragt.
    for (e, i) in [(1, 0), (2, 0)] { assert_eq!(mache_station(&a, &kind, &w, &s(e, i), 0).await.0, 409, "{e} {i}"); }
    // Nur die Probearbeit geht schon jetzt, ohne dass sich am Weg etwas ändert.
    assert_eq!(a.ruf("POST", &format!("{w}/probe"), &kind, json!(null)).await.0, 200, "auch bei unfertigem Lernpfad");
    assert_eq!(weg(&lade().await), weg(&p));
    let erste = s(0, 0);
    for x in ["durchgang", "station"] { assert_eq!(a.ruf("POST", &format!("{w}/{x}"), &admin, ort(&erste)).await.0, 404, "fremder Pfad"); }
    assert_eq!(antworte(&a, &admin, &w, &erste, 0, "").await, 404, "fremder Pfad");
    assert_eq!(antworte(&a, &kind, &w, &erste, 0, "").await, 409, "noch nicht geöffnet");
    assert_eq!(a.ruf("POST", &format!("{w}/station"), &kind, ort(&erste)).await.0, 409);

    assert_eq!(mache_station(&a, &kind, &w, &erste, 0).await, (200, json!(3)));
    // Danach geht es morgen weiter. Wer mag, macht gleich weiter.
    let p3 = lade().await;
    assert_eq!(weg(&p3)[..2], ["1 lernen geschafft", "2 lernen dran"]);
    assert_eq!((&p3["einheiten"][0]["fertig"], &p3["einheiten"][0]["tag"], &p3["einheiten"][1]["tag"]), (&json!(true), &tag(0), &tag(1)));
    assert_eq!((&p3["kurz"]["einheiten_fertig"], &p3["kurz"]["heute_offen"], &p3["kurz"]["fortschritt"]), (&json!(1), &json!(0), &json!(25)));
    assert_eq!(p3["einheiten"][1]["stationen"][0]["auffrischen"], erste["fragen"], "alte Frage zum Festigen");

    // Nach dem erneuten Öffnen ist alles noch da. Am nächsten Tag kommt erst die Wiederholung.
    a.m.db.tu("DELETE FROM etappen", []).unwrap();
    a.m.db.tu("UPDATE karten SET zuletzt = ?", [(db::heute() - chrono::Duration::days(3)).to_string()]).unwrap();
    a.m.db.tu("UPDATE stationen SET am = ?", [(db::heute() - chrono::Duration::days(3)).to_string()]).unwrap();
    let p4 = lade().await;
    assert_eq!(weg(&p4)[..3], ["1 lernen geschafft", "2 heute dran", "2 lernen gesperrt"]);
    assert_eq!(p4["einheiten"][1]["tag"], tag(0), "Verpasstes rückt nach");
    let wieder = p4["einheiten"][1]["stationen"][0].clone();
    assert_eq!(gehe_durch(&a, &kind, &w, &wieder, 1, false).await.1["sterne"], json!(0), "Fälliges soll am Ende sitzen");
    assert_eq!(weg(&lade().await)[1], "2 heute dran");
    let (_, d) = a.ruf("POST", &format!("{w}/durchgang"), &kind, ort(&wieder)).await;
    assert_eq!(antworte(&a, &kind, &w, &wieder, 0, &richtig(&d["stuecke"][0]["uebung"]["aufgabe"])).await, 204);
    assert_eq!(a.ruf("POST", &format!("{w}/station"), &kind, ort(&wieder)).await.1["sterne"], json!(1));
    assert_eq!(weg(&lade().await)[..3], ["1 lernen geschafft", "2 heute geschafft", "2 lernen dran"]);

    let s = dran(&lade().await);
    assert_eq!(mache_station(&a, &kind, &w, &s, 0).await.1, json!(3), "{s}");
    let p5 = lade().await;
    assert_eq!(weg(&p5)[3..], ["0 pruefen dran", "0 aufgaben offen"]);
    assert_eq!(mache_station(&a, &kind, &w, &dran(&p5), 0).await.1, json!(3));
    let p6 = lade().await;
    assert_eq!((&p6["probe"], dran(&p6)["art"].clone()), (&json!({"bereit": true, "geschrieben": false, "note": null}), json!("aufgaben")));
    assert_eq!((&p6["kurz"]["sterne"], &p6["kurz"]["sterne_moeglich"]), (&json!(9), &json!(9)));
    let (_, b) = a.ruf("POST", &format!("{w}/probe"), &kind, json!(null)).await;
    assert_eq!(b["thema"], json!("Buch"));
    a.ruf("POST", &format!("/api/bearbeitungen/{}/abgeben", b["id"]), &kind, json!(null)).await;
    let p7 = lade().await;
    assert_eq!((&p7["probe"]["geschrieben"], &p7["kurz"]["fortschritt"], dran(&p7)), (&json!(true), &json!(100), json!(null)));

    // Geschafftes darf man wiederholen, der beste Versuch zählt.
    assert_eq!(mache_station(&a, &kind, &w, &p7["einheiten"][0]["stationen"][0], 1).await, (200, json!(1)));
    assert_eq!((lade().await["kurz"]["sterne"].clone(), lade().await["einheiten"][0]["tag"].clone()), (json!(9), tag(-3)));
    // Zurückgezogener Zettel verschwindet, der Pfad bleibt benutzbar und behält seinen Stand.
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": false})).await;
    let leer = lade().await;
    assert_eq!((&leer["kurz"]["heute_offen"], &leer["einheiten"]), (&json!(0), &json!([])));
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM stationen", []).unwrap(), 3);
}

#[tokio::test]
async fn durchgang_merkt_sich_alles_und_uebt_die_fehler() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let fragen: Vec<Value> = (0..6).map(|i| json!({"id": i, "stufe": 1, "frage": format!("F{i}?"), "antwort": "A", "falsch": ["B", "C", "D"]})).collect();
    let inhalt = json!({"ueberblick": "Ü", "erklaerschritte": ["Das Blatt fängt Licht mit dem Farbstoff Chlorophyll ein."], "begriffe": ["Chlorophyll: grüner Farbstoff", "Glucose: Traubenzucker", "Stärke: Speicherstoff"], "fragen": fragen});
    let z = a.zettel("Blatt", &inhalt);
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    vorrat(&a, z + 100, json!({"text": "Ein Blatt fängt Licht mit Chlorophyll ein.", "punkte": 1, "stufe": 1, "form": {"art": "auswahl", "optionen": ["Richtig", "Falsch"], "richtig": [0], "mehrere": false}}));
    let w = format!("/api/pfade/{}", plane(&a, &kind, z).await);
    let lade = || async { a.ruf("GET", &w, &kind, json!(null)).await.1 };
    let s = dran(&lade().await);
    assert_eq!((&s["art"], &s["aufgaben"], &s["erledigt"], &s["teile"]), (&json!("lernen"), &json!(10), &json!(0), &json!(0)));
    let auf = || async { a.ruf("POST", &format!("{w}/durchgang"), &kind, ort(&s)).await.1 };
    let d = auf().await;
    let stuecke = d["stuecke"].as_array().unwrap().clone();
    assert_eq!(stuecke.iter().filter(|x| !x["uebung"].is_null()).count(), 10, "so viele, wie die Karte vorher verspricht");
    assert!(stuecke[0]["uebung"].is_null(), "erst die Erklärung");
    let arten: std::collections::BTreeSet<&str> = stuecke[1..].iter().map(|x| x["uebung"]["aufgabe"]["form"]["art"].as_str().unwrap()).collect();
    assert_eq!((stuecke.len(), arten.into_iter().collect::<Vec<_>>()), (11, vec!["auswahl", "frei", "luecken", "zuordnen"]), "sechs Fragen, Paare, eine Lücke und eine aus dem Vorrat, dazu eine aus dem Kopf");
    assert_eq!(stuecke[1..10].iter().filter(|x| x["uebung"]["aufgabe"]["form"]["art"] == "frei").count(), 0, "die kommt erst am Ende");
    assert_eq!(lade().await["mindestens"], json!(1));

    // Nach zwei Stücken unterbrechen: Beim nächsten Mal geht es genau dort weiter.
    assert_eq!(antworte(&a, &kind, &w, &s, 0, "").await, 204);
    assert_eq!(antworte(&a, &kind, &w, &s, 1, "[9]").await, 204);
    assert_eq!(antworte(&a, &kind, &w, &s, 99, "").await, 409);
    let (h, e) = (dran(&lade().await), auf().await);
    assert_eq!((&h["erledigt"], &h["teile"], &h["aufgaben"], &h["stand"], &h["gelernt"]), (&json!(1), &json!(11), &json!(10), &json!("dran"), &json!([])));
    assert_eq!((&e["stuecke"][0]["geschafft"], &e["stuecke"][1]["erst"], &e["stuecke"][1]["uebung"], &e["sekunden"]), (&json!(true), &json!(false), &stuecke[1]["uebung"], &json!(10)));
    assert_eq!(a.ruf("POST", &format!("{w}/station"), &kind, ort(&s)).await.0, 409, "da fehlt noch viel");
    let kim = a.m.db.zahl("SELECT id FROM nutzer WHERE name = 'Kim'", []).unwrap();
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM leistungen WHERE nutzer = ? AND anteil = 0", [kim]).unwrap(), 1);

    // Fünf von zehn falsch: Ohne Verbessern bleibt die Einheit offen, danach ist sie geschafft.
    for (i, x) in stuecke.iter().enumerate().skip(2) { let gut = richtig(&x["uebung"]["aufgabe"]); assert_eq!(antworte(&a, &kind, &w, &s, i, if i < 6 { "[9]" } else { &gut }).await, 204); }
    let (_, r) = a.ruf("POST", &format!("{w}/station"), &kind, ort(&s)).await;
    assert_eq!(r, json!({"sterne": 0, "xp": 55, "punkte": 50, "sekunden": 55, "fehler": 5}));
    assert_eq!((dran(&lade().await)["erledigt"].clone(), lade().await["kurz"]["einheiten_fertig"].clone()), (json!(6), json!(0)), "offene Fehler zählen noch nicht");
    for (i, x) in stuecke.iter().enumerate().take(6).skip(1) { assert_eq!(antworte(&a, &kind, &w, &s, i, &richtig(&x["uebung"]["aufgabe"])).await, 204); }
    let (_, r) = a.ruf("POST", &format!("{w}/station"), &kind, ort(&s)).await;
    assert_eq!(r, json!({"sterne": 1, "xp": 80, "punkte": 50, "sekunden": 80, "fehler": 0}));
    let p = lade().await;
    assert_eq!((&p["einheiten"][0]["fertig"], &p["einheiten"][0]["stationen"][0]["erledigt"]), (&json!(true), &json!(0)));
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM durchgaenge", []).unwrap(), 0);
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM leistungen WHERE nutzer = ?", [kim]).unwrap(), 10, "jede Aufgabe zählt einmal");
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM karten WHERE nutzer = ? AND fach = 1", [kim]).unwrap(), 6);

    // Wiederholen mit offenen Fehlern bringt nichts dazu, nimmt aber auch nichts weg.
    assert_eq!(gehe_durch(&a, &kind, &w, &s, 1, false).await.1["sterne"], json!(0));
    assert_eq!(lade().await["einheiten"][0]["fertig"], json!(true));
    // Ändert sich der Lernzettel, beginnt der Durchgang neu.
    auf().await;
    antworte(&a, &kind, &w, &s, 0, "").await;
    assert_eq!(auf().await["stuecke"][0]["geschafft"], json!(true));
    a.m.db.tu("UPDATE zettel SET inhalt = replace(inhalt, 'F1?', 'Neu?') WHERE ganz = ?", [z]).unwrap();
    assert_eq!(auf().await["stuecke"][0]["geschafft"], json!(false));
}

#[tokio::test]
async fn naechste_einheit_erst_wenn_alles_stimmt() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let fragen: Vec<Value> = (0..12).map(|i| json!({"id": i, "stufe": 1, "frage": format!("F{i}?"), "antwort": "A", "falsch": ["B", "C", "D"]})).collect();
    let z = a.zettel("Zellen", &json!({"ueberblick": "Ü", "erklaerschritte": ["a", "b"], "fragen": fragen}));
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let (_, id) = a.ruf("POST", "/api/pfade", &kind, json!({"titel": "Bio", "datum": null, "ziel": 2, "kapitel": [z + 100], "anzahl": 2, "minuten": 15, "wuensche": []})).await;
    let w = format!("/api/pfade/{id}");
    let lade = || async { a.ruf("GET", &w, &kind, json!(null)).await.1 };
    let p = lade().await;
    let (erste, zweite) = (p["einheiten"][0]["stationen"][0].clone(), p["einheiten"][1]["stationen"][0].clone());

    // Ein einziger offener Fehler reicht: Die Einheit bleibt offen, die nächste gesperrt.
    let (_, r) = gehe_durch(&a, &kind, &w, &erste, 1, false).await;
    assert_eq!((&r["sterne"], &r["fehler"]), (&json!(0), &json!(1)));
    let p = lade().await;
    assert_eq!((&p["kurz"]["einheiten_fertig"], &weg(&p)[..2]), (&json!(0), &["1 lernen dran".to_string(), "2 lernen gesperrt".into()][..]));
    assert_eq!(a.ruf("POST", &format!("{w}/durchgang"), &kind, ort(&zweite)).await.0, 409);
    assert_eq!(a.m.db.zahl("SELECT (SELECT count(*) FROM stationen) + (SELECT count(*) FROM gelesen)", []).unwrap(), 0);

    // Beim nächsten Öffnen ist nur noch der Fehler übrig. Ist er verbessert, geht es weiter.
    let (_, d) = a.ruf("POST", &format!("{w}/durchgang"), &kind, ort(&erste)).await;
    let offen: Vec<usize> = d["stuecke"].as_array().unwrap().iter().enumerate().filter(|x| x.1["geschafft"] == json!(false)).map(|x| x.0).collect();
    assert_eq!(offen.len(), 1);
    assert_eq!(antworte(&a, &kind, &w, &erste, offen[0], &richtig(&d["stuecke"][offen[0]]["uebung"]["aufgabe"])).await, 204);
    assert_eq!(a.ruf("POST", &format!("{w}/station"), &kind, ort(&erste)).await.1["fehler"], json!(0));
    assert_eq!(weg(&lade().await)[..2], ["1 lernen geschafft", "2 lernen dran"]);
}

#[tokio::test]
async fn lernpfad_aendern_behaelt_geschafftes() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let fragen: Vec<Value> = (0..12).map(|i| json!({"id": i, "stufe": 1, "frage": format!("F{i}?"), "antwort": "A", "falsch": ["B", "C", "D"]})).collect();
    let inhalt = json!({"ueberblick": "Ü", "erklaerschritte": ["a", "b", "c", "d", "e", "f"], "fragen": fragen});
    let (z1, z2, privat) = (a.zettel("Zellteilung", &inhalt), a.zettel("Fotosynthese", &inhalt), a.zettel("Geheim", &inhalt));
    a.m.db.tu("UPDATE zettel SET thema = (SELECT titel FROM lernzettel WHERE id = ganz)", []).unwrap();
    for z in [z1, z2] { a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await; }

    // Angeboten wird nur, womit die Person lernen darf.
    let (_, themen) = a.ruf("GET", "/api/pfade/themen", &kind, json!(null)).await;
    assert_eq!(themen.as_array().unwrap().iter().map(|t| t["thema"].as_str().unwrap()).collect::<Vec<_>>(), ["Fotosynthese", "Zellteilung"], "Neues zuerst");
    let frage = |k: Value, anzahl: Value, tage: Option<i64>| json!({"kapitel": k, "datum": tage.map(|t| (db::heute() + chrono::Duration::days(t)).to_string()), "ziel": 2, "minuten": 20, "anzahl": anzahl});
    let k = json!([z1 + 100, z2 + 100]);
    assert_eq!(a.ruf("POST", "/api/pfade/entwurf", &kind, frage(json!([privat + 100]), json!(null), None)).await.0, 400, "nicht freigegeben");
    assert_eq!(a.ruf("POST", "/api/pfade/entwurf", &kind, frage(json!([]), json!(null), None)).await.0, 400);
    assert_eq!(a.ruf("POST", "/api/pfade/entwurf", &kind, frage(k.clone(), json!(21), None)).await.0, 400);
    assert_eq!(a.ruf("POST", "/api/pfade/entwurf", &kind, frage(k.clone(), json!(3), Some(-1))).await.0, 400);
    let (_, e) = a.ruf("POST", "/api/pfade/entwurf", &kind, frage(k.clone(), json!(null), Some(0))).await;
    assert_eq!((e["vorschlag"].as_u64(), e["einheiten"].as_array().unwrap().iter().all(|x| x["tag"] == json!(db::heute().to_string()))), (Some(3), true), "Prüfung heute: alles heute");
    let (_, e) = a.ruf("POST", "/api/pfade/entwurf", &kind, frage(k.clone(), json!(4), None)).await;
    assert_eq!(e["einheiten"].as_array().unwrap().iter().map(|x| x["titel"].as_str().unwrap()).collect::<Vec<_>>(), ["Zellteilung, Teil 1", "Zellteilung, Teil 2", "Fotosynthese, Teil 1", "Fotosynthese, Teil 2"]);
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM pfade", []).unwrap(), 0, "ein Entwurf legt nichts an");

    let (s, id) = a.ruf("POST", "/api/pfade", &kind, json!({"titel": "Bio", "datum": null, "ziel": 2, "kapitel": [z1 + 100], "anzahl": 3, "minuten": 15, "wuensche": ["Fotosynthese", "Genetik"]})).await;
    assert_eq!(s, 200, "{id}");
    let w = format!("/api/pfade/{id}");
    let lade = || async { a.ruf("GET", &w, &kind, json!(null)).await.1 };
    let p = lade().await;
    assert_eq!((&p["kurz"]["auto"], &p["kurz"]["termin"], &p["kurz"]["einheiten"], &p["wuensche"], &p["neue_themen"][0]["thema"]), (&json!(null), &json!(false), &json!(3), &json!(["Fotosynthese", "Genetik"]), &json!("Fotosynthese")));
    let s = dran(&lade().await);
    assert_eq!(mache_station(&a, &kind, &w, &s, 0).await.1, json!(3), "{s}");
    let s = dran(&lade().await);
    a.ruf("POST", &format!("{w}/durchgang"), &kind, ort(&s)).await;
    assert_eq!(lade().await["mindestens"], json!(2), "nur geöffnet zählt nicht als begonnen");
    antworte(&a, &kind, &w, &s, 0, "").await;
    let vorher = lade().await;
    assert_eq!((&vorher["kurz"]["einheiten_fertig"], &vorher["mindestens"]), (&json!(1), &json!(3)), "eine geschafft, eine begonnen");

    // Mehr Einheiten, weniger, ein Termin, neue Themen: Geschafftes und Begonnenes bleibt genau so stehen.
    let datum = json!((db::heute() + chrono::Duration::days(9)).to_string());
    for (was, anzahl) in [(json!({"datum": null, "ziel": 2, "anzahl": 7}), 7), (json!({"datum": datum, "ziel": 2, "anzahl": 1}), 3), (json!({"datum": datum, "ziel": 1, "kapitel": k, "anzahl": 8}), 8), (json!({"datum": null, "ziel": 1}), 8)] {
        assert_eq!(a.ruf("PUT", &w, &admin, was.clone()).await.0, 404);
        assert_eq!(a.ruf("PUT", &w, &kind, was.clone()).await.0, 204, "{was}");
        let p = lade().await;
        assert_eq!((&p["kurz"]["einheiten"], &p["kurz"]["einheiten_fertig"], &p["kurz"]["termin"]), (&json!(anzahl), &json!(1), &json!(!was["datum"].is_null())), "{was}");
        for i in 0..2 { for t in ["nr", "themen", "fertig"] { assert_eq!(p["einheiten"][i][t], vorher["einheiten"][i][t]); } }
        assert_eq!((&weg(&p)[..2], dran(&p)["erledigt"].clone()), (&weg(&vorher)[..2], json!(1)));
    }
    assert_eq!(lade().await["neue_themen"], json!([]), "schon dabei");
    assert_eq!(a.ruf("PUT", &w, &kind, json!({"datum": null, "ziel": 2, "kapitel": [privat + 100]})).await.0, 400);
}

#[tokio::test]
async fn aeltere_lernpfade_behalten_ihren_stand() {
    let a = App::neu();
    let (_, _, z, _) = a.klasse().await;
    let admin = 1;
    let pfad = a.m.db.neu("INSERT INTO pfade (nutzer, titel, datum, ziel, zettel, erstellt, auto) VALUES (?, 'Alt', '2099-01-01', 2, ?, 1, ?)", rusqlite::params![admin, json!([z + 100]).to_string(), z]).unwrap();
    a.m.db.tu("INSERT INTO gelesen (pfad, zettel, schritt, sterne) VALUES (?, ?, 0, 2)", [pfad, z + 100]).unwrap();
    let ich = auth::Nutzer(gemeinsam::Ich { id: admin, name: String::new(), admin: true });
    let p = serde_json::to_value(pfad::pfad_ganz(&a.m, &ich, pfad::pfad_roh(&a.m, &ich, pfad).unwrap()).unwrap()).unwrap();
    assert_eq!((&p["kurz"]["einheiten"], &p["kurz"]["einheiten_fertig"], &p["kurz"]["sterne"]), (&json!(2), &json!(1), &json!(2)));
    assert_eq!(weg(&p)[..3], ["1 lernen geschafft", "2 heute dran", "2 lernen gesperrt"]);
    // Früher hatte eine Einheit mehrere Stationen. Davon ist die zweite begonnen und bleibt beim Umplanen stehen.
    let plan: Vec<Value> = serde_json::from_str(&a.m.db.eins("SELECT plan FROM pfade WHERE id = ?", [pfad], |r| r.get::<_, String>(0)).unwrap().unwrap()).unwrap();
    for art in ["lesen", "karten"] { a.m.db.tu("INSERT INTO stationen VALUES (?, ?, ?, 0, '2026-12-01')", rusqlite::params![pfad, plan[1]["nr"].as_i64(), art]).unwrap(); }
    let p = serde_json::to_value(pfad::pfad_ganz(&a.m, &ich, pfad::pfad_roh(&a.m, &ich, pfad).unwrap()).unwrap()).unwrap();
    assert_eq!((weg(&p)[2].as_str(), &p["mindestens"], &p["einheiten"][1]["nr"]), ("2 lernen gesperrt", &json!(2), &plan[1]["nr"]));
}
