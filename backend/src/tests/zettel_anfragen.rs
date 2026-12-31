//! Lernzettel-Anfragen mit Verlauf und Material.

use super::*;

#[tokio::test]
async fn anfragen_sieht_nur_die_person_selbst_und_der_admin() {
    let a = App::neu();
    let (admin, kim, z, _) = a.klasse().await;
    let (alex, ..) = a.mitglied(&admin, "Alex").await;
    let bild = a.material(&kim).await;
    assert_eq!(a.ruf("GET", &format!("/api/anfragen/material/{bild}"), &admin, json!(null)).await.0, 404, "noch nicht abgeschickt");
    assert_eq!(a.ruf("POST", "/api/anfragen", &alex, json!({"titel": "Klau", "fach": "Bio", "beschreibung": "x", "material": [bild]})).await.0, 400, "fremdes Material");
    assert!(a.hole(&alex, "/api/anfragen").await.as_array().unwrap().is_empty(), "nichts Halbes gespeichert");
    let id = a.wuensche(&kim, "Zellatmung", &[bild]).await;
    let w = format!("/api/anfragen/{id}");
    // Alex kommt auf keinem Weg heran, ohne Anmeldung niemand.
    for (art, weg, d) in [("GET", w.clone(), json!(null)), ("POST", format!("{w}/nachricht"), json!({"text": "Hallo"})), ("PUT", format!("{w}/gelesen"), json!(99)), ("GET", format!("/api/anfragen/material/{bild}"), json!(null))] {
        assert_eq!(a.ruf(art, &weg, &alex, d.clone()).await.0, 404, "{weg}");
        assert_eq!(a.ruf(art, &weg, "", d).await.0, 401, "{weg}");
    }
    assert_eq!(a.hole(&alex, "/api/neues").await, json!({"meldungen": 0, "ungelesen": 0, "hinweise": []}));
    // Was der Admin darf, darf auch die Person selbst nicht.
    let angaben = json!({"angaben": {"fach": "Biologie", "klasse": 10, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": false, "seiten": []}, "material": true});
    for (art, weg, d) in [("PUT", "stand", json!("angenommen")), ("PUT", "zettel", json!(z)), ("POST", "erstellen", angaben)] {
        for s in [&kim, &alex] { assert_eq!(a.ruf(art, &format!("{w}/{weg}"), s, d.clone()).await.0, 403, "{weg}"); }
    }
    assert_eq!(a.hole(&kim, &w).await["kurz"]["stand"], json!("neu"));
    for s in [&kim, &admin] {
        assert_eq!(a.hole(s, "/api/anfragen").await.as_array().unwrap().len(), 1);
        assert_eq!(a.hole(s, &w).await["material"], json!([bild]));
        assert_eq!(a.ruf("GET", &format!("/api/anfragen/material/{bild}"), s, json!(null)).await.0, 200);
    }
    assert_eq!((a.hole(&kim, &w).await["kurz"]["nutzer"].clone(), a.hole(&admin, &w).await["kurz"]["nutzer"][1].clone()), (json!(null), json!("Kim")));
    // In der Vorschau des Kontos taucht davon nichts auf.
    let nr = a.ruf("POST", "/api/vorschau", &admin, json!(2)).await.1["nr"].as_str().unwrap().to_string();
    assert_eq!(a.hole(&admin, &format!("/vorschau/{nr}/api/anfragen")).await, json!([]));
    // Mit dem Konto verschwinden Anfrage und Bilder.
    assert_eq!(a.ruf("DELETE", "/api/konten/2", &admin, json!(null)).await.0, 204);
    assert_eq!((a.m.db.zahl("SELECT (SELECT count(*) FROM anfragen) + (SELECT count(*) FROM anfrage_verlauf) + (SELECT count(*) FROM anfrage_material)", []).unwrap(), std::fs::read_dir(a.m.fotos()).unwrap().count()), (0, 0));
}

#[tokio::test]
async fn beide_seiten_erfahren_neues() {
    let a = App::neu();
    let (admin, kim, ..) = a.klasse().await;
    let id = a.wuensche(&kim, "Zellatmung", &[]).await;
    let w = format!("/api/anfragen/{id}");
    let neu = async |s: &str| { let n = a.hole(s, "/api/neues").await; (n["ungelesen"].as_i64().unwrap(), n["hinweise"][0]["text"].as_str().unwrap_or("").to_string()) };
    assert_eq!(neu(&kim).await, (1, "Deine Anfrage „Zellatmung“ ist eingegangen.".into()));
    assert_eq!(neu(&admin).await, (2, "Neue Nachricht von Kim zu „Zellatmung“".into()));
    let letzter = |v: &Value| v["verlauf"].as_array().unwrap().last().unwrap()["id"].clone();
    for s in [&kim, &admin] { let bis = letzter(&a.hole(s, &w).await); assert_eq!(a.ruf("PUT", &format!("{w}/gelesen"), s, bis).await.0, 204); assert_eq!(neu(s).await.0, 0); }
    // Eine Antwort ist für Kim neu, nicht für den Admin selbst.
    assert_eq!(a.ruf("POST", &format!("{w}/nachricht"), &admin, json!({"text": "Bis wann?"})).await.0, 204);
    assert_eq!((neu(&kim).await, neu(&admin).await.0), ((1, "Neue Antwort zu deiner Anfrage „Zellatmung“".into()), 0));
    let k = a.hole(&kim, "/api/anfragen").await[0].clone();
    assert_eq!((&k["letzte"], &k["ungelesen"]), (&json!("Bis wann?"), &json!(1)));
    // Was erst nach dem Lesen kam, bleibt neu, auch wenn die Seite mehr behauptet.
    assert_eq!(a.ruf("PUT", &format!("{w}/gelesen"), &kim, json!(999999)).await.0, 204);
    assert_eq!(a.ruf("PUT", &format!("{w}/stand"), &admin, json!("angenommen")).await.0, 204);
    assert_eq!(a.ruf("PUT", &format!("{w}/stand"), &admin, json!("angenommen")).await.0, 204);
    assert_eq!(neu(&kim).await, (1, "Deine Anfrage „Zellatmung“ wurde angenommen.".into()), "derselbe Stand zählt nur einmal");
    assert_eq!(a.ruf("PUT", &format!("{w}/stand"), &admin, json!("neu")).await.0, 400);
    assert_eq!(a.ruf("PUT", "/api/anfragen/99/stand", &admin, json!("fertig")).await.0, 404);
    assert_eq!(a.ruf("POST", &format!("{w}/nachricht"), &kim, json!({"text": "  "})).await.0, 400);
    assert_eq!(a.ruf("POST", &format!("{w}/nachricht"), &kim, json!({"text": "Bis Freitag"})).await.0, 204);
    assert_eq!(neu(&admin).await.0, 1);
    let arten: Vec<_> = a.hole(&admin, &w).await["verlauf"].as_array().unwrap().iter().map(|e| e["art"].as_str().unwrap().to_string()).collect();
    assert_eq!(arten, ["eingang", "text", "text", "stand", "text"]);
}

#[tokio::test]
async fn von_der_anfrage_zum_freigegebenen_lernzettel() {
    let a = App::neu();
    let (admin, kim, ..) = a.klasse().await;
    let bild = a.material(&kim).await;
    let id = a.wuensche(&kim, "Zellatmung", &[bild]).await;
    // Bilder, die der Admin schickt, gehören nicht zum Material der Person.
    let vom_admin = a.material(&admin).await;
    let w = format!("/api/anfragen/{id}");
    assert_eq!(a.ruf("POST", &format!("{w}/nachricht"), &admin, json!({"text": "", "material": [vom_admin]})).await.0, 204);
    assert_eq!(a.ruf("GET", &format!("/api/anfragen/material/{vom_admin}"), &kim, json!(null)).await.0, 200);
    let angaben = |internet: bool, material: bool| json!({"angaben": {"fach": "Biologie", "klasse": 10, "werk": "", "umfang": "kurz", "themen": ["Zellatmung"], "automatisch": false, "seiten": [], "internet": internet}, "material": material});
    a.ruf("PUT", &format!("{w}/stand"), &admin, json!("abgelehnt")).await;
    assert_eq!(a.ruf("POST", &format!("{w}/erstellen"), &admin, angaben(false, true)).await.0, 400, "abgelehnt");
    a.ruf("PUT", &format!("{w}/stand"), &admin, json!("angenommen")).await;
    // Mit Material wartet auch der Weg über das Internet auf „Alle Fotos sind da“.
    let (s, v) = a.ruf("POST", &format!("{w}/erstellen"), &admin, angaben(true, true)).await;
    assert_eq!(s, 200, "{v}");
    let vorhaben = a.hole(&admin, &format!("/api/vorhaben/{v}")).await;
    assert_eq!((&vorhaben["phase"], vorhaben["seiten"].as_array().unwrap().len(), &vorhaben["anfrage"]), (&json!("hochladen"), 1, &json!([id, "Zellatmung"])));
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'lesen'", []).unwrap(), 1, "abgelesen wie ein Heftfoto");
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM seiten WHERE fremd", []).unwrap(), 1, "gehört Kim und geht nie an Claude");
    let x = a.hole(&admin, &w).await;
    assert_eq!((&x["kurz"]["stand"], &x["vorhaben"], &x["material"]), (&json!("arbeit"), &v, &json!([bild])));
    // Der Lernzettel entsteht. Kim erfährt davon noch nichts, auch nicht den Titel.
    let z = a.zettel("Geheimer Titel", &json!({"ueberblick": "Ü", "erklaerschritte": [], "fragen": []}));
    a.m.db.tu("UPDATE lernzettel SET vorhaben = ? WHERE id = ?", rusqlite::params![v.as_i64(), z]).unwrap();
    assert_eq!(a.hole(&admin, &w).await["entwurf"], json!([z, "Geheimer Titel"]));
    let bei_kim = a.hole(&kim, &w).await;
    assert!(!bei_kim.to_string().contains("Geheim") && bei_kim["vorhaben"].is_null(), "{bei_kim}");
    assert_eq!(a.ruf("PUT", &format!("{w}/zettel"), &admin, json!(9999)).await.0, 404);
    for _ in 0..2 { assert_eq!(a.ruf("PUT", &format!("{w}/zettel"), &admin, json!(z)).await.0, 204); }
    let bei_kim = a.hole(&kim, &w).await;
    assert_eq!((&bei_kim["kurz"]["stand"], &bei_kim["zettel"]), (&json!("fertig"), &json!(null)), "verknüpfen gibt nichts frei");
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z}"), &kim, json!(null)).await.0, 404);
    assert_eq!(a.hole(&kim, "/api/neues").await["hinweise"][0]["text"], json!("Der Lernzettel zu deiner Anfrage „Zellatmung“ ist fertig."));
    // Die Freigabe läuft wie immer, danach erscheinen Link und Benachrichtigung.
    assert_eq!(a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await.0, 204);
    assert_eq!(a.hole(&kim, &w).await["zettel"], json!([z, "Geheimer Titel"]));
    assert_eq!(a.hole(&kim, "/api/neues").await["hinweise"][0]["text"], json!("Der Lernzettel zu „Zellatmung“ ist jetzt für dich freigegeben."));
    // Wird der Zettel gelöscht, bleibt die Anfrage mit ihrem Verlauf.
    assert_eq!(a.ruf("DELETE", &format!("/api/zettel/{z}"), &admin, json!(null)).await.0, 204);
    assert_eq!(a.hole(&kim, &w).await["zettel"], json!(null));
}

#[tokio::test]
async fn anfragen_haben_grenzen_und_material_wird_aufgeraeumt() {
    let a = App::neu();
    let (admin, kim, ..) = a.klasse().await;
    assert_eq!(a.roh("POST", "/api/anfragen/material", &kim, Body::from("kein Bild"), "image/jpeg").await.status(), 400);
    for fehlt in ["titel", "fach", "beschreibung"] {
        let mut x = json!({"titel": "Zellatmung", "fach": "Biologie", "beschreibung": "Alles"});
        x[fehlt] = json!("  ");
        assert_eq!(a.ruf("POST", "/api/anfragen", &kim, x).await.0, 400, "{fehlt}");
    }
    let (liegen, dabei) = (a.material(&kim).await, a.material(&kim).await);
    let id = a.wuensche(&kim, "Thema 1", &[dabei]).await;
    for n in 2..=5 { a.wuensche(&kim, &format!("Thema {n}"), &[]).await; }
    assert_eq!(a.ruf("POST", "/api/anfragen", &kim, json!({"titel": "Thema 6", "fach": "Bio", "beschreibung": "x"})).await.0, 429);
    let datei = |x: i64| a.m.fotos().join(format!("a{x}.jpg")).exists();
    let vorbei = |tage: i64| db::jetzt() - tage * 86400 - 10;
    // Nicht abgeschickt: nach einem Tag weg. Offene Anfragen behalten ihr Material, egal wie alt.
    a.m.db.tu("UPDATE anfrage_material SET am = ?", [vorbei(200)]).unwrap();
    anfragen::aufraeumen(&a.m).unwrap();
    assert_eq!((datei(liegen), datei(dabei)), (false, true));
    a.ruf("PUT", &format!("/api/anfragen/{id}/stand"), &admin, json!("abgelehnt")).await;
    a.m.db.tu("UPDATE anfragen SET geschlossen = ? WHERE id = ?", [vorbei(6), id]).unwrap();
    anfragen::aufraeumen(&a.m).unwrap();
    assert!(datei(dabei));
    a.m.db.tu("UPDATE anfragen SET geschlossen = ? WHERE id = ?", [vorbei(7), id]).unwrap();
    anfragen::aufraeumen(&a.m).unwrap();
    let x = a.hole(&kim, &format!("/api/anfragen/{id}")).await;
    assert_eq!((datei(dabei), &x["material"], &x["material_weg"], x["verlauf"].as_array().unwrap().len()), (false, &json!([]), &json!(true), 3));
}

#[tokio::test]
async fn erledigte_anfragen_verschwinden_von_selbst() {
    let a = App::neu();
    let (admin, kim, z, _) = a.klasse().await;
    let da = |id: i64| a.m.db.zahl("SELECT count(*) FROM anfragen WHERE id = ?", [id]).unwrap() == 1;
    // So tun, als wäre die letzte Änderung so viele Sekunden her.
    let her = |id: i64, s: i64| { a.m.db.tu("UPDATE anfragen SET geschlossen = ?1 WHERE id = ?2 AND geschlossen IS NOT NULL", [db::jetzt() - s, id]).unwrap(); a.m.db.tu("UPDATE anfrage_verlauf SET am = ?1 WHERE anfrage = ?2", [db::jetzt() - s, id]).unwrap(); };
    let raeume = || anfragen::aufraeumen(&a.m).unwrap();
    let (stunde, woche) = (3700, 7 * 86400 + 10);
    async fn stand(a: &App, admin: &str, id: i64, s: &str) { assert_eq!(a.ruf("PUT", &format!("/api/anfragen/{id}/stand"), admin, json!(s)).await.0, 204); }
    async fn gelesen(a: &App, wer: &str, id: i64) { assert_eq!(a.ruf("PUT", &format!("/api/anfragen/{id}/gelesen"), wer, json!(9999)).await.0, 204); }

    // Offen: bleibt, egal wie alt.
    let offen = a.wuensche(&kim, "Offen", &[]).await;
    stand(&a, &admin, offen, "angenommen").await;
    for s in [&kim, &admin] { gelesen(&a, s, offen).await; }
    her(offen, 100 * woche);

    // Fertig und verknüpft, aber noch nicht freigegeben: Die Person wartet noch.
    let bild = a.material(&kim).await;
    let id = a.wuensche(&kim, "Zellatmung", &[bild]).await;
    a.m.db.tu("DELETE FROM link_zettel", []).unwrap();
    assert_eq!(a.ruf("PUT", &format!("/api/anfragen/{id}/zettel"), &admin, json!(z)).await.0, 204);
    for s in [&kim, &admin] { gelesen(&a, s, id).await; }
    her(id, stunde);
    raeume();
    assert!(da(id), "noch nicht freigegeben");
    // Freigegeben, aber noch nicht gelesen.
    assert_eq!(a.ruf("PUT", &format!("/api/zettel/{z}/freigabe"), &admin, json!({"freigegeben": true})).await.0, 204);
    her(id, stunde);
    raeume();
    assert!(da(id), "Kim weiß es noch nicht");
    // Gelesen, aber eben erst.
    gelesen(&a, &kim, id).await;
    her(id, 60);
    raeume();
    assert!(da(id), "erst nach einer Stunde");
    // Eine Nachricht, die der Admin noch nicht kennt, hält die Anfrage fest.
    assert_eq!(a.ruf("POST", &format!("/api/anfragen/{id}/nachricht"), &kim, json!({"text": "Danke, aber Thema 2 fehlt."})).await.0, 204);
    her(id, stunde);
    raeume();
    assert!(da(id), "ungelesene Nachricht");
    gelesen(&a, &admin, id).await;
    raeume();
    assert!(!da(id));
    assert_eq!(a.ruf("GET", &format!("/api/anfragen/{id}"), &kim, json!(null)).await.0, 404);
    assert!(!a.m.fotos().join(format!("a{bild}.jpg")).exists());
    assert_eq!(a.m.db.zahl("SELECT (SELECT count(*) FROM anfrage_material) + (SELECT count(*) FROM anfrage_verlauf WHERE anfrage != ?)", [offen]).unwrap(), 0);
    assert_eq!(a.ruf("GET", &format!("/api/zettel/{z}"), &kim, json!(null)).await.0, 200, "der Lernzettel bleibt");

    // Abgelehnt: sobald die Person es gelesen hat, sonst nach einer Woche.
    let (gesehen, nie) = (a.wuensche(&kim, "Gesehen", &[]).await, a.wuensche(&kim, "Nie gesehen", &[]).await);
    for x in [gesehen, nie] { stand(&a, &admin, x, "abgelehnt").await; gelesen(&a, &admin, x).await; }
    gelesen(&a, &kim, gesehen).await;
    for x in [gesehen, nie] { her(x, stunde); }
    raeume();
    assert_eq!((da(gesehen), da(nie)), (false, true));
    her(nie, woche);
    raeume();
    assert_eq!((da(nie), da(offen)), (false, true));
}
