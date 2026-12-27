//! SQLite: Schema und kleine Helfer.
use rusqlite::{Connection, Params, Row};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

pub struct Db(Mutex<Connection>);

const SCHEMA: &str = "
CREATE TABLE nutzer (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, passwort TEXT NOT NULL, admin INTEGER NOT NULL DEFAULT 0, seit INTEGER NOT NULL);
CREATE TABLE sitzungen (hash TEXT PRIMARY KEY, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, bis INTEGER NOT NULL);
CREATE TABLE links (id INTEGER PRIMARY KEY, hash TEXT NOT NULL UNIQUE, art TEXT NOT NULL, nutzer INTEGER REFERENCES nutzer ON DELETE CASCADE,
  bis INTEGER NOT NULL, genutzt INTEGER NOT NULL DEFAULT 0, hoechstens INTEGER NOT NULL, gesperrt INTEGER NOT NULL DEFAULT 0);
CREATE TABLE vorhaben (id INTEGER PRIMARY KEY, angaben TEXT NOT NULL, phase TEXT NOT NULL, themen TEXT NOT NULL DEFAULT '[]', erstellt INTEGER NOT NULL);
CREATE TABLE seiten (id INTEGER PRIMARY KEY, fach TEXT NOT NULL, werk TEXT NOT NULL DEFAULT '', text TEXT, fehler TEXT, korrekturen TEXT NOT NULL DEFAULT '[]', ki_vorschlaege TEXT NOT NULL DEFAULT '{}', erstellt INTEGER NOT NULL);
CREATE TABLE vorhaben_seiten (vorhaben INTEGER NOT NULL REFERENCES vorhaben ON DELETE CASCADE, seite INTEGER NOT NULL REFERENCES seiten ON DELETE CASCADE, PRIMARY KEY (vorhaben, seite));
CREATE TABLE auftraege (id INTEGER PRIMARY KEY, art TEXT NOT NULL, vorhaben INTEGER REFERENCES vorhaben ON DELETE CASCADE, ziel INTEGER NOT NULL DEFAULT 0,
  schwer INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL DEFAULT 'wartet', fehler TEXT, ergebnis TEXT, fortschritt TEXT NOT NULL DEFAULT '', erstellt INTEGER NOT NULL);
CREATE INDEX auftraege_status ON auftraege (status);
CREATE TABLE zettel (id INTEGER PRIMARY KEY, vorhaben INTEGER REFERENCES vorhaben ON DELETE SET NULL, thema TEXT NOT NULL, fach TEXT NOT NULL, klasse INTEGER NOT NULL,
  aus_aufschrieben INTEGER NOT NULL, inhalt TEXT NOT NULL, freigegeben INTEGER NOT NULL DEFAULT 0, erstellt INTEGER NOT NULL);
CREATE TABLE probearbeiten (id INTEGER PRIMARY KEY, zettel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, schwer INTEGER NOT NULL, minuten INTEGER NOT NULL, aufgaben TEXT NOT NULL);
CREATE TABLE bearbeitungen (id INTEGER PRIMARY KEY, probearbeit INTEGER NOT NULL REFERENCES probearbeiten ON DELETE CASCADE, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE,
  antworten TEXT NOT NULL, punkte TEXT NOT NULL, abgegeben INTEGER NOT NULL DEFAULT 0, am INTEGER NOT NULL);
CREATE TABLE karten (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, frage INTEGER NOT NULL,
  fach INTEGER NOT NULL, zuletzt TEXT NOT NULL, PRIMARY KEY (nutzer, zettel, frage));
CREATE TABLE quiz (id INTEGER PRIMARY KEY, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE,
  richtig INTEGER NOT NULL, gesamt INTEGER NOT NULL, am INTEGER NOT NULL);
CREATE TABLE pfade (id INTEGER PRIMARY KEY, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, titel TEXT NOT NULL, datum TEXT NOT NULL, ziel INTEGER NOT NULL,
  zettel TEXT NOT NULL, erstellt INTEGER NOT NULL);
CREATE TABLE gelesen (pfad INTEGER NOT NULL REFERENCES pfade ON DELETE CASCADE, zettel INTEGER NOT NULL, schritt INTEGER NOT NULL, PRIMARY KEY (pfad, zettel, schritt));
CREATE TABLE etappen (pfad INTEGER NOT NULL REFERENCES pfade ON DELETE CASCADE, tag TEXT NOT NULL, inhalt TEXT NOT NULL, PRIMARY KEY (pfad, tag));
CREATE TABLE werke (titel TEXT PRIMARY KEY COLLATE NOCASE, namen TEXT NOT NULL);
CREATE TABLE bestaetigt (wort TEXT PRIMARY KEY);
";

/// Fassung 2: Kapitel gehören zu einem Lernzettel, Links geben einzelne Lernzettel frei, dazu der Chat.
const FASSUNG_2: &str = "
CREATE TABLE lernzettel (id INTEGER PRIMARY KEY, vorhaben INTEGER UNIQUE REFERENCES vorhaben ON DELETE SET NULL, titel TEXT NOT NULL, fach TEXT NOT NULL, klasse INTEGER NOT NULL,
  freigegeben INTEGER NOT NULL DEFAULT 0, erstellt INTEGER NOT NULL);
ALTER TABLE zettel ADD COLUMN ganz INTEGER REFERENCES lernzettel ON DELETE CASCADE;
CREATE INDEX zettel_ganz ON zettel (ganz);
CREATE TABLE link_zettel (link INTEGER NOT NULL REFERENCES links ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE, PRIMARY KEY (link, zettel));
CREATE TABLE link_nutzer (link INTEGER NOT NULL REFERENCES links ON DELETE CASCADE, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, PRIMARY KEY (link, nutzer));
CREATE TABLE chats (id INTEGER PRIMARY KEY, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER REFERENCES lernzettel ON DELETE SET NULL, titel TEXT NOT NULL DEFAULT '', am INTEGER NOT NULL);
CREATE TABLE nachrichten (id INTEGER PRIMARY KEY, chat INTEGER NOT NULL REFERENCES chats ON DELETE CASCADE, von_ki INTEGER NOT NULL, text TEXT NOT NULL, stand TEXT NOT NULL DEFAULT 'fertig', am INTEGER NOT NULL);
CREATE INDEX nachrichten_chat ON nachrichten (chat);
CREATE TABLE chat_bilder (id INTEGER PRIMARY KEY, chat INTEGER NOT NULL REFERENCES chats ON DELETE CASCADE, nachricht INTEGER REFERENCES nachrichten ON DELETE CASCADE, am INTEGER NOT NULL);
";

/// Ordnet vorhandene Kapitel ihren Lernzetteln zu und hängt Probearbeiten und Quiz daran.
fn auf_fassung_2(c: &mut Connection) -> rusqlite::Result<()> {
    // Tabellen neu anlegen geht nur ohne Prüfung der Verweise; danach wird nachgeprüft.
    c.execute_batch("PRAGMA foreign_keys=OFF;")?;
    let t = c.transaction()?;
    t.execute_batch(FASSUNG_2)?;
    type Kapitel = (i64, Option<i64>, String, String, i64, bool, i64, String);
    let kapitel: Vec<Kapitel> = t.prepare("SELECT z.id, z.vorhaben, z.thema, z.fach, z.klasse, z.freigegeben, z.erstellt, coalesce(json_extract(v.angaben, '$.werk'), '') FROM zettel z LEFT JOIN vorhaben v ON v.id = z.vorhaben ORDER BY z.id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut fertig = std::collections::HashMap::new();
    for (id, vorhaben, thema, fach, klasse, frei, erstellt, werk) in &kapitel {
        let ganz = match vorhaben.and_then(|v| fertig.get(&v).copied()) {
            Some(g) => g,
            None => {
                let titel = if werk.is_empty() { thema } else { werk };
                t.execute("INSERT INTO lernzettel (vorhaben, titel, fach, klasse, freigegeben, erstellt) VALUES (?, ?, ?, ?, ?, ?)", rusqlite::params![vorhaben, titel, fach, klasse, frei, erstellt])?;
                let g = t.last_insert_rowid();
                if let Some(v) = vorhaben { fertig.insert(*v, g); }
                g
            }
        };
        // Ein einziges nicht freigegebenes Kapitel hält den ganzen Zettel privat.
        t.execute("UPDATE lernzettel SET freigegeben = min(freigegeben, ?) WHERE id = ?", rusqlite::params![frei, ganz])?;
        t.execute("UPDATE zettel SET ganz = ? WHERE id = ?", [ganz, *id])?;
        t.execute("INSERT INTO auftraege (art, ziel, erstellt) VALUES ('bebildern', ?, ?)", [*id, jetzt()])?;
    }
    t.execute_batch("
        CREATE TABLE neu_probe (id INTEGER PRIMARY KEY, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE, titel TEXT NOT NULL, schwer INTEGER NOT NULL, minuten INTEGER NOT NULL, aufgaben TEXT NOT NULL);
        INSERT INTO neu_probe SELECT p.id, z.ganz, z.thema, p.schwer, p.minuten, p.aufgaben FROM probearbeiten p JOIN zettel z ON z.id = p.zettel;
        DROP TABLE probearbeiten; ALTER TABLE neu_probe RENAME TO probearbeiten;
        CREATE TABLE neu_quiz (id INTEGER PRIMARY KEY, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE,
          richtig INTEGER NOT NULL, gesamt INTEGER NOT NULL, am INTEGER NOT NULL);
        INSERT INTO neu_quiz SELECT q.id, q.nutzer, z.ganz, q.richtig, q.gesamt, q.am FROM quiz q JOIN zettel z ON z.id = q.zettel;
        DROP TABLE quiz; ALTER TABLE neu_quiz RENAME TO quiz;
        UPDATE auftraege SET ziel = (SELECT ganz FROM zettel WHERE id = ziel) WHERE art = 'probearbeit' AND ziel IN (SELECT id FROM zettel);
        DELETE FROM etappen;
        PRAGMA user_version=2;")?;
    let kaputt: i64 = t.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
    if kaputt > 0 { return Err(rusqlite::Error::InvalidQuery); }
    t.commit()?;
    c.execute_batch("PRAGMA foreign_keys=ON;")
}

const FASSUNG: i64 = 19;

/// Fassung 3: Eine Probearbeit umfasst alle Themen und Stufen, im Lernpfad auch über mehrere Zettel. Grafiken im Chat, Sterne, Rückmeldung der KI.
/// Ältere Arbeiten bleiben für alle, die sie schon bearbeitet haben.
const FASSUNG_3: &str = "BEGIN;
ALTER TABLE probearbeiten ADD COLUMN gesamt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE probearbeiten ADD COLUMN pfad INTEGER REFERENCES pfade ON DELETE CASCADE;
ALTER TABLE nachrichten ADD COLUMN grafik TEXT;
ALTER TABLE gelesen ADD COLUMN sterne INTEGER NOT NULL DEFAULT 1;
ALTER TABLE bearbeitungen ADD COLUMN feedback TEXT;
DELETE FROM etappen;
DELETE FROM auftraege WHERE art = 'probearbeit' AND status != 'fertig';
INSERT INTO auftraege (art, ziel, erstellt) SELECT 'probearbeit', id, unixepoch() FROM lernzettel;
PRAGMA user_version=3; COMMIT;";

/// Fassung 4: Zugangsanfragen, Gruppen mit einzelnen Freigaben, ältere Fassungen von Kapiteln, Recherche als eigener Schritt, Protokoll der KI.
/// `freigaben`: Ohne `probe` gilt sie für den Lernzettel (`art` lesen oder quiz), mit `probe` für genau diese Arbeit. Zurückgenommene bleiben mit Zeitpunkt stehen.
/// `ab`: Vorher nicht noch einmal versuchen. `quellen`: Aus welchen Arbeiten die eines Lernpfads zusammengesetzt ist.
const FASSUNG_4: &str = "BEGIN;
ALTER TABLE nutzer ADD COLUMN status TEXT NOT NULL DEFAULT 'aktiv';
ALTER TABLE nutzer ADD COLUMN email TEXT;
ALTER TABLE nutzer ADD COLUMN nachricht TEXT NOT NULL DEFAULT '';
ALTER TABLE nutzer ADD COLUMN profil TEXT NOT NULL DEFAULT '{}';
CREATE UNIQUE INDEX nutzer_email ON nutzer (email COLLATE NOCASE) WHERE email IS NOT NULL;
CREATE TABLE gruppen (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, erstellt INTEGER NOT NULL);
CREATE TABLE gruppen_nutzer (gruppe INTEGER NOT NULL REFERENCES gruppen ON DELETE CASCADE, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, PRIMARY KEY (gruppe, nutzer));
CREATE INDEX gruppen_nutzer_nutzer ON gruppen_nutzer (nutzer);
CREATE TABLE freigaben (id INTEGER PRIMARY KEY, gruppe INTEGER NOT NULL REFERENCES gruppen ON DELETE CASCADE, art TEXT NOT NULL, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE,
  probe INTEGER REFERENCES probearbeiten ON DELETE CASCADE, erstellt INTEGER NOT NULL, zurueck INTEGER);
CREATE UNIQUE INDEX freigaben_aktiv ON freigaben (gruppe, art, zettel, coalesce(probe, 0)) WHERE zurueck IS NULL;
CREATE INDEX freigaben_zettel ON freigaben (zettel) WHERE zurueck IS NULL;
CREATE TABLE versionen (id INTEGER PRIMARY KEY, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, thema TEXT NOT NULL, inhalt TEXT NOT NULL, am INTEGER NOT NULL);
CREATE INDEX versionen_kapitel ON versionen (kapitel);
CREATE TABLE recherchen (vorhaben INTEGER NOT NULL REFERENCES vorhaben ON DELETE CASCADE, thema INTEGER NOT NULL, inhalt TEXT NOT NULL, PRIMARY KEY (vorhaben, thema));
CREATE TABLE abrufe (schluessel TEXT PRIMARY KEY, inhalt TEXT NOT NULL, am INTEGER NOT NULL);
CREATE TABLE hilfen (kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, frage INTEGER NOT NULL, inhalt TEXT NOT NULL, PRIMARY KEY (kapitel, frage));
CREATE TABLE ki_protokoll (id INTEGER PRIMARY KEY, am INTEGER NOT NULL, zweck TEXT NOT NULL, anbieter TEXT NOT NULL, modell TEXT NOT NULL, dauer INTEGER NOT NULL, eingabe INTEGER NOT NULL, ausgabe INTEGER NOT NULL, ergebnis TEXT NOT NULL);
CREATE INDEX ki_protokoll_am ON ki_protokoll (am);
ALTER TABLE chats ADD COLUMN probe INTEGER REFERENCES bearbeitungen ON DELETE SET NULL;
ALTER TABLE probearbeiten ADD COLUMN quellen TEXT NOT NULL DEFAULT '[]';
ALTER TABLE nachrichten ADD COLUMN ab INTEGER NOT NULL DEFAULT 0;
ALTER TABLE auftraege ADD COLUMN ab INTEGER NOT NULL DEFAULT 0;
INSERT INTO auftraege (art, ziel, erstellt) SELECT 'hilfen', id, erstellt FROM zettel WHERE json_array_length(inhalt, '$.fragen') > 0;
PRAGMA user_version=4; COMMIT;";

/// Fassung 5: Antworten, die nicht der Server gibt. `herkunft`: leer (Server), eingefuegt (aus einer anderen App) oder geraet (KI im Browser).
const FASSUNG_5: &str = "BEGIN;
ALTER TABLE nachrichten ADD COLUMN herkunft TEXT NOT NULL DEFAULT '';
PRAGMA user_version=5; COMMIT;";

/// Fassung 6: Gespräche lassen sich oben anpinnen.
const FASSUNG_6: &str = "BEGIN;
ALTER TABLE chats ADD COLUMN oben INTEGER NOT NULL DEFAULT 0;
PRAGMA user_version=6; COMMIT;";

/// Fassung 7: Zu jedem Lernzettel gehört je Person ein eigener Lernpfad (`auto`). `lernstoff` merkt sich, wann sie zuletzt damit gelernt hat und ob alles weggeräumt ist.
/// Vorhandene Pfade zu genau einem Lernzettel werden dessen Pfad, bei mehreren der neueste. Alle Fristen beginnen mit dem Umbau.
/// `abschriften`: Fotos ausgefüllter Probearbeiten; Nummern werden nie wieder vergeben, damit kein Text bei einer anderen Arbeit landet.
const FASSUNG_7: &str = "BEGIN;
ALTER TABLE pfade ADD COLUMN auto INTEGER REFERENCES lernzettel ON DELETE CASCADE;
ALTER TABLE pfade ADD COLUMN termin INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pfade ADD COLUMN benutzt INTEGER NOT NULL DEFAULT 0;
UPDATE pfade SET benutzt = unixepoch(), auto = (SELECT CASE WHEN count(DISTINCT k.ganz) = 1 THEN min(k.ganz) END FROM json_each(pfade.zettel) j JOIN zettel k ON k.id = j.value);
UPDATE pfade SET auto = NULL WHERE EXISTS (SELECT 1 FROM pfade p WHERE p.nutzer = pfade.nutzer AND p.auto = pfade.auto AND p.id > pfade.id);
CREATE UNIQUE INDEX pfade_auto ON pfade (nutzer, auto) WHERE auto IS NOT NULL;
CREATE TABLE lernstoff (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE, benutzt INTEGER NOT NULL, weg INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (nutzer, zettel));
INSERT INTO lernstoff (nutzer, zettel, benutzt) SELECT k.nutzer, z.ganz, unixepoch() FROM karten k JOIN zettel z ON z.id = k.zettel WHERE z.ganz IS NOT NULL UNION SELECT nutzer, zettel, unixepoch() FROM quiz UNION SELECT nutzer, auto, unixepoch() FROM pfade WHERE auto IS NOT NULL;
CREATE TABLE abschriften (id INTEGER PRIMARY KEY AUTOINCREMENT, bearbeitung INTEGER NOT NULL REFERENCES bearbeitungen ON DELETE CASCADE, text TEXT, fehler TEXT, am INTEGER NOT NULL);
CREATE INDEX abschriften_bearbeitung ON abschriften (bearbeitung);
PRAGMA user_version=7; COMMIT;";

/// Fassung 8: Aussehen der App für Mitschüler, eine einzige Zeile.
const FASSUNG_8: &str = "BEGIN;
CREATE TABLE gestaltung (id INTEGER PRIMARY KEY CHECK (id = 1), inhalt TEXT NOT NULL, am INTEGER NOT NULL);
PRAGMA user_version=8; COMMIT;";

/// Fassung 9: Freigaben merken sich ihre Empfänger. Geltende bekommen die Mitglieder, die die Gruppe gerade hat; niemand verliert oder gewinnt dabei Zugriff.
/// `art` alles: der ganze Lernzettel für ausgewählte Personen, höchstens einmal je Zettel. `ziel` ist der Name der Gruppe bei der Freigabe, falls es sie nicht mehr gibt.
const FASSUNG_9: &str = "BEGIN;
CREATE TABLE neu_freigaben (id INTEGER PRIMARY KEY, gruppe INTEGER REFERENCES gruppen ON DELETE SET NULL, ziel TEXT NOT NULL, art TEXT NOT NULL, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE,
  probe INTEGER REFERENCES probearbeiten ON DELETE CASCADE, erstellt INTEGER NOT NULL, bearbeitet INTEGER, zurueck INTEGER);
INSERT INTO neu_freigaben (id, gruppe, ziel, art, zettel, probe, erstellt, zurueck) SELECT f.id, f.gruppe, g.name, f.art, f.zettel, f.probe, f.erstellt, f.zurueck FROM freigaben f JOIN gruppen g ON g.id = f.gruppe;
DROP TABLE freigaben;
ALTER TABLE neu_freigaben RENAME TO freigaben;
CREATE UNIQUE INDEX freigaben_aktiv ON freigaben (coalesce(gruppe, -id), art, zettel, coalesce(probe, 0)) WHERE zurueck IS NULL;
CREATE UNIQUE INDEX freigaben_ganz ON freigaben (zettel) WHERE zurueck IS NULL AND art = 'alles';
CREATE INDEX freigaben_zettel ON freigaben (zettel) WHERE zurueck IS NULL;
CREATE TABLE freigabe_nutzer (freigabe INTEGER NOT NULL REFERENCES freigaben ON DELETE CASCADE, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, einzeln INTEGER NOT NULL, seit INTEGER NOT NULL, PRIMARY KEY (freigabe, nutzer));
CREATE INDEX freigabe_nutzer_nutzer ON freigabe_nutzer (nutzer);
CREATE TABLE freigabe_herkunft (freigabe INTEGER NOT NULL, nutzer INTEGER NOT NULL, gruppe INTEGER REFERENCES gruppen ON DELETE SET NULL, name TEXT NOT NULL, PRIMARY KEY (freigabe, nutzer, name),
  FOREIGN KEY (freigabe, nutzer) REFERENCES freigabe_nutzer ON DELETE CASCADE);
INSERT INTO freigabe_nutzer SELECT f.id, x.nutzer, 0, f.erstellt FROM freigaben f JOIN gruppen_nutzer x ON x.gruppe = f.gruppe WHERE f.zurueck IS NULL;
INSERT INTO freigabe_herkunft SELECT f.id, x.nutzer, f.gruppe, f.ziel FROM freigaben f JOIN gruppen_nutzer x ON x.gruppe = f.gruppe WHERE f.zurueck IS NULL;
PRAGMA user_version=9; COMMIT;";

/// Fassung 10: Wann eine Person einen Lernzettel zuletzt neu bekommen und damit bei null angefangen hat.
const FASSUNG_10: &str = "BEGIN;
CREATE TABLE neustart (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE, am INTEGER NOT NULL, PRIMARY KEY (nutzer, zettel));
PRAGMA user_version=10; COMMIT;";

/// Fassung 11: Lernzettel-Anfragen mit Verlauf und Material. `vorhaben`: das daraus begonnene Erstellen, `zettel`: der fertige Lernzettel, `geschlossen`: seit wann fertig oder abgelehnt.
/// `gelesen_…`: letzter gelesener Eintrag im Verlauf. Material ohne `anfrage` ist noch nicht abgeschickt, bei `weg` ist die Datei gelöscht. Nummern werden nie wieder vergeben.
const FASSUNG_11: &str = "BEGIN;
CREATE TABLE anfragen (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, titel TEXT NOT NULL, fach TEXT NOT NULL, klasse TEXT NOT NULL, beschreibung TEXT NOT NULL, stand TEXT NOT NULL,
  vorhaben INTEGER REFERENCES vorhaben ON DELETE SET NULL, zettel INTEGER REFERENCES lernzettel ON DELETE SET NULL, gelesen_nutzer INTEGER NOT NULL DEFAULT 0, gelesen_admin INTEGER NOT NULL DEFAULT 0, am INTEGER NOT NULL, geschlossen INTEGER);
CREATE INDEX anfragen_nutzer ON anfragen (nutzer);
CREATE TABLE anfrage_verlauf (id INTEGER PRIMARY KEY AUTOINCREMENT, anfrage INTEGER NOT NULL REFERENCES anfragen ON DELETE CASCADE, von_admin INTEGER NOT NULL, art TEXT NOT NULL, stand TEXT, text TEXT NOT NULL, am INTEGER NOT NULL);
CREATE INDEX anfrage_verlauf_anfrage ON anfrage_verlauf (anfrage);
CREATE TABLE anfrage_material (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, anfrage INTEGER REFERENCES anfragen ON DELETE CASCADE, eintrag INTEGER REFERENCES anfrage_verlauf ON DELETE CASCADE,
  am INTEGER NOT NULL, weg INTEGER NOT NULL DEFAULT 0);
CREATE INDEX anfrage_material_anfrage ON anfrage_material (anfrage);
PRAGMA user_version=11; COMMIT;";

/// Fassung 12: Lernpfade aus Lerneinheiten. `plan`: die Einheiten mit ihren Schritten, leer heißt neu berechnen. `wuensche`: Themen, zu denen noch ein Lernzettel fehlt.
/// Geschaffte Schritte bleiben in `gelesen`; daraus entstehen bei älteren Pfaden die geschafften Einheiten. In `etappen` steht nur noch, was an einem Tag zu wiederholen ist.
const FASSUNG_12: &str = "BEGIN;
ALTER TABLE pfade ADD COLUMN plan TEXT NOT NULL DEFAULT '[]';
ALTER TABLE pfade ADD COLUMN minuten INTEGER NOT NULL DEFAULT 20;
ALTER TABLE pfade ADD COLUMN wuensche TEXT NOT NULL DEFAULT '[]';
CREATE TABLE stationen (pfad INTEGER NOT NULL REFERENCES pfade ON DELETE CASCADE, einheit INTEGER NOT NULL, art TEXT NOT NULL, sterne INTEGER NOT NULL, am TEXT NOT NULL, PRIMARY KEY (pfad, einheit, art));
DELETE FROM etappen;
PRAGMA user_version=12; COMMIT;";

/// Fassung 13: Lernpfade entstehen nur noch, wenn jemand sie selbst plant. Von selbst angelegte, die niemand angefangen oder eingestellt hat, verschwinden,
/// ebenso der Merker „benutzt“ zu Lernzetteln, mit denen noch nicht gelernt wurde.
const FASSUNG_13: &str = "BEGIN;
DELETE FROM pfade WHERE auto IS NOT NULL AND NOT termin AND ziel = 2 AND minuten = 20 AND titel = (SELECT titel FROM lernzettel WHERE id = pfade.auto)
  AND NOT EXISTS (SELECT 1 FROM gelesen WHERE pfad = pfade.id) AND NOT EXISTS (SELECT 1 FROM stationen WHERE pfad = pfade.id);
DELETE FROM lernstoff WHERE NOT weg AND NOT EXISTS (SELECT 1 FROM karten k JOIN zettel z ON z.id = k.zettel WHERE k.nutzer = lernstoff.nutzer AND z.ganz = lernstoff.zettel)
  AND NOT EXISTS (SELECT 1 FROM quiz q WHERE q.nutzer = lernstoff.nutzer AND q.zettel = lernstoff.zettel)
  AND NOT EXISTS (SELECT 1 FROM pfade p, json_each(p.zettel) j JOIN zettel z ON z.id = j.value WHERE p.nutzer = lernstoff.nutzer AND z.ganz = lernstoff.zettel);
DELETE FROM auftraege WHERE art = 'themen';
PRAGMA user_version=13; COMMIT;";

/// Fassung 14: Quiz mit vielen Aufgabenarten, Probearbeiten auch für eine Person allein, gemeinsamer Lernstand.
/// `quizfragen`: Vorrat je Kapitel. `runden`: ein Quiz mit seinen Fragen, Antworten und Punkten. `leistungen`: jede ausgewertete Antwort, `frage` sagt welche, `herkunft` das Quiz oder die Bearbeitung.
/// `arbeitswuensche`: bestellte Probearbeiten, bis die KI sie geschrieben hat. Gehört eine Arbeit einer Person (`nutzer`), stehen in `mit` alle ihre Lernzettel.
/// `beginn` und `bis` gehören zum Prüfungsmodus; ohne `bis` gibt es keine Zeitgrenze.
const FASSUNG_14: &str = "BEGIN;
CREATE TABLE quizfragen (id INTEGER PRIMARY KEY AUTOINCREMENT, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, stufe INTEGER NOT NULL, aufgabe TEXT NOT NULL, am INTEGER NOT NULL);
CREATE INDEX quizfragen_kapitel ON quizfragen (kapitel);
CREATE TABLE runden (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, titel TEXT NOT NULL, zettel TEXT NOT NULL, kapitel TEXT NOT NULL, stufe INTEGER NOT NULL, anzahl INTEGER NOT NULL,
  fragen TEXT NOT NULL, fertig INTEGER NOT NULL DEFAULT 0, am INTEGER NOT NULL);
CREATE INDEX runden_nutzer ON runden (nutzer);
CREATE TABLE leistungen (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, frage TEXT NOT NULL, art TEXT NOT NULL, stufe INTEGER NOT NULL,
  anteil REAL NOT NULL, quelle TEXT NOT NULL, herkunft INTEGER NOT NULL, am INTEGER NOT NULL);
CREATE INDEX leistungen_nutzer ON leistungen (nutzer, kapitel);
CREATE TABLE arbeitswuensche (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, titel TEXT NOT NULL, zettel TEXT NOT NULL, stufe INTEGER NOT NULL, minuten INTEGER NOT NULL, teilen INTEGER NOT NULL DEFAULT 0, am INTEGER NOT NULL);
ALTER TABLE probearbeiten ADD COLUMN nutzer INTEGER REFERENCES nutzer ON DELETE CASCADE;
ALTER TABLE probearbeiten ADD COLUMN mit TEXT NOT NULL DEFAULT '[]';
ALTER TABLE probearbeiten ADD COLUMN stufe INTEGER NOT NULL DEFAULT 0;
ALTER TABLE bearbeitungen ADD COLUMN beginn INTEGER;
ALTER TABLE bearbeitungen ADD COLUMN bis INTEGER;
ALTER TABLE bearbeitungen ADD COLUMN dauer INTEGER;
ALTER TABLE bearbeitungen ADD COLUMN markiert TEXT NOT NULL DEFAULT '[]';
INSERT INTO auftraege (art, vorhaben, ziel, erstellt) SELECT 'quizfragen', NULL, id, unixepoch() FROM zettel ORDER BY id;
PRAGMA user_version=14; COMMIT;";

/// Fassung 15: Eine Einheit im Lernpfad ist ein Durchgang. `durchgaenge`: angefangene mit allen Aufgaben und Antworten; `marke` sagt, zu welchem Stand des Lernzettels sie gehören.
/// In `stationen` stehen von früher noch „lesen“, „karten“, „quiz“ und „wiederholen“. Sie zeigen, welche Einheiten begonnen sind.
const FASSUNG_16: &str = "BEGIN;
CREATE TABLE zweifaktor (nutzer INTEGER PRIMARY KEY REFERENCES nutzer ON DELETE CASCADE, geheim BLOB NOT NULL, aktiv INTEGER NOT NULL DEFAULT 0, zuletzt INTEGER NOT NULL DEFAULT 0);
CREATE TABLE ersatzcodes (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, hash TEXT NOT NULL, PRIMARY KEY (nutzer, hash));
CREATE TABLE einstellungen (name TEXT PRIMARY KEY, wert TEXT NOT NULL);
-- Seiten, die Mitschüler mit einer Anfrage geschickt haben. Sie gehen nie an Claude.
ALTER TABLE seiten ADD COLUMN fremd INTEGER NOT NULL DEFAULT 0;
UPDATE seiten SET fremd = 1 WHERE id IN (SELECT v.seite FROM vorhaben_seiten v JOIN anfragen a ON a.vorhaben = v.vorhaben JOIN anfrage_material x ON x.anfrage = a.id AND x.nutzer = a.nutzer);
PRAGMA user_version=16; COMMIT;";
const FASSUNG_17: &str = "BEGIN;
-- Gemeldete Aufgaben. Wer gemeldet hat, dient nur dazu, dass jede Person einmal zählt.
CREATE TABLE meldungen (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE, schluessel TEXT NOT NULL, aufgabe TEXT NOT NULL,
  grund INTEGER NOT NULL, text TEXT NOT NULL, am INTEGER NOT NULL, UNIQUE (nutzer, schluessel));
CREATE TABLE termine (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, fach TEXT NOT NULL, titel TEXT NOT NULL, datum TEXT NOT NULL, pfad INTEGER UNIQUE REFERENCES pfade ON DELETE SET NULL,
  note TEXT NOT NULL DEFAULT '', dran TEXT NOT NULL DEFAULT '', probe TEXT, am INTEGER NOT NULL);
CREATE INDEX termine_nutzer ON termine (nutzer, datum);
INSERT INTO termine (nutzer, fach, titel, datum, pfad, am) SELECT nutzer, coalesce((SELECT k.fach FROM json_each(pfade.zettel) j JOIN zettel k ON k.id = j.value ORDER BY j.key LIMIT 1), ''), titel, datum, id, unixepoch() FROM pfade WHERE termin;
CREATE TABLE vokabellisten (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, titel TEXT NOT NULL, fach TEXT NOT NULL, vokabeln TEXT NOT NULL, am INTEGER NOT NULL);
CREATE INDEX vokabellisten_nutzer ON vokabellisten (nutzer);
CREATE TABLE vokabelstand (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, fach TEXT NOT NULL, wort TEXT NOT NULL, richtung TEXT NOT NULL, stand INTEGER NOT NULL, zuletzt TEXT NOT NULL, PRIMARY KEY (nutzer, fach, wort, richtung));
CREATE TABLE texte (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, baustein TEXT NOT NULL, thema TEXT NOT NULL, text TEXT NOT NULL, stellen TEXT, am INTEGER NOT NULL);
CREATE INDEX texte_nutzer ON texte (nutzer);
CREATE TABLE rechenstand (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, thema TEXT NOT NULL, stand TEXT NOT NULL, am INTEGER NOT NULL, PRIMARY KEY (nutzer, thema));
PRAGMA user_version=17; COMMIT;";

/// Fassung 18: Genaue Bilder zu Kapiteln, fertig aus Wikipedia. Sie liegen hier, damit beim Lernen niemand bei Wikipedia anklopft und sie mit dem Kapitel verschwinden.
const FASSUNG_18: &str = "BEGIN;
CREATE TABLE bilder (id INTEGER PRIMARY KEY AUTOINCREMENT, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, daten BLOB NOT NULL, am INTEGER NOT NULL);
CREATE INDEX bilder_kapitel ON bilder (kapitel);
PRAGMA user_version=18; COMMIT;";
/// Fassung 19: `bildvorschlaege`: gemalte Bilder, die auf das Ja des Admins warten; `ersetzt` nennt das Bild, an dessen Stelle sie kämen. `bild_abgelehnt`: was der Admin nicht wollte, damit es nicht wiederkommt.
/// `erinnerungen`: je angemeldetem Gerät höchstens eine, `zuletzt` ist der Tag der letzten.
const FASSUNG_19: &str = "BEGIN;
CREATE TABLE bildvorschlaege (id INTEGER PRIMARY KEY AUTOINCREMENT, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, bild INTEGER NOT NULL REFERENCES bilder ON DELETE CASCADE, ersetzt INTEGER, darstellung TEXT NOT NULL, am INTEGER NOT NULL);
CREATE TABLE bild_abgelehnt (kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, titel TEXT NOT NULL, PRIMARY KEY (kapitel, titel));
CREATE TABLE erinnerungen (sitzung TEXT PRIMARY KEY REFERENCES sitzungen ON DELETE CASCADE, adresse TEXT NOT NULL UNIQUE, minute INTEGER NOT NULL, zuletzt TEXT NOT NULL DEFAULT '');
PRAGMA user_version=19; COMMIT;";
const FASSUNG_15: &str = "BEGIN;
CREATE TABLE durchgaenge (pfad INTEGER NOT NULL REFERENCES pfade ON DELETE CASCADE, einheit INTEGER NOT NULL, art TEXT NOT NULL, tag TEXT NOT NULL, marke TEXT NOT NULL, stand TEXT NOT NULL, PRIMARY KEY (pfad, einheit, art));
PRAGMA user_version=15; COMMIT;";

impl Db {
    pub fn oeffne(pfad: &Path) -> rusqlite::Result<Self> {
        let c = Connection::open(pfad)?;
        // Vor einem Umbau eine Kopie daneben legen.
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if (1..FASSUNG).contains(&version) {
            let kopie = pfad.with_extension(format!("vor-fassung-{}.db", version + 1));
            if !kopie.exists() { c.execute("VACUUM INTO ?", [kopie.to_string_lossy()])?; }
        }
        Self::bereite(c)
    }

    /// Eigene, leere Datenbank nur im Speicher.
    pub fn speicher() -> rusqlite::Result<Self> { Self::bereite(Connection::open_in_memory()?) }

    fn bereite(mut c: Connection) -> rusqlite::Result<Self> {
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;")?;
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            c.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version=1; COMMIT;"))?;
        }
        if version < 2 { auf_fassung_2(&mut c)?; }
        if version < 3 { c.execute_batch(FASSUNG_3)?; }
        if version < 4 { c.execute_batch(FASSUNG_4)?; }
        if version < 5 { c.execute_batch(FASSUNG_5)?; }
        if version < 6 { c.execute_batch(FASSUNG_6)?; }
        if version < 7 { c.execute_batch(FASSUNG_7)?; }
        if version < 8 { c.execute_batch(FASSUNG_8)?; }
        if version < 9 { c.execute_batch(FASSUNG_9)?; }
        if version < 10 { c.execute_batch(FASSUNG_10)?; }
        if version < 11 { c.execute_batch(FASSUNG_11)?; }
        if version < 12 { c.execute_batch(FASSUNG_12)?; }
        if version < 13 { c.execute_batch(FASSUNG_13)?; }
        if version < 14 { c.execute_batch(FASSUNG_14)?; }
        if version < 15 { c.execute_batch(FASSUNG_15)?; }
        if version < 16 { c.execute_batch(FASSUNG_16)?; }
        if version < 17 { c.execute_batch(FASSUNG_17)?; }
        if version < 18 { c.execute_batch(FASSUNG_18)?; }
        if version < 19 { c.execute_batch(FASSUNG_19)?; }
        // Beim letzten Beenden unterbrochene Aufträge laufen neu.
        c.execute("UPDATE auftraege SET status='wartet' WHERE status='laeuft'", [])?;
        Ok(Self(Mutex::new(c)))
    }

    /// Schreibt eine Kopie in eine neue Datei. Über eine zweite Verbindung, damit solange niemand warten muss.
    pub fn kopiere(&self, ziel: &Path) -> rusqlite::Result<()> {
        let pfad = self.sperre().path().filter(|p| !p.is_empty()).map(String::from);
        let tu = |c: &Connection| c.execute("VACUUM INTO ?", [ziel.to_string_lossy()]).map(|_| ());
        match pfad { Some(p) => { let c = Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?; c.busy_timeout(std::time::Duration::from_secs(5))?; tu(&c) } None => tu(&self.sperre()) }
    }

    /// Für mehrere Schritte am Stück, etwa Transaktionen. Nie über ein `await` halten.
    pub fn sperre(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn tu<P: Params>(&self, sql: &str, p: P) -> rusqlite::Result<usize> {
        self.sperre().execute(sql, p)
    }

    /// Fügt ein und liefert die neue Nummer.
    pub fn neu<P: Params>(&self, sql: &str, p: P) -> rusqlite::Result<i64> {
        let c = self.sperre();
        c.execute(sql, p)?;
        Ok(c.last_insert_rowid())
    }

    pub fn eins<T, P: Params>(&self, sql: &str, p: P, f: impl FnOnce(&Row) -> rusqlite::Result<T>) -> rusqlite::Result<Option<T>> {
        match self.sperre().query_row(sql, p, f) {
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            r => r.map(Some),
        }
    }

    pub fn alle<T, P: Params>(&self, sql: &str, p: P, f: impl FnMut(&Row) -> rusqlite::Result<T>) -> rusqlite::Result<Vec<T>> {
        self.sperre().prepare_cached(sql)?.query_map(p, f)?.collect()
    }

    pub fn zahl<P: Params>(&self, sql: &str, p: P) -> rusqlite::Result<i64> {
        self.sperre().query_row(sql, p, |r| r.get(0))
    }
}

pub fn jetzt() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn heute() -> chrono::NaiveDate {
    chrono::Utc::now().with_timezone(&chrono_tz::Europe::Berlin).date_naive()
}

/// JSON-Spalte lesen; Unlesbares wird zum leeren Wert statt zum Absturz.
pub fn aus_json<T: serde::de::DeserializeOwned + Default>(s: &str) -> T {
    serde_json::from_str(s).unwrap_or_default()
}

pub fn als_json<T: serde::Serialize>(w: &T) -> String {
    serde_json::to_string(w).expect("eigene Typen lassen sich immer schreiben")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorhandene_pfade_werden_zum_pfad_ihres_zettels() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(SCHEMA).unwrap();
        auf_fassung_2(&mut c).unwrap();
        for f in [FASSUNG_3, FASSUNG_4, FASSUNG_5, FASSUNG_6] { c.execute_batch(f).unwrap(); }
        c.execute_batch("INSERT INTO nutzer (id, name, passwort, admin, seit) VALUES (1, 'A', 'x', 1, 1);
            INSERT INTO lernzettel (id, titel, fach, klasse, erstellt) VALUES (1, 'X', 'Physik', 9, 1), (2, 'Y', 'Physik', 9, 1);
            INSERT INTO zettel (id, ganz, thema, fach, klasse, aus_aufschrieben, inhalt, erstellt) VALUES (11, 1, 'a', 'Physik', 9, 1, '{}', 1), (12, 1, 'b', 'Physik', 9, 1, '{}', 1), (21, 2, 'c', 'Physik', 9, 1, '{}', 1);
            INSERT INTO pfade (id, nutzer, titel, datum, ziel, zettel, erstellt) VALUES (1, 1, 'alt', '2026-01-01', 2, '[11,12]', 1), (2, 1, 'neu', '2026-01-01', 2, '[11]', 1), (3, 1, 'beide', '2026-01-01', 2, '[12,21]', 1), (4, 1, 'leer', '2026-01-01', 2, '[99]', 1);
            INSERT INTO karten VALUES (1, 21, 0, 2, '2026-01-01');").unwrap();
        c.execute_batch(FASSUNG_7).unwrap();
        let auto: Vec<Option<i64>> = c.prepare("SELECT auto FROM pfade ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        assert_eq!(auto, [None, Some(1), None, None]);
        let frisch: i64 = c.query_row("SELECT count(*) FROM lernstoff WHERE benutzt > 1000000 AND NOT weg", [], |r| r.get(0)).unwrap();
        assert_eq!((frisch, c.query_row("SELECT count(*) FROM pfade WHERE benutzt > 1000000", [], |r| r.get::<_, i64>(0)).unwrap()), (2, 4), "nichts verschwindet gleich beim Umbau");
    }

    #[test]
    fn geltende_gruppenfreigaben_behalten_ihre_personen() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(&format!("PRAGMA foreign_keys=ON; {SCHEMA}")).unwrap();
        auf_fassung_2(&mut c).unwrap();
        for f in [FASSUNG_3, FASSUNG_4, FASSUNG_5, FASSUNG_6, FASSUNG_7, FASSUNG_8] { c.execute_batch(f).unwrap(); }
        c.execute_batch("INSERT INTO nutzer (id, name, passwort, admin, seit) VALUES (1, 'A', 'x', 1, 1), (2, 'B', 'x', 0, 1), (3, 'C', 'x', 0, 1);
            INSERT INTO lernzettel (id, titel, fach, klasse, erstellt) VALUES (1, 'X', 'Physik', 9, 1);
            INSERT INTO gruppen VALUES (5, '10a', 1); INSERT INTO gruppen_nutzer VALUES (5, 2), (5, 3);
            INSERT INTO freigaben (id, gruppe, art, zettel, erstellt, zurueck) VALUES (7, 5, 'lesen', 1, 100, NULL), (8, 5, 'quiz', 1, 100, 200);").unwrap();
        c.execute_batch("PRAGMA user_version=8").unwrap();
        let d = Db::bereite(c).unwrap();
        assert_eq!(d.alle("SELECT freigabe, nutzer, seit FROM freigabe_nutzer ORDER BY nutzer", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))).unwrap(), [(7, 2, 100), (7, 3, 100)]);
        assert_eq!(d.zahl("SELECT count(*) FROM freigaben WHERE ziel = '10a' AND (zurueck = 200 OR id = 7)", []).unwrap(), 2);
        // Ohne die Gruppe bleibt die Freigabe samt Herkunft stehen.
        d.tu("DELETE FROM gruppen", []).unwrap();
        assert_eq!(d.zahl("SELECT count(*) FROM freigabe_herkunft WHERE name = '10a' AND gruppe IS NULL", []).unwrap(), 2);
    }

    #[test]
    fn nur_unberuehrte_automatische_lernpfade_verschwinden() {
        let d = Db::speicher().unwrap();
        d.sperre().execute_batch("INSERT INTO nutzer (id, name, passwort, admin, seit) VALUES (1, 'A', 'x', 1, 1);
            INSERT INTO lernzettel (id, titel, fach, klasse, erstellt) VALUES (1, 'Eins', 'Bio', 10, 1), (2, 'Zwei', 'Bio', 10, 1), (3, 'Drei', 'Bio', 10, 1), (4, 'Vier', 'Bio', 10, 1);
            INSERT INTO zettel (id, ganz, thema, fach, klasse, aus_aufschrieben, inhalt, erstellt) VALUES (11, 1, 'E', 'Bio', 10, 1, '{}', 1), (12, 2, 'Z', 'Bio', 10, 1, '{}', 1), (13, 3, 'D', 'Bio', 10, 1, '{}', 1), (14, 4, 'V', 'Bio', 10, 1, '{}', 1);
            INSERT INTO pfade (id, nutzer, titel, datum, ziel, zettel, erstellt, auto, termin) VALUES (1, 1, 'Eins', '2027-01-01', 2, '[11]', 1, 1, 0), (2, 1, 'Zwei', '2027-01-01', 2, '[12]', 1, 2, 0),
                (3, 1, 'Drei', '2027-01-01', 2, '[13]', 1, 3, 1), (4, 1, 'Selbst', '2027-01-01', 2, '[14]', 1, 4, 0);
            INSERT INTO gelesen (pfad, zettel, schritt) VALUES (2, 12, 0);
            INSERT INTO lernstoff (nutzer, zettel, benutzt) VALUES (1, 1, 1), (1, 3, 1);").unwrap();
        d.sperre().execute_batch(FASSUNG_13).unwrap();
        assert_eq!(d.alle("SELECT id FROM pfade ORDER BY id", [], |r| r.get::<_, i64>(0)).unwrap(), [2, 3, 4], "angefangen, mit Termin oder selbst benannt bleibt");
        assert_eq!(d.alle("SELECT zettel FROM lernstoff", [], |r| r.get::<_, i64>(0)).unwrap(), [3]);
    }

    #[test]
    fn alte_daten_bleiben_beim_umbau() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(&format!("{SCHEMA} PRAGMA user_version=1;
            INSERT INTO nutzer VALUES (1, 'A', 'x', 1, 1);
            INSERT INTO vorhaben VALUES (5, '{{\"werk\":\"Sezuan\"}}', 'fertig', '[]', 1);
            INSERT INTO zettel VALUES (7, 5, 'Inhalt', 'Deutsch', 10, 1, '{{}}', 1, 3), (8, 5, 'Theater', 'Deutsch', 10, 1, '{{}}', 0, 4), (9, NULL, 'Optik', 'Physik', 9, 1, '{{}}', 1, 5);
            INSERT INTO probearbeiten VALUES (3, 8, 1, 45, '[]');
            INSERT INTO bearbeitungen VALUES (4, 3, 1, '[\"meins\"]', '[]', 1, 1);
            INSERT INTO karten VALUES (1, 8, 0, 2, '2026-01-01');
            INSERT INTO quiz VALUES (2, 1, 9, 1, 2, 1);
            INSERT INTO pfade VALUES (1, 1, 'P', '2027-01-01', 2, '[7,8]', 1);
            INSERT INTO gelesen VALUES (1, 7, 0);")).unwrap();
        let d = Db::bereite(c).unwrap();
        let l = d.alle("SELECT titel, freigegeben FROM lernzettel ORDER BY id", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))).unwrap();
        assert_eq!(l, [("Sezuan".to_string(), false), ("Optik".to_string(), true)]);
        assert_eq!(d.alle("SELECT ganz FROM zettel ORDER BY id", [], |r| r.get::<_, i64>(0)).unwrap(), [1, 1, 2]);
        assert_eq!(d.eins("SELECT p.titel || b.antworten FROM bearbeitungen b JOIN probearbeiten p ON p.id = b.probearbeit WHERE p.zettel = 1", [], |r| r.get::<_, String>(0)).unwrap().unwrap(), "Theater[\"meins\"]");
        for (t, n) in [("karten", 1), ("quiz", 1), ("gelesen", 1), ("pfade", 1), ("auftraege WHERE art = 'bebildern'", 3), ("auftraege WHERE art = 'quizfragen'", 3), ("probearbeiten WHERE nutzer IS NULL", 1)] { assert_eq!(d.zahl(&format!("SELECT count(*) FROM {t}"), []).unwrap(), n, "{t}"); }
        // Fassung 4: Wer schon ein Konto hatte, kommt weiter hinein, und niemand sieht plötzlich mehr als vorher.
        assert_eq!(d.eins("SELECT status || ifnull(email, '-') || profil FROM nutzer", [], |r| r.get::<_, String>(0)).unwrap().unwrap(), "aktiv-{}");
        assert_eq!(d.zahl("SELECT count(*) FROM freigaben", []).unwrap(), 0);
        assert_eq!(d.zahl("PRAGMA user_version", []).unwrap(), FASSUNG);
        // Verweise gelten wieder: Mit dem Lernzettel geht alles, was daran hängt.
        d.tu("DELETE FROM lernzettel WHERE id = 1", []).unwrap();
        assert_eq!(d.zahl("SELECT (SELECT count(*) FROM zettel) * 10 + (SELECT count(*) FROM bearbeitungen)", []).unwrap(), 10);
    }
}
