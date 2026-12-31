//! Aufschriebe sortieren: Die App ordnet Abschnitte Themen zu, ohne nachzufragen, und sagt, was übrig bleibt.
use super::*;

const SEITEN: [&str; 3] = [
    "# Calvin-Zyklus\nHEFT aus CO2 wird im Stroma Zucker gebaut\n\n# Glykolyse\nHEFT Glucose wird in Pyruvat zerlegt",
    "# Lichtreaktion\nHEFT Wasser wird an der Membran gespalten\n\nHA: Seite 45",
    "# Regeln im Labor\nHEFT Schutzbrille tragen",
];

/// Versteht die Seiten oben. Ohne Liste nennt sie dasselbe Thema mit zwei Namen.
fn sortiert(f: &str) -> String {
    let hat = |s: &str| f.contains(s);
    let teil = |n: Value, worum: &str, wort: &str, stoff: bool| json!({"stuecke": n, "worum": worum, "woerter": [wort], "stoff": stoff});
    if hat("Unten steht eine Heftseite") {
        return json!({"abschnitte": if hat("Glykolyse") { vec![teil(json!([1]), "Zucker aus CO2", "Calvin-Zyklus", true), teil(json!([2]), "Abbau von Glucose", "Kim Glykolyse", true)] }
            else if hat("Lichtreaktion") { assert!(!hat("Seite 45"), "Hausaufgaben sieht die KI gar nicht"); vec![teil(json!([1]), "Wasserspaltung", "Fotolyse", true)] } else { vec![teil(json!([1]), "Schutzbrille im Labor", "Laborregel", false)] }}).to_string();
    }
    if hat("Ordne Abschnitte aus einem Schulheft") {
        assert!(hat("1. Fotosynthese\\n2. Immunsystem\\n\\n"), "doppelt Eingetipptes fällt weg: {f}");
        return json!({"zuordnung": [{"abschnitt": "1", "thema": 1}, {"abschnitt": 2, "thema": 0}, {"abschnitt": 3, "thema": 1}]}).to_string();
    }
    // „Energiegewinnungsprozess“ kennt das Lexikon nicht: Dann fragt die App noch einmal, nur zu diesem Abschnitt.
    if hat("Die Kategorien helfen") { assert!(hat("„Photosynthese“") && hat("1. Glykolyse") && !hat("2. ")); return json!({"abschnitte": [{"nr": 1, "thema": "Zellatmung"}]}).to_string(); }
    if hat("zu welchem größeren Thema") { return json!({"abschnitte": [{"nr": 1, "thema": "Photosynthese"}, {"nr": 2, "thema": "Energiegewinnungsprozess"}, {"nr": 3, "thema": "Fotosynthese"}]}).to_string(); }
    if hat("in welches Kapitel im Schulbuch") { return json!({"themen": [{"nr": 1, "kapitel": "", "teil_von": 0}, {"nr": 2, "kapitel": "", "teil_von": 0}]}).to_string(); }
    schreibt(f)
}

/// Legt die Seiten an und geht bis zur Textkontrolle, die einzige Stelle, an der die App wartet.
async fn bis_zur_kontrolle(a: &App, admin: &str, themen: Value, internet: bool, seiten: &[&str]) -> (i64, Vec<i64>) {
    let nummern: Vec<i64> = seiten.iter().map(|t| a.m.db.neu("INSERT INTO seiten (fach, text, erstellt) VALUES ('Biologie', ?, 1)", [t]).unwrap()).collect();
    let (s, v) = a.ruf("POST", "/api/vorhaben", admin, json!({"fach": "Biologie", "klasse": 11, "werk": "", "umfang": "kurz", "themen": themen, "automatisch": false, "seiten": nummern, "internet": internet, "fotos": true})).await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].as_i64().unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{id}/hochgeladen"), admin, json!(null)).await.0, 204);
    assert_eq!(a.hole(admin, &format!("/api/vorhaben/{id}")).await["phase"], json!("pruefen"), "der Text wird immer kontrolliert");
    assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{id}/geprueft"), admin, json!(null)).await.0, 204);
    (id, nummern)
}

async fn fertig(a: &App, admin: &str, id: i64) -> Value {
    let w = format!("/api/vorhaben/{id}");
    bis("fertig ohne Nachfrage", || async { let v = a.hole(admin, &w).await; assert_ne!(v["phase"], json!("themen"), "fragt nicht nach"); v["phase"] == json!("fertig") }).await;
    a.hole(admin, &w).await
}

/// Was die KI beim Schreiben dieses Themas zu sehen bekam.
fn auftrag(g: &Gesehen, titel: &str) -> String { g.lock().unwrap().iter().find(|f| f.contains("Erstelle einen Lernzettel") && f.contains(&format!("Thema: „{titel}“"))).cloned().unwrap_or_else(|| panic!("„{titel}“ wurde nicht geschrieben")) }

#[tokio::test]
async fn nur_die_themen_der_liste_und_bescheid_ueber_den_rest() {
    let ((ki, g), (netz, n)) = (falsche_ki(sortiert).await, falsches_netz().await);
    let a = App::mit(mit_pc(&ki), Some(netz));
    let (admin, ..) = a.klasse().await;
    tokio::spawn(ki::arbeite(a.m.clone()));
    let (id, s) = bis_zur_kontrolle(&a, &admin, json!(["Fotosynthese", "Immunsystem", "Photosynthese"]), false, &SEITEN).await;
    let v = fertig(&a, &admin, id).await;
    assert_eq!((&v["kapitel"], &v["fehler"]), (&json!(["Fotosynthese"]), &json!([])), "ein leeres Thema ist kein Fehler");
    let t = v["themen"].as_array().unwrap();
    assert_eq!((t.len(), &t[0]["seiten"], &t[1]["titel"], &t[1]["seiten"]), (2, &json!([s[0], s[1]]), &json!("Immunsystem"), &json!([])));
    assert_eq!(v["uebrig"], json!([[1, "Abbau von Glucose"], [3, "Schutzbrille im Labor"]]), "die Hausaufgabe zählt nicht, die Seite wird ja gebraucht");
    let f = auftrag(&g, "Fotosynthese");
    assert!(f.contains("Stroma") && f.contains("gespalten") && !f.contains("Pyruvat") && !f.contains("Schutzbrille") && !f.contains("Eigene Kapitel haben schon"), "nur die passenden Absätze: {f}");
    // Nachgeschlagen werden Fachwörter in einer Anfrage. Sätze, Namen und Hausaufgaben bleiben hier.
    let n = n.lock().unwrap();
    let wiki: Vec<&String> = n.iter().filter(|x| x.contains("wikipedia")).collect();
    assert!(wiki.len() == 1 && wiki[0].contains("Calvin-Zyklus%7CFotolyse") && !n.iter().any(|x| ["HEFT", "Kim", "Laborregel", "Glucose"].iter().any(|w| x.contains(w))), "{n:?}");
    assert!(g.lock().unwrap().iter().any(|f| f.contains("Ordne Abschnitte") && f.contains("Lexikon: Calvin-Zyklus: Teil der Photosynthese.")));
}

#[tokio::test]
async fn ohne_liste_findet_die_app_themen_und_keines_doppelt() {
    let ((ki, g), (netz, _)) = (falsche_ki(sortiert).await, falsches_netz().await);
    let a = App::mit(mit_pc(&ki), Some(netz));
    let (admin, ..) = a.klasse().await;
    tokio::spawn(ki::arbeite(a.m.clone()));
    let (id, s) = bis_zur_kontrolle(&a, &admin, json!([]), false, &SEITEN).await;
    let v = fertig(&a, &admin, id).await;
    assert_eq!((&v["kapitel"], &v["themen"][0]["seiten"], &v["themen"][1]["seiten"]), (&json!(["Photosynthese", "Zellatmung"]), &json!([s[0], s[1]]), &json!([s[0]])));
    assert_eq!(v["uebrig"], json!([[3, "Schutzbrille im Labor"]]));
    let f = auftrag(&g, "Zellatmung");
    assert!(f.contains("Pyruvat") && !f.contains("Stroma") && f.contains("Eigene Kapitel haben schon: „Photosynthese“"), "{f}");
    // Dasselbe Thema in einem anderen Lernzettel stört nicht: Jeder Lernzettel entsteht neu.
    let (id, _) = bis_zur_kontrolle(&a, &admin, json!([]), false, &SEITEN).await;
    assert_eq!(fertig(&a, &admin, id).await["kapitel"], json!(["Photosynthese", "Zellatmung"]));
}

#[tokio::test]
async fn passt_gar_nichts_fragt_die_app_nach() {
    let ((ki, _), (netz, n)) = (falsche_ki(|f| if f.contains("Ordne Abschnitte") { json!({"zuordnung": [{"abschnitt": 1, "thema": 0}]}).to_string() } else { sortiert(f) }).await, falsches_netz().await);
    let a = App::mit(mit_pc(&ki), Some(netz));
    let (admin, ..) = a.klasse().await;
    tokio::spawn(ki::arbeite(a.m.clone()));
    let (id, s) = bis_zur_kontrolle(&a, &admin, json!(["Optik"]), false, &SEITEN[2..]).await;
    let w = format!("/api/vorhaben/{id}");
    bis("wartet auf den Admin", || async { a.hole(&admin, &w).await["phase"] == json!("themen") }).await;
    assert_eq!(a.m.db.zahl("SELECT count(*) FROM auftraege WHERE art = 'zettel'", []).unwrap(), 0);
    assert_eq!(a.ruf("POST", &format!("{w}/themen"), &admin, json!([{"titel": "Optik", "seiten": [s[0]]}])).await.0, 204);
    let v = fertig(&a, &admin, id).await;
    assert_eq!((&v["kapitel"], &v["uebrig"]), (&json!(["Optik"]), &json!([])));
    // Seiten von Mitschülern: Aus ihnen wird nichts nachgeschlagen.
    n.lock().unwrap().clear();
    let (id, s) = (a.m.db.neu("INSERT INTO vorhaben (angaben, phase, themen, erstellt) SELECT angaben, 'pruefen', '[]', 1 FROM vorhaben WHERE id = ?", [id]).unwrap(), a.m.db.neu("INSERT INTO seiten (fach, text, erstellt, fremd) VALUES ('Biologie', ?, 1, 1)", [SEITEN[0]]).unwrap());
    a.m.db.tu("INSERT INTO vorhaben_seiten VALUES (?, ?)", [id, s]).unwrap();
    assert_eq!(a.ruf("POST", &format!("/api/vorhaben/{id}/geprueft"), &admin, json!(null)).await.0, 204);
    bis("fremde Seite sortiert", || async { a.m.db.zahl("SELECT count(*) FROM auftraege WHERE vorhaben = ? AND art = 'zuordnen' AND status != 'fertig'", [id]).unwrap() == 0 }).await;
    assert!(!n.lock().unwrap().iter().any(|x| x.contains("Calvin")), "{n:?}");
}
