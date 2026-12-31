//! Melden, Fehlerheft, Termine, Trainer, Bilder, Sicherung, Erinnerungen.

use super::*;

#[tokio::test]
async fn aufgaben_melden() {
    let a = App::neu();
    let (admin, kind, z, p) = a.klasse().await;
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let r = quizfrage(&a, &kind, z, "").await;
    let melde = |wo: Value, grund: u8, text: &'static str| json!({"ort": wo, "grund": grund, "text": text});
    let quiz = json!({"wo": "quiz", "runde": r["id"], "stelle": 0});
    assert_eq!(a.ruf("POST", "/api/meldungen", &kind, melde(quiz.clone(), 9, "")).await.0, 400);
    assert_eq!(a.ruf("POST", "/api/meldungen", &admin, melde(quiz.clone(), 0, "")).await.0, 404, "nur im eigenen Quiz");
    assert_eq!(a.ruf("POST", "/api/meldungen", &kind, melde(quiz.clone(), 0, "B stimmt auch")).await.0, 204);
    assert_eq!(a.ruf("POST", "/api/meldungen", &kind, melde(quiz, 1, "B stimmt auch")).await.0, 204, "noch einmal ändert nur die eigene Meldung");
    // Aus der Probearbeit, auch während sie läuft. Die Lösung kommt dabei nicht zurück.
    let (_, b) = a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &kind, json!(null)).await;
    assert_eq!(a.ruf("POST", "/api/meldungen", &kind, melde(json!({"wo": "probe", "bearbeitung": b["id"], "stelle": 0}), 2, "")).await, (204, Value::Null));
    assert_eq!(a.ruf("POST", "/api/meldungen", &kind, melde(json!({"wo": "probe", "bearbeitung": b["id"], "stelle": 7}), 2, "")).await.0, 404);

    for (art, w) in [("GET", "/api/meldungen"), ("DELETE", "/api/meldungen/1"), ("DELETE", "/api/meldungen/1/aufgabe")] { assert_eq!(a.ruf(art, w, &kind, json!(null)).await.0, 403, "{art} {w}"); }
    assert_eq!(a.ruf("GET", "/api/neues", &admin, json!(null)).await.1["meldungen"], 2);
    assert_eq!(a.ruf("GET", "/api/neues", &kind, json!(null)).await.1["meldungen"], 0);
    let (_, l) = a.ruf("GET", "/api/meldungen", &admin, json!(null)).await;
    assert!(!l.to_string().contains("Kim") && l.to_string().contains("GEHEIM"));
    let (frage, arbeit) = if l[0]["loeschbar"] == true { (&l[0], &l[1]) } else { (&l[1], &l[0]) };
    assert_eq!((&frage["mal"], &frage["gruende"], &frage["probe"]), (&json!(1), &json!(["Mehrere Antworten stimmen: B stimmt auch"]), &Value::Null));
    assert_eq!((&arbeit["probe"], &arbeit["loeschbar"]), (&json!(p), &json!(false)));
    assert_eq!(a.ruf("DELETE", &format!("/api/meldungen/{}/aufgabe", arbeit["id"]), &admin, json!(null)).await.0, 400);
    assert_eq!(a.ruf("DELETE", &format!("/api/meldungen/{}", arbeit["id"]), &admin, json!(null)).await.0, 204);
    let vorher = a.ruf("GET", &format!("/api/zettel/{z}"), &admin, json!(null)).await.1["kapitel"][0]["inhalt"]["fragen"].as_array().unwrap().len();
    assert_eq!(a.ruf("DELETE", &format!("/api/meldungen/{}/aufgabe", frage["id"]), &admin, json!(null)).await.0, 204);
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z}"), &admin, json!(null)).await.1["kapitel"][0]["inhalt"]["fragen"].as_array().unwrap().len(), vorher - 1);
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM versionen", []).unwrap(), 1, "die frühere Fassung bleibt");
    assert_eq!(a.ruf("GET", "/api/meldungen", &admin, json!(null)).await.1, json!([]));
}

#[tokio::test]
async fn fehlerheft_sammelt_bis_es_sitzt() {
    let a = App::neu();
    let (admin, kind, z, p) = a.klasse().await;
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    a.m.db.tu("UPDATE probearbeiten SET aufgaben = json_set(aufgaben, '$[0].kapitel', ?)", [z + 100]).unwrap();
    let heft = async || a.ruf("GET", "/api/fehlerheft", &kind, json!(null)).await.1;
    assert_eq!(heft().await, json!([]));
    assert_eq!(a.ruf("POST", "/api/fehlerheft", &kind, json!(null)).await.0, 400);
    quizfrage(&a, &kind, z, "").await;
    // Eine Aufgabe aus der Probearbeit, für die es kaum Punkte gab.
    let (_, b) = a.ruf("POST", &format!("/api/probearbeiten/{p}/start"), &kind, json!(null)).await;
    a.ruf("PUT", &format!("/api/bearbeitungen/{}/antworten", b["id"]), &kind, json!(["meins"])).await;
    a.ruf("POST", &format!("/api/bearbeitungen/{}/abgeben", b["id"]), &kind, json!(null)).await;
    a.ruf("PUT", &format!("/api/bearbeitungen/{}/punkte", b["id"]), &kind, json!([2.0])).await;
    let h = heft().await;
    assert_eq!(h.as_array().unwrap().len(), 2, "{h}");
    assert!(!h.to_string().contains("meins"), "eigene Antworten stehen nicht im Heft");
    assert_eq!(a.ruf("GET", "/api/fehlerheft", &admin, json!(null)).await.1, json!([]), "jeder sieht nur seine");
    assert_eq!(a.ruf("GET", "/api/heute", &kind, json!(null)).await.1["fehler_alle"], 2);

    // Üben: Lösungen kommen auch hier erst nach der Antwort.
    let (s, r) = a.ruf("POST", "/api/fehlerheft", &kind, json!(z)).await;
    assert_eq!((s, &r["titel"], r["fragen"].as_array().unwrap().len()), (200, &json!("Fehlerheft"), 2));
    assert!(!r.to_string().contains("GEHEIM"));
    let stelle = r["fragen"].as_array().unwrap().iter().position(|f| f["quelle"].is_object()).unwrap();
    let richtig = |r: &Value, i: usize| { let roh: String = a.m.db.eins("SELECT fragen FROM runden WHERE id = ?", [r["id"].as_i64()], |r| r.get(0)).unwrap().unwrap(); serde_json::from_str::<Value>(&roh).unwrap()[i]["aufgabe"]["form"]["richtig"].to_string() };
    a.ruf("POST", &format!("/api/runden/{}/antwort", r["id"]), &kind, json!({"stelle": stelle, "antwort": richtig(&r, stelle)})).await;
    let frage = async || heft().await.as_array().unwrap().iter().find(|e| e["schluessel"].as_str().unwrap().starts_with('f')).cloned();
    assert_eq!(frage().await.unwrap()["gut"], 0, "am selben Tag richtig zählt noch nicht");
    // An zwei anderen Tagen richtig: weg.
    let tage_zurueck = |n: i64| { a.m.db.tu("UPDATE leistungen SET am = am - ?", [n * 86400]).unwrap(); };
    for soll in [Some(1), None] {
        tage_zurueck(1);
        let (_, r) = a.ruf("POST", "/api/fehlerheft", &kind, json!(null)).await;
        let i = r["fragen"].as_array().unwrap().iter().position(|f| f["quelle"].is_object()).unwrap();
        a.ruf("POST", &format!("/api/runden/{}/antwort", r["id"]), &kind, json!({"stelle": i, "antwort": richtig(&r, i)})).await;
        assert_eq!(frage().await.map(|f| f["gut"].as_i64().unwrap()), soll);
    }
    // Ohne Freigabe verschwindet auch das Heft.
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": false})).await;
    assert_eq!(heft().await, json!([]));
}

#[tokio::test]
async fn termine_folgen_dem_lernpfad() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let in_tagen = |n: i64| (db::heute() + chrono::Duration::days(n)).to_string();
    let (_, id) = a.ruf("POST", "/api/pfade", &kind, json!({"titel": "Test Buch", "zettel": [z], "kapitel": [], "datum": in_tagen(5), "ziel": 2, "minuten": 20, "wuensche": []})).await;
    let heute = async || a.ruf("GET", "/api/heute", &kind, json!(null)).await.1;
    let h = heute().await;
    assert_eq!((&h["termine"][0]["titel"], &h["termine"][0]["datum"], &h["termine"][0]["fach"]), (&json!("Test Buch"), &json!(in_tagen(5)), &json!("Deutsch")), "{h}");
    assert!(h["schritte"][0]["minuten"].as_u64().unwrap() > 0 && h["schritte"][0]["tage"] == 5, "{h}");
    assert_eq!(a.ruf("PUT", &format!("/api/pfade/{id}"), &kind, json!({"datum": in_tagen(8), "ziel": 2})).await.0, 204);
    assert_eq!((heute().await["termine"][0]["datum"].clone(), heute().await["termine"].as_array().unwrap().len()), (json!(in_tagen(8)), 1));
    let t = heute().await["termine"][0]["id"].clone();
    assert_eq!(a.ruf("DELETE", &format!("/api/termine/{t}"), &kind, json!(null)).await.0, 400, "der gehört zum Lernpfad");
    for (art, w) in [("PUT", format!("/api/termine/{t}")), ("DELETE", format!("/api/termine/{t}"))] { assert_eq!(a.ruf(art, &w, &admin, json!({"fach": "x", "titel": "", "datum": in_tagen(1)})).await.0, 404, "fremde Termine gehen niemanden etwas an"); }

    // Die Arbeit war gestern: Note eintragen, danach neu planen. Die alte bleibt mit Note stehen.
    a.m.db.tu("UPDATE termine SET datum = ?", [in_tagen(-1)]).unwrap();
    a.m.db.tu("UPDATE pfade SET datum = ?", [in_tagen(-1)]).unwrap();
    assert_eq!(a.ruf("PUT", &format!("/api/termine/{t}"), &kind, json!({"fach": "Mathematik", "titel": "Anders", "datum": in_tagen(3), "note": "2+", "dran": "Kapitel 1"})).await.0, 204);
    let h = heute().await;
    assert_eq!((h["termine"].as_array().unwrap().len(), &h["vorbei"][0]["note"], &h["vorbei"][0]["titel"]), (0, &json!("2+"), &json!("Test Buch")), "Titel und Datum kommen aus dem Lernpfad");
    assert_eq!(a.ruf("PUT", &format!("/api/pfade/{id}"), &kind, json!({"datum": in_tagen(20), "ziel": 1})).await.0, 204);
    let h = heute().await;
    assert_eq!((h["termine"].as_array().unwrap().len(), h["vorbei"].as_array().unwrap().len()), (1, 1), "{h}");
    // Mit dem Lernpfad geht nur, was noch kommt.
    assert_eq!(a.ruf("DELETE", &format!("/api/pfade/{id}"), &kind, json!(null)).await.0, 204);
    let h = heute().await;
    assert_eq!((h["termine"].as_array().unwrap().len(), &h["vorbei"][0]["note"]), (0, &json!("2+")));

    // Die Note bleibt auch, wenn sie noch am Tag der Arbeit eingetragen wurde. Wer kein Fach hat, darf sie trotzdem eintragen.
    let (_, id) = a.ruf("POST", "/api/pfade", &kind, json!({"titel": "Heute", "zettel": [z], "kapitel": [], "datum": in_tagen(1), "ziel": 2, "minuten": 20, "wuensche": []})).await;
    a.m.db.tu("UPDATE termine SET datum = ?, fach = '' WHERE pfad = ?", rusqlite::params![in_tagen(0), id.as_i64()]).unwrap();
    let t = heute().await["termine"][0].clone();
    assert_eq!(t["fach"], "Schule");
    assert_eq!(a.ruf("PUT", &format!("/api/termine/{}", t["id"]), &kind, json!({"fach": "", "titel": "", "datum": in_tagen(0), "note": "1"})).await.0, 204);
    assert_eq!(a.ruf("DELETE", &format!("/api/pfade/{id}"), &kind, json!(null)).await.0, 204);
    assert_eq!((heute().await["termine"][0]["note"].clone(), heute().await["termine"][0]["pfad"].clone()), (json!("1"), json!(null)));
    assert_eq!(a.ruf("DELETE", &format!("/api/termine/{}", t["id"]), &kind, json!(null)).await.0, 204);

    // Eigene Termine ohne Lernpfad.
    assert_eq!(a.ruf("POST", "/api/termine", &kind, json!({"fach": "", "titel": "", "datum": in_tagen(3)})).await.0, 400);
    assert_eq!(a.ruf("POST", "/api/termine", &kind, json!({"fach": "Sport", "titel": "", "datum": in_tagen(900)})).await.0, 400);
    let (_, t) = a.ruf("POST", "/api/termine", &kind, json!({"fach": "Mathematik", "titel": "", "datum": in_tagen(3)})).await;
    assert_eq!(heute().await["termine"][0]["titel"], "Klassenarbeit");
    assert_eq!(a.ruf("DELETE", &format!("/api/termine/{t}"), &kind, json!(null)).await.0, 204);
    assert_eq!(heute().await["termine"], json!([]));
}

#[tokio::test]
async fn faecher_zeigen_nur_eigenes_und_das_dringende_zuerst() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    let in_tagen = |n: i64| (db::heute() + chrono::Duration::days(n)).to_string();
    let faecher = async |wer: &str| a.ruf("GET", "/api/faecher", wer, json!(null)).await;
    assert_eq!(faecher("").await.0, 401);
    assert_eq!(faecher(&kind).await, (200, json!([])), "ohne Freigabe gibt es kein Fach");
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let f = faecher(&kind).await.1;
    assert_eq!((&f[0]["name"], &f[0]["prozent"], &f[0]["zettel"], &f[0]["pfade"], &f[0]["arbeit"]), (&json!("Deutsch"), &json!(null), &json!(1), &json!([]), &json!(null)));

    // Eine Vokabelliste und eine Arbeit machen auch ohne Lernzettel ein Fach.
    a.ruf("POST", "/api/vokabeln", &kind, json!({"titel": "Unit 1", "fach": "Englisch", "text": "house = Haus"})).await;
    a.ruf("POST", "/api/termine", &kind, json!({"fach": "Sport", "titel": "", "datum": in_tagen(3)})).await;
    a.ruf("POST", "/api/termine", &kind, json!({"fach": "Deutsch", "titel": "Selbst eingetragen", "datum": in_tagen(2)})).await;
    let (_, id) = a.ruf("POST", "/api/pfade", &kind, json!({"titel": "Buch", "zettel": [z], "datum": in_tagen(2), "ziel": 2})).await;
    let f = faecher(&kind).await.1;
    assert_eq!(f.as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Deutsch", "Sport", "Englisch"], "die nächste Arbeit zuerst");
    let p = &f[0]["pfade"][0];
    assert_eq!((&p["kurz"]["id"], &p["zettel"], &p["weiter"]["heute"], &f[0]["prozent"]), (&id, &json!([z]), &json!(true), &json!(0)), "{f}");
    let pfad = a.ruf("GET", &format!("/api/pfade/{id}"), &kind, json!(null)).await.1;
    assert_eq!(p["weiter"]["titel"], pfad["einheiten"][0]["titel"]);
    // Dieselbe Arbeit aus dem Lernpfad und von Hand steht nur einmal da. Geht der Lernpfad, ist die eigene wieder zu sehen.
    let termine = async || a.ruf("GET", "/api/heute", &kind, json!(null)).await.1["termine"].as_array().unwrap().iter().map(|t| t["titel"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(termine().await, ["Buch", "Klassenarbeit"]);
    assert!(faecher(&admin).await.1.as_array().unwrap().iter().all(|f| f["pfade"] == json!([]) && f["arbeit"].is_null()), "fremder Stand geht niemanden etwas an");
    a.ruf("DELETE", &format!("/api/pfade/{id}"), &kind, json!(null)).await;
    assert_eq!(termine().await, ["Selbst eingetragen", "Klassenarbeit"]);
}

#[tokio::test]
async fn vokabeln_und_rechnen() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    let liste = |text: &str| json!({"titel": "Unit 1", "fach": "Englisch", "text": text});
    assert_eq!(a.ruf("POST", "/api/vokabeln", &kind, liste("nur Text")).await.0, 400);
    assert_eq!(a.ruf("POST", "/api/vokabeln", &kind, json!({"titel": "", "fach": "Mathematik", "text": "a = b"})).await.0, 400);
    let (_, id) = a.ruf("POST", "/api/vokabeln", &kind, liste("house = Haus\ndog = Hund")).await;
    let w = format!("/api/vokabeln/{id}");
    for (art, w) in [("GET", w.clone()), ("PUT", w.clone()), ("DELETE", w.clone()), ("GET", format!("{w}/runde")), ("POST", format!("{w}/antwort"))] {
        assert_eq!(a.ruf(art, &w, &admin, if art == "PUT" { liste("a = b") } else { json!({"fremd": "house", "richtung": "deutsch", "antwort": "Haus"}) }).await.0, 404, "{art} {w}");
    }
    let (_, r) = a.ruf("GET", &format!("{w}/runde"), &kind, json!(null)).await;
    assert_eq!((r.as_array().unwrap().len(), &r[0]["neu"], &r[0]["richtung"]), (2, &json!(true), &json!("deutsch")));
    assert_eq!(a.ruf("GET", "/api/heute", &kind, json!(null)).await.1["vokabeln"], 0, "neue Listen drängen nicht");
    for (wort, antwort) in [("house", "Haus"), ("dog", "Katze")] { assert_eq!(a.ruf("POST", &format!("{w}/antwort"), &kind, json!({"fremd": wort, "richtung": "deutsch", "antwort": antwort})).await.0, 204); }
    assert_eq!(a.m.db.alle("SELECT wort, stand FROM vokabelstand ORDER BY wort", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).unwrap(), [("dog".into(), 0), ("house".into(), 1)]);
    let (_, r) = a.ruf("GET", &format!("{w}/runde"), &kind, json!(null)).await;
    assert_eq!((r.as_array().unwrap().len(), &r[0]["richtung"], &r[0]["vokabel"]["fremd"]), (1, &json!("fremd"), &json!("house")), "jetzt andersherum");
    // Ändern behält den Stand der Wörter, die bleiben.
    assert_eq!(a.ruf("PUT", &w, &kind, liste("house = Haus; Gebäude\ncat = Katze")).await.0, 204);
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM vokabelstand", []).unwrap(), 1);
    assert_eq!(a.ruf("DELETE", &w, &kind, json!(null)).await.0, 204);
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM vokabelstand", []).unwrap(), 0);

    assert_eq!(a.ruf("POST", "/api/rechnen", &kind, json!({"thema": "gibt-es-nicht", "stimmt": true})).await.0, 404);
    for _ in 0..3 { a.ruf("POST", "/api/rechnen", &kind, json!({"thema": "prozent", "stimmt": true})).await; }
    assert_eq!(a.ruf("GET", "/api/rechnen", &kind, json!(null)).await.1[0]["stufe"], "allein");
    assert_eq!(a.ruf("GET", "/api/rechnen", &admin, json!(null)).await.1, json!([]));
    for w in ["/api/heute", "/api/fehlerheft", "/api/meldungen", "/api/vokabeln", "/api/rechnen"] { assert_eq!(a.ruf("GET", w, "", json!(null)).await.0, 401, "{w}"); }
}

/// Beim Schreiben sucht die KI nur Stellen. Was nicht im Text steht, zählt nicht.
#[tokio::test]
async fn schreiben_mit_belegten_stellen() {
    let app = Router::new().route("/v1/chat/completions", post(|Json(v): Json<Value>| async move {
        let f = v["messages"].to_string();
        let stelle = if f.contains("die Behauptung, also") { "Die Stadt braucht Radwege." } else if f.contains("konkretes Beispiel") { "Das steht gar nicht da." } else { "" };
        let teil = json!({"choices": [{"message": {"content": json!({"stelle": stelle}).to_string()}, "delta": {"content": json!({"stelle": stelle}).to_string()}}]});
        if v["stream"] == json!(true) { ([(header::CONTENT_TYPE, "text/event-stream")], format!("data: {teil}\n\ndata: [DONE]\n\n")) } else { ([(header::CONTENT_TYPE, "application/json")], teil.to_string()) }
    }));
    let a = App::mit(cloud(&anbieter::tests::server(app).await), None);
    let (admin, kind, ..) = a.klasse().await;
    let text = json!({"baustein": "eroerterung-absatz", "thema": "Radwege", "text": "Die Stadt braucht Radwege. Sie sind sicher."});
    for falsch in [json!({"baustein": "gibt-es-nicht", "thema": "", "text": "x"}), json!({"baustein": "karte", "thema": "", "text": "  "}), json!({"baustein": "karte", "thema": "", "text": "x".repeat(3001)})] { assert_eq!(a.ruf("POST", "/api/texte", &kind, falsch).await.0, 400); }
    let (_, id) = a.ruf("POST", "/api/texte", &kind, text.clone()).await;
    let w = format!("/api/texte/{id}");
    let (s, r) = a.ruf("POST", &format!("{w}/rueckmeldung"), &kind, json!(null)).await;
    assert_eq!((s, r), (200, json!(["Die Stadt braucht Radwege.", null, null, null])));
    // Auch der Admin kommt nicht an fremde Texte.
    assert_eq!(a.hole(&admin, "/api/texte").await, json!([]));
    for (art, pfad, d) in [("PUT", w.clone(), text.clone()), ("DELETE", w.clone(), json!(null)), ("POST", format!("{w}/rueckmeldung"), json!(null))] { assert_eq!(a.ruf(art, &pfad, &admin, d).await.0, 404, "{art}"); }
    // Nur der Titel ist neu: Die Rückmeldung bleibt. Ein neuer Text braucht eine neue.
    a.ruf("PUT", &w, &kind, json!({"baustein": "eroerterung-absatz", "thema": "Mehr Radwege", "text": text["text"]})).await;
    assert_eq!(a.hole(&kind, "/api/texte").await[0]["stellen"][0], json!("Die Stadt braucht Radwege."));
    a.ruf("PUT", &w, &kind, json!({"baustein": "eroerterung-absatz", "thema": "", "text": "Ganz neu."})).await;
    assert_eq!(a.hole(&kind, "/api/texte").await[0]["stellen"], json!(null));
    assert_eq!(a.ruf("DELETE", &w, &kind, json!(null)).await.0, 204);
}

/// Genaue Bilder: Ins Internet gehen nur Suchwörter, angesehen werden sie nur vom eigenen Rechner, sehen darf sie nur, wer den Zettel lesen darf.
#[tokio::test]
async fn genaue_bilder_kommen_geprueft_und_mit_urheber() {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nBILD";
    let gesehen = Gesehen::default();
    let g = gesehen.clone();
    let app = Router::new().fallback(move |r: Request| { let g = g.clone(); async move {
        let u = r.uri().to_string();
        g.lock().unwrap().push(u.clone());
        if u.contains("upload.wikimedia.org") { return if u.contains("fremd") { "<svg onload=alert(1)>".into_response() } else { PNG.into_response() }; }
        let b = |n: &str, lizenz: &str| json!({"title": format!("Datei:{n}.svg"), "imageinfo": [{"mime": "image/svg+xml", "width": 900, "thumburl": format!("https://upload.wikimedia.org/{n}.png"), "descriptionurl": format!("https://commons.wikimedia.org/wiki/{n}"),
            "extmetadata": {"LicenseShortName": {"value": lizenz}, "LicenseUrl": {"value": "https://creativecommons.org/licenses/by-sa/3.0"}, "Artist": {"value": "<b>Mia</b>"}, "ImageDescription": {"value": "Schnitt durch das Herz, beschriftet: Vorhof, Kammer, Klappe"}}}]});
        Json(json!({"query": {"pages": [b("geschuetzt", "Fair use"), b("fremd", "CC0"), b("Herz_de", "CC BY-SA 3.0")]}})).into_response()
    } });
    let netz = anbieter::tests::server(app).await;
    let (pc, fragen) = falsche_ki(|f| if f.contains("Schulthema") { json!({"dinge": ["Herz"]}) } else if f.contains("Wähle aus den Bildern") { json!({"nummern": [1, 2]}) }
        else if f.contains("Sieh genau hin") { json!({"passt": true, "schrift": "deutsch", "beschriftungen": ["Vorhof", "Kammer"]}) }
        else if f.contains("Lies ab") { json!({"woerter": ["VORHOF", "Kammer"]}) }
        else if f.contains("Vergleiche streng") { json!({"urteile": (1..=5).map(|n| json!({"nr": n, "punkte": 2})).collect::<Vec<_>>()}) }
        else { json!({"teile": [{"teil": "Vorhof", "aufgabe": "nimmt das Blut auf"}, {"teil": "Kammer", "aufgabe": "pumpt"}, {"teil": "Klappe", "aufgabe": "verhindert Rückfluss"}], "zusammen": "Blut fließt durch das Herz."}) }.to_string()).await;
    let (wolke, w) = falsche_ki(|_| "{}".into()).await;
    let a = App::mit(anbieter::tests::ki(Some(anbieter::tests::anbieter(anbieter::Art::Connector, &pc)), Some(anbieter::tests::anbieter(anbieter::Art::Cloud("Mistral"), &wolke))), Some(netz));
    let (admin, kind, z, _) = a.klasse().await;
    let k = z + 100;
    // Der Text kommt nur aus den Aufschrieben, Bilder gibt es trotzdem.
    let vorhaben = a.m.db.neu("INSERT INTO vorhaben (angaben, phase, erstellt) VALUES ('{\"internet\":false}', 'fertig', 1)", []).unwrap();
    a.m.db.tu("UPDATE zettel SET fach = 'Biologie', thema = 'Herz und Kreislauf', aus_aufschrieben = 1, vorhaben = ?, inhalt = ? WHERE id = ?", rusqlite::params![vorhaben, json!({"ueberblick": "GEHEIMES HEFT: Das Herz pumpt.", "erklaerschritte": ["Zuerst etwas anderes.", "Vorhof, Kammer und Klappe im Herz"]}).to_string(), k]).unwrap();
    tokio::spawn(ki::arbeite(a.m.clone()));
    ki::beauftrage(&a.m, "bilder", None, k).unwrap();
    let inhalt = || a.m.db.eins("SELECT inhalt FROM zettel WHERE id = ?", [k], |r| Ok(serde_json::from_str::<gemeinsam::Inhalt>(&r.get::<_, String>(0)?).unwrap())).unwrap().unwrap();
    bis("das Bild ist da", || async { !inhalt().muster.is_empty() }).await;
    let d = inhalt().muster.remove(0);
    let b = d.bild.clone().unwrap();
    assert_eq!((b.titel.as_str(), b.urheber.as_str(), b.lizenz.as_str(), d.schritt, d.daten["teile"][0]["teil"].as_str()), ("Herz_de", "Mia", "CC BY-SA 3.0", 1, Some("Vorhof")), "kein geschütztes und kein falsches Bild");
    assert!(w.lock().unwrap().is_empty(), "nichts davon geht an die Cloud");
    let raus = gesehen.lock().unwrap().join(" ");
    assert!(raus.contains("titles=Herz") && !raus.contains("GEHEIM") && !raus.contains("geschuetzt"), "{raus}");
    assert!(!fragen.lock().unwrap().iter().find(|f| f.contains("Schulthema")).unwrap().contains("GEHEIM"), "aus dem Zettel selbst werden keine Suchwörter");
    let belege: Vec<String> = fragen.lock().unwrap().iter().filter(|f| f.contains("Vergleiche streng")).cloned().collect();
    assert!(!belege.is_empty() && belege.iter().all(|f| f.contains("GEHEIM") && !f.contains("Schnitt durch das Herz")), "belegt wird nur mit dem Lernzettel, das Bild bringt keine neuen Infos: {belege:?}");
    // Wer den Zettel nicht lesen darf, bekommt auch das Bild nicht.
    let pfad = format!("/api/bild/{}", b.id);
    let r = a.roh("GET", &pfad, &admin, Body::empty(), "").await;
    assert_eq!((r.status().as_u16(), r.headers()["content-type"].to_str().unwrap().to_string()), (200, "image/png".to_string()));
    assert_eq!(&to_bytes(r.into_body(), 1000).await.unwrap()[..], PNG);
    a.m.db.tu("UPDATE lernzettel SET freigegeben = 0 WHERE id = ?", [z]).unwrap();
    assert_eq!(a.ruf("GET", &pfad, &kind, json!(null)).await.0, 404);
    assert_eq!(a.ruf("GET", &pfad, "", json!(null)).await.0, 401);
    // Die HTML-Datei bringt das Bild selbst mit.
    let r = a.roh("GET", &format!("/api/zettel/{z}/export"), &admin, Body::empty(), "").await;
    let h = String::from_utf8(to_bytes(r.into_body(), 10_000_000).await.unwrap().to_vec()).unwrap();
    assert!(h.contains("src=\"data:image/png;base64,") && h.contains("Mia") && !h.contains("/api/bild"));
    // Ein neuer Lauf ersetzt das Bild, das alte ist danach auch aus der Datenbank weg.
    ki::beauftrage(&a.m, "bilder", None, k).unwrap();
    bis("das Bild ist ersetzt", || async { inhalt().muster[0].bild.as_ref().unwrap().id != b.id }).await;
    bis("aufgeräumt", || async { a.m.db.zahl("SELECT count(*) FROM bilder", []).unwrap() == 1 }).await;
    // Entfernen geht wie bei Grafiken.
    assert_eq!(a.ruf("DELETE", &format!("/api/kapitel/{k}/muster/0"), &admin, json!(null)).await.0, 204);
    assert!(inhalt().muster.is_empty());
    // Wer die Bilder abwählt, bekommt keine, auch nicht beim Neu-Erstellen und auch nicht mit Infos aus dem Internet.
    a.m.db.tu("UPDATE vorhaben SET angaben = ? WHERE id = ?", rusqlite::params![r#"{"internet":true,"bilder":false}"#, vorhaben]).unwrap();
    assert!(!bilder::erlaubt(&a.m, k).unwrap());
    let auftraege = || a.m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'bilder' AND status IN ('wartet', 'laeuft')", []).unwrap();
    assert_eq!((a.ruf("POST", &format!("/api/zettel/{z}/grafiken"), &admin, json!(null)).await.0, auftraege()), (204, 0));
}

/// Eigene Bilder, angetippte Stellen und das Üben damit.
#[tokio::test]
async fn eigene_bilder_mit_stellen_zum_beschriften() {
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 1, 2, 3];
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    let k = z + 100;
    let hoch = |s: String, wo: String, was: &'static [u8]| { let a = &a; async move { let r = a.roh("POST", &wo, &s, Body::from(was), "image/jpeg").await; (r.status().as_u16(), serde_json::from_slice::<Value>(&to_bytes(r.into_body(), 1000).await.unwrap()).unwrap_or_default()) } };
    let weg = format!("/api/kapitel/{k}/bild?titel=Herz");
    assert_eq!(hoch(kind.clone(), weg.clone(), JPEG).await.0, 403, "nur der Admin");
    assert_eq!(hoch(admin.clone(), weg.clone(), b"<svg onload=x>").await.0, 400);
    assert_eq!(hoch(admin.clone(), format!("/api/kapitel/{k}/bild?titel=%20"), JPEG).await.0, 400, "ohne Namen nicht");
    let (s, bild) = hoch(admin.clone(), weg, JPEG).await;
    assert_eq!(s, 200);
    let muster = || async { a.hole(&admin, &format!("/api/zettel/{z}")).await["kapitel"][0]["inhalt"]["muster"].clone() };
    assert_eq!((&muster().await[0]["titel"], &muster().await[0]["bild"]["herkunft"]), (&json!("Herz"), &json!("eigen")));
    let p = |n: &str, x: i64| json!({"name": n, "x": x, "y": 10});
    let wohin = format!("/api/bild/{bild}/punkte");
    for schlecht in [json!([p("Aorta", 101)]), json!([p("", 5)]), json!([p("Aorta", 5), p("aorta ", 9)]), json!((0..9).map(|i| p(&format!("T{i}"), i)).collect::<Vec<_>>())] { assert_eq!(a.ruf("PUT", &wohin, &admin, schlecht).await.0, 400); }
    assert_eq!(a.ruf("PUT", &wohin, &kind, json!([p("Aorta", 5), p("Vorhof", 50)])).await.0, 403);
    assert_eq!(a.ruf("PUT", &wohin, &admin, json!([p("Aorta", 5), p("Vorhof", 50)])).await.0, 204);

    let ueben = format!("/api/kapitel/{k}/ueben/0");
    assert_eq!(a.ruf("POST", &ueben, &kind, json!(null)).await.0, 404, "nicht freigegeben");
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let (s, r) = a.ruf("POST", &ueben, &kind, json!(null)).await;
    assert_eq!((s, r["fragen"].as_array().unwrap().len()), (200, 1));
    let f = &r["fragen"][0]["aufgabe"];
    assert_eq!((f["form"]["links"].as_array().unwrap().len(), &f["bild"]["punkte"][0]["name"], &f["form"]["richtig"]), (2, &json!(""), &json!([])), "die Lösung steht nicht dabei: {f}");
    assert_eq!(a.roh("GET", &format!("/api/bild/{bild}"), &kind, Body::empty(), "").await.status().as_u16(), 200);
    // Falsch beantwortet kommt es ins Fehlerheft und lässt sich dort üben.
    let rechts = f["form"]["rechts"].as_array().unwrap();
    let (aorta, vorhof) = (rechts.iter().position(|x| x == "Aorta").unwrap(), rechts.iter().position(|x| x == "Vorhof").unwrap());
    let r = a.ruf("POST", &format!("/api/runden/{}/antwort", r["id"]), &kind, json!({"stelle": 0, "antwort": format!("[{vorhof},{aorta}]")})).await.1;
    assert_eq!((&r["fertig"], &r["auswertung"]["prozent"]), (&json!(true), &json!(0)), "{r}");
    let heft = a.hole(&kind, "/api/fehlerheft").await;
    assert!(heft[0]["schluessel"].as_str().unwrap().starts_with(&format!("m{k}-")), "{heft}");
    assert_eq!(a.ruf("POST", "/api/fehlerheft", &kind, json!(null)).await.0, 200);
    // Im normalen Quiz kommen die Aufgaben dazu, die anderen bleiben.
    let r = a.ruf("POST", "/api/runden", &kind, json!({"zettel": [z], "kapitel": [], "anzahl": 10, "stufe": 1})).await.1;
    assert_eq!(r["fragen"].as_array().unwrap().len(), 3, "zwei Fragen und das Bild");

    // Ein neues Bild an derselben Stelle. Das alte bleibt für die frühere Fassung liegen.
    let (_, neu) = hoch(admin.clone(), format!("/api/kapitel/{k}/bild?titel=Herz%20innen&ersetzt={bild}"), JPEG).await;
    let m = muster().await;
    assert_eq!((m.as_array().unwrap().len(), &m[0]["bild"]["id"], &m[0]["bild"]["punkte"]), (1, &neu, &Value::Null));
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM bilder", []).unwrap(), 2);
    assert_eq!(a.hole(&kind, "/api/fehlerheft").await, json!([]), "die Aufgabe gibt es nicht mehr");
    // Ohne KI-Rechner lässt sich nichts suchen, und fremde Vorschläge gibt es nicht.
    assert_eq!(a.ruf("POST", &format!("/api/bild/{neu}/anderes"), &admin, json!(null)).await.0, 400);
    for (art, w) in [("GET", format!("/api/zettel/{z}/bilder")), ("POST", format!("/api/bild/{neu}/anderes")), ("POST", "/api/bildvorschlaege/1".into()), ("DELETE", "/api/bildvorschlaege/1".into())] { assert_eq!(a.ruf(art, &w, &kind, json!(null)).await.0, 403, "{art} {w}"); }
}

/// Gemalt wird nur, wenn es erlaubt ist und es nichts Fertiges gibt. Ein Zweifel genügt, und am Ende entscheidet der Admin.
#[tokio::test]
async fn gemalte_bilder_nur_im_notfall_und_nach_dem_ja_des_admins() {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static ZWEIFEL: AtomicBool = AtomicBool::new(true);
    static WIKI: AtomicBool = AtomicBool::new(true);
    // Bei einer Störung gibt es im Artikel ein Bild, aber es lässt sich nicht laden.
    let netz = anbieter::tests::server(Router::new().fallback(|u: axum::http::Uri| async move {
        if u.path().contains("upload.wikimedia.org") { return StatusCode::SERVICE_UNAVAILABLE.into_response(); }
        let seiten = if WIKI.load(Relaxed) { json!([]) } else { json!([{"title": "Datei:Herz Aufbau.png", "imageinfo": [{"mime": "image/png", "width": 900, "thumburl": "https://upload.wikimedia.org/x.png", "descriptionurl": "https://commons.wikimedia.org/x", "extmetadata": {"LicenseShortName": {"value": "CC0"}}}]}]) };
        Json(json!({"query": {"pages": seiten, "search": []}})).into_response()
    })).await;
    let raus = Gesehen::default();
    let g = raus.clone();
    let wolke = anbieter::tests::server(Router::new().route("/run/{*modell}", post(move |Json(v): Json<Value>| { g.lock().unwrap().push(v["prompt"].as_str().unwrap().into()); async { Json(json!({"result": {"image": "/9j/AAEC"}, "success": true})) } }))).await;
    let (pc, fragen) = falsche_ki(|f| if f.contains("Schulthema") { json!({"dinge": ["Herz"]}) } else if f.contains("Ein Bildgenerator") { json!({"englisch": "human heart", "ansicht": "cross section"}) }
        else if f.contains("Jemand behauptet") { json!({"falsch": false}) } else if f.contains("Was zeigt dieses Bild") { json!({"ding": "menschliches Herz", "schrift": false}) } else if f.contains("Sieh genau hin") { json!({"passt": true, "schrift": "keine", "beschriftungen": []}) }
        else if f.contains("strenge Lehrkraft") { json!({"teile": [{"teil": "Kammer", "zu_sehen": true, "richtig": true}], "fehler": if ZWEIFEL.load(Relaxed) { vec!["Es hat drei Kammern."] } else { vec![] }, "taugt": true}) }
        else if f.contains("hat „Herz“ für die Schule gemalt") || f.contains("suche jeden Widerspruch") { json!({"teile": [{"teil": "Kammer", "zu_sehen": true, "richtig": true}], "fehler": [], "taugt": true}) }
        else { json!({"nummern": []}) }.to_string()).await;
    let a = App::mit(anbieter::tests::ki(Some(anbieter::tests::anbieter(anbieter::Art::Connector, &pc)), Some(anbieter::tests::anbieter(anbieter::Art::Cloud("Cloudflare"), &wolke))), Some(netz));
    let (admin, kind, z, _) = a.klasse().await;
    let k = z + 100;
    a.m.db.tu("UPDATE lernzettel SET freigegeben = 1", []).unwrap();
    a.m.db.tu("UPDATE zettel SET fach = 'Biologie', thema = 'Herz', inhalt = ? WHERE id = ?", rusqlite::params![json!({"ueberblick": "GEHEIM: Das Herz pumpt.", "erklaerschritte": ["Das Herz hat Kammern."]}).to_string(), k]).unwrap();
    tokio::spawn(ki::arbeite(a.m.clone()));
    let lauf = || async {
        let id = ki::beauftrage(&a.m, "bilder", None, k).unwrap();
        bis("fertig", || async { a.m.db.zahl("SELECT count(*) FROM auftraege WHERE id = ? AND status = 'fertig'", [id]).unwrap() == 1 }).await;
    };
    let zahl = |was: &str| a.m.db.zahl(&format!("SELECT count(*) FROM {was}"), []).unwrap();
    lauf().await;
    assert!(raus.lock().unwrap().is_empty(), "ausgeschaltet, bis der Admin es erlaubt");
    assert_eq!(a.hole(&admin, "/api/ki").await["malen"], json!(false));
    assert_eq!(a.ruf("PUT", "/api/ki/malen", &kind, json!(true)).await.0, 403);
    assert_eq!(a.ruf("PUT", "/api/ki/malen", &admin, json!(true)).await.0, 204);
    lauf().await;
    assert_eq!((raus.lock().unwrap().len(), zahl("bilder"), zahl("bildvorschlaege")), (2, 0, 0), "zwei Versuche, ein Zweifel genügt");
    assert!(raus.lock().unwrap().iter().all(|p| p.contains("human heart") && !p.contains("GEHEIM") && !p.contains("Kammer")), "nach draußen geht nur, was zu malen ist");
    ZWEIFEL.store(false, Relaxed);
    lauf().await;
    assert_eq!((raus.lock().unwrap().len(), zahl("bildvorschlaege")), (3, 1));
    assert!(fragen.lock().unwrap().iter().any(|f| f.contains("Jemand behauptet")));
    let v = a.hole(&admin, &format!("/api/zettel/{z}/bilder")).await["vorschlaege"][0].clone();
    let bild = format!("/api/bild/{}", v["darstellung"]["bild"]["id"]);
    assert_eq!((a.ruf("GET", &bild, &kind, json!(null)).await.0, a.ruf("GET", &bild, &admin, json!(null)).await.0), (404, 200), "vorher sieht es nur der Admin");
    assert_eq!(a.hole(&kind, &format!("/api/zettel/{z}")).await["kapitel"][0]["inhalt"]["muster"], json!([]));
    lauf().await;
    assert_eq!(raus.lock().unwrap().len(), 3, "solange eins wartet, kommt kein zweites");
    // Nein heißt nein, auch beim nächsten Lauf.
    let id = &v["id"];
    assert_eq!(a.ruf("DELETE", &format!("/api/bildvorschlaege/{id}"), &admin, json!(null)).await.0, 204);
    lauf().await;
    assert_eq!((raus.lock().unwrap().len(), zahl("bilder")), (3, 0));
    a.m.db.tu("DELETE FROM bild_abgelehnt", []).unwrap();
    lauf().await;
    let v = a.hole(&admin, &format!("/api/zettel/{z}/bilder")).await["vorschlaege"][0].clone();
    assert_eq!(a.ruf("POST", &format!("/api/bildvorschlaege/{}", v["id"]), &admin, json!(null)).await.0, 204);
    let m = a.hole(&kind, &format!("/api/zettel/{z}")).await["kapitel"][0]["inhalt"]["muster"].clone();
    assert_eq!((&m[0]["bild"]["herkunft"], zahl("bildvorschlaege")), (&json!("gemalt"), 0));
    // Ist Wikipedia nur gestört, ist das kein Notfall: Es wird nichts gemalt.
    a.m.db.tu("UPDATE zettel SET inhalt = json_remove(inhalt, '$.muster')", []).unwrap();
    WIKI.store(false, Relaxed);
    lauf().await;
    assert_eq!((raus.lock().unwrap().len(), zahl("bildvorschlaege")), (4, 0), "eine Störung ist kein Notfall");
    WIKI.store(true, Relaxed);
    a.m.db.tu("UPDATE zettel SET inhalt = json_set(inhalt, '$.muster', json(?)) WHERE id = ?", rusqlite::params![m.to_string(), k]).unwrap();
    // „Anderes Bild“ findet nichts: Das alte bleibt, und der Admin erfährt es.
    a.m.db.tu("INSERT INTO ki_protokoll (am, zweck, anbieter, modell, dauer, eingabe, ausgabe, ergebnis) SELECT ?, 'malen', 'Cloudflare', 'x', 1, 0, 0, 'gut' FROM json_each('[1,2,3,4,5,6]')", [db::jetzt()]).unwrap();
    let nr = &m[0]["bild"]["id"];
    assert_eq!(a.ruf("POST", &format!("/api/bild/{nr}/anderes"), &admin, json!(null)).await.0, 204);
    bis("gesucht", || async { a.hole(&admin, &format!("/api/zettel/{z}/bilder")).await["suche"][0]["laeuft"] == json!(false) }).await;
    assert!(a.hole(&admin, &format!("/api/zettel/{z}/bilder")).await["suche"][0]["text"].as_str().unwrap().contains("Das alte bleibt"));
    assert_eq!((raus.lock().unwrap().len(), zahl("bilder")), (4, 1), "die Tagesmenge ist voll");
}

/// Die Sicherung kommt verschlüsselt an, geht nur mit dem Code auf und enthält alles.
#[tokio::test]
async fn sicherung_holen_und_wiederherstellen() {
    let a = App::neu();
    let (admin, kind, ..) = a.klasse().await;
    assert_eq!(a.hole(&admin, "/api/sicherung").await["eingerichtet"], json!(false));
    assert_eq!(a.ruf("POST", "/api/sicherung", &kind, json!(false)).await.0, 403);
    let (_, neu) = a.ruf("POST", "/api/sicherung", &admin, json!(false)).await;
    let wieder = neu["wiederherstellen"].as_str().unwrap().to_string();
    assert_eq!(wieder.len(), 34);
    assert_eq!(a.ruf("POST", "/api/sicherung/verbinden", "", json!({"code": "AAAA-AAAA"})).await.0, 401);
    let (s, t) = a.ruf("POST", "/api/sicherung/verbinden", "", json!({"code": neu["code"]})).await;
    assert_eq!(s, 200);
    assert_eq!(a.ruf("POST", "/api/sicherung/verbinden", "", json!({"code": neu["code"]})).await.0, 401, "der Code gilt einmal");
    let mit = |art: &str, pfad: &str, token: &str, body: Value| { let r = Request::builder().method(art).uri(pfad).header("authorization", format!("Bearer {token}")).header("content-type", "application/json").header("accept-encoding", "gzip").body(Body::from(body.to_string())).unwrap(); wege(a.m.clone()).oneshot(r) };
    let token = t["token"].as_str().unwrap();
    assert_eq!(mit("GET", "/api/sicherung/datei", "falsch", json!(null)).await.unwrap().status().as_u16(), 401);
    assert_eq!(a.ruf("GET", "/api/sicherung/datei", &admin, json!(null)).await.0, 401, "auch der Admin holt sie nur mit dem PC");
    let r = mit("GET", "/api/sicherung/datei", token, json!(null)).await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    let (summe, laenge) = (r.headers()["x-pruefsumme"].to_str().unwrap().to_string(), r.headers()["content-length"].to_str().unwrap().parse::<usize>().unwrap());
    let b = to_bytes(r.into_body(), 50_000_000).await.unwrap();
    assert_eq!((b.len(), sha2::Sha256::digest(&b).iter().map(|b| format!("{b:02x}")).collect::<String>()), (laenge, summe.clone()));
    assert!(!b.windows(6).any(|w| w == b"SQLite") && !b.windows(6).any(|w| w == b"GEHEIM"), "nichts im Klartext");
    assert!(!a.ordner.join("sicherung").exists(), "keine Reste auf dem Server");
    assert_eq!(a.hole(&admin, "/api/sicherung").await["letzte"], Value::Null, "erst wenn der PC es bestätigt");
    assert_eq!(mit("POST", "/api/sicherung/fertig", token, json!("andere")).await.unwrap().status().as_u16(), 400);
    assert_eq!(mit("POST", "/api/sicherung/fertig", token, json!(summe)).await.unwrap().status().as_u16(), 204);
    assert!(a.hole(&admin, "/api/sicherung").await["letzte"].as_i64().unwrap() > 0);

    let (datei, ziel) = (a.ordner.join("x.lomsich"), a.ordner.join("neu.db"));
    std::fs::write(&datei, &b).unwrap();
    assert!(sicherung::oeffne(&datei, &ziel, "AAAA").is_err() && !ziel.exists());
    sicherung::oeffne(&datei, &ziel, &format!("{}\n", wieder.to_lowercase())).unwrap();
    assert!(sicherung::oeffne(&datei, &ziel, &wieder).unwrap_err().contains("gibt es schon"), "überschreibt nichts");
    let d = db::Db::oeffne(&ziel).unwrap();
    assert_eq!((d.zahl("SELECT count(*) FROM nutzer", []).unwrap(), d.zahl("SELECT count(*) FROM probearbeiten WHERE aufgaben LIKE '%GEHEIM%'", []).unwrap()), (2, 1));
    // Ein weiterer PC löst den alten ab, der Code zum Wiederherstellen bleibt.
    let (_, neu) = a.ruf("POST", "/api/sicherung", &admin, json!(false)).await;
    assert_eq!(neu["wiederherstellen"], json!(""));
    a.ruf("POST", "/api/sicherung/verbinden", "", json!({"code": neu["code"]})).await;
    assert_eq!(mit("GET", "/api/sicherung/datei", token, json!(null)).await.unwrap().status().as_u16(), 401);
    assert_eq!(a.ruf("DELETE", "/api/sicherung", &admin, json!(null)).await.0, 204);
    assert_eq!(a.hole(&admin, "/api/sicherung").await["verbunden"], json!(false));
}

/// Erinnert wird nur, wer es will, zur gewählten Zeit, einmal am Tag und nur, wenn etwas zu tun ist. Nach draußen geht kein Wort.
#[tokio::test]
async fn erinnerungen_klopfen_nur_leer_an() {
    let raus = Gesehen::default();
    let g = raus.clone();
    let netz = anbieter::tests::server(Router::new().fallback(move |r: Request| { let g = g.clone(); async move {
        let (weg, ausweis, laenge) = (r.uri().path().to_string(), r.headers()["authorization"].to_str().unwrap().to_string(), r.headers()["content-length"].to_str().unwrap().to_string());
        let leer = to_bytes(r.into_body(), 1000).await.unwrap().is_empty();
        g.lock().unwrap().push(format!("{weg} {laenge} {leer} {ausweis}"));
        if weg.contains("tot") { StatusCode::GONE } else { StatusCode::CREATED }
    } })).await;
    let a = App::mit(anbieter::tests::ki(None, None), Some(netz));
    let (admin, kind, z, _) = a.klasse().await;
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let w = "/api/erinnerungen";
    let s = a.hole(&kind, w).await;
    assert_eq!((s["schluessel"].as_str().unwrap().len(), &s["minute"]), (87, &Value::Null));
    assert_eq!(a.hole(&admin, w).await["schluessel"], s["schluessel"], "bleibt derselbe");
    let an = |adresse: &str, minute: u32| json!({"adresse": adresse, "minute": minute});
    assert_eq!(a.ruf("PUT", w, &kind, an("https://127.0.0.1/x", 1000)).await.0, 400);
    assert_eq!(a.ruf("PUT", w, &kind, an("https://fcm.googleapis.com/fcm/send/kim", 100)).await.0, 400, "nachts nicht");
    assert_eq!(a.ruf("POST", w, &kind, json!(null)).await.0, 400, "noch aus");
    assert_eq!(a.ruf("PUT", w, &kind, an("https://fcm.googleapis.com/fcm/send/kim", 1000)).await.0, 204);
    a.m.db.tu("UPDATE erinnerungen SET zuletzt = ''", []).unwrap();
    let zahl = || raus.lock().unwrap().len();
    erinnerung::schicke_faellige(&a.m, 999).await.unwrap();
    assert_eq!(zahl(), 0, "zu früh");
    erinnerung::schicke_faellige(&a.m, 1000).await.unwrap();
    assert_eq!(zahl(), 0, "nichts zu tun, also Ruhe");
    let pfad = plane(&a, &kind, z).await;
    let morgens = || a.m.db.tu("UPDATE erinnerungen SET zuletzt = ''", []).unwrap();
    morgens();
    erinnerung::schicke_faellige(&a.m, 1000).await.unwrap();
    erinnerung::schicke_faellige(&a.m, 1001).await.unwrap();
    assert_eq!(zahl(), 1, "einmal am Tag");
    let k = raus.lock().unwrap()[0].clone();
    assert!(k.contains("/fcm/send/kim 0 true vapid t=") && !k.contains("Buch") && !k.contains("Kim"), "{k}");
    assert!(a.hole(&kind, "/api/erinnerung").await["text"].as_str().unwrap().starts_with("Heute etwa "), "den Text holt das Gerät selbst");
    morgens();
    erinnerung::schicke_faellige(&a.m, 1200).await.unwrap();
    assert_eq!(zahl(), 1, "viel zu spät kommt sie nicht mehr");
    // Ein Gerät, das es nicht mehr gibt, und eine Abmeldung räumen auf.
    let da = || a.m.db.zahl("SELECT count(*) FROM erinnerungen", []).unwrap();
    a.ruf("PUT", w, &kind, an("https://fcm.googleapis.com/fcm/send/tot", 1000)).await;
    assert_eq!((a.ruf("POST", w, &kind, json!(null)).await.0, da()), (502, 0));
    a.ruf("PUT", w, &kind, an("https://fcm.googleapis.com/fcm/send/kim", 1000)).await;
    assert_eq!((a.ruf("POST", w, &kind, json!(null)).await.0, da()), (204, 1));
    a.ruf("POST", "/api/abmelden", &kind, json!(null)).await;
    assert_eq!(da(), 0);
    let _ = pfad;
}

/// Misst, was ein angefangener Lernpfad an Platz braucht: Er bleibt jetzt 90 statt 10 Tage. Ein großer Zettel soll weit unter 1 MB je Person bleiben.
#[tokio::test]
async fn fortschritt_braucht_wenig_platz() {
    let a = App::neu();
    let (admin, kind, z, _) = a.klasse().await;
    let k = z + 100;
    let satz = "Das ist ein Satz mit ungefähr der Länge, die eine Erklärung im Lernzettel sonst auch hat.";
    let inhalt = json!({"ueberblick": satz, "kernpunkte": vec![satz; 25], "erklaerschritte": vec![satz; 12], "begriffe": (0..15).map(|i| format!("Begriff {i}: {satz}")).collect::<Vec<_>>(),
        "fragen": (0..30).map(|i| json!({"id": i, "stufe": 1 + i % 3, "frage": format!("Frage {i}? {satz}"), "antwort": format!("A{i} {satz}"), "falsch": [format!("B{i} {satz}"), format!("C{i} {satz}"), format!("D{i} {satz}")]})).collect::<Vec<_>>()});
    a.m.db.tu("UPDATE zettel SET inhalt = ? WHERE id = ?", rusqlite::params![inhalt.to_string(), k]).unwrap();
    a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await;
    let pfad = plane(&a, &kind, z).await;
    let groesse = || a.m.db.zahl("SELECT coalesce((SELECT sum(length(stand)) FROM durchgaenge), 0) + coalesce((SELECT sum(length(plan)) FROM pfade), 0) + coalesce((SELECT sum(length(fragen)) FROM runden), 0) + 80 * ((SELECT count(*) FROM karten) + (SELECT count(*) FROM leistungen) + (SELECT count(*) FROM gelesen))", []).unwrap();
    let p = a.hole(&kind, &format!("/api/pfade/{pfad}")).await;
    for e in p["einheiten"].as_array().unwrap() { for s in e["stationen"].as_array().unwrap() { a.ruf("POST", &format!("/api/pfade/{pfad}/durchgang"), &kind, json!({"einheit": s["einheit"], "art": s["art"]})).await; } }
    let eine = a.m.db.zahl("SELECT coalesce(max(length(stand)), 0) FROM durchgaenge", []).unwrap();
    println!("PLATZ: ein offener Durchgang {eine} Byte, alles zusammen {} Byte, Stationen {}", groesse(), p["einheiten"].as_array().unwrap().len());
    assert!(eine > 0 && groesse() < 1_000_000);
}
