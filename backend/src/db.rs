//! SQLite: Schema und kleine Helfer.
use crate::migrationen;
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


/// Ordnet vorhandene Kapitel ihren Lernzetteln zu und hängt Probearbeiten und Quiz daran.
fn auf_fassung_2(c: &mut Connection) -> rusqlite::Result<()> {
    // Tabellen neu anlegen geht nur ohne Prüfung der Verweise; danach wird nachgeprüft.
    c.execute_batch("PRAGMA foreign_keys=OFF;")?;
    let t = c.transaction()?;
    t.execute_batch(migrationen::ZWEI)?;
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
















impl Db {
    pub fn oeffne(pfad: &Path) -> rusqlite::Result<Self> {
        let c = Connection::open(pfad)?;
        // Vor einem Umbau eine Kopie daneben legen.
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if (1..migrationen::FASSUNG).contains(&version) {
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
        for (fassung, sql) in migrationen::SCHRITTE {
            if version < *fassung { c.execute_batch(sql)?; }
        }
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

    /// SQL einer einzelnen Fassung, für Tests, die mitten im Umbau stehen.
    fn sql(fassung: i64) -> &'static str {
        migrationen::SCHRITTE.iter().find(|(n, _)| *n == fassung).map(|(_, s)| *s).unwrap()
    }

    #[test]
    fn vorhandene_pfade_werden_zum_pfad_ihres_zettels() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(SCHEMA).unwrap();
        auf_fassung_2(&mut c).unwrap();
        for f in [3, 4, 5, 6] { c.execute_batch(sql(f)).unwrap(); }
        c.execute_batch("INSERT INTO nutzer (id, name, passwort, admin, seit) VALUES (1, 'A', 'x', 1, 1);
            INSERT INTO lernzettel (id, titel, fach, klasse, erstellt) VALUES (1, 'X', 'Physik', 9, 1), (2, 'Y', 'Physik', 9, 1);
            INSERT INTO zettel (id, ganz, thema, fach, klasse, aus_aufschrieben, inhalt, erstellt) VALUES (11, 1, 'a', 'Physik', 9, 1, '{}', 1), (12, 1, 'b', 'Physik', 9, 1, '{}', 1), (21, 2, 'c', 'Physik', 9, 1, '{}', 1);
            INSERT INTO pfade (id, nutzer, titel, datum, ziel, zettel, erstellt) VALUES (1, 1, 'alt', '2026-01-01', 2, '[11,12]', 1), (2, 1, 'neu', '2026-01-01', 2, '[11]', 1), (3, 1, 'beide', '2026-01-01', 2, '[12,21]', 1), (4, 1, 'leer', '2026-01-01', 2, '[99]', 1);
            INSERT INTO karten VALUES (1, 21, 0, 2, '2026-01-01');").unwrap();
        c.execute_batch(sql(7)).unwrap();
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
        for f in [3, 4, 5, 6, 7, 8] { c.execute_batch(sql(f)).unwrap(); }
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
        d.sperre().execute_batch(sql(13)).unwrap();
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
        assert_eq!(d.zahl("PRAGMA user_version", []).unwrap(), migrationen::FASSUNG);
        // Verweise gelten wieder: Mit dem Lernzettel geht alles, was daran hängt.
        d.tu("DELETE FROM lernzettel WHERE id = 1", []).unwrap();
        assert_eq!(d.zahl("SELECT (SELECT count(*) FROM zettel) * 10 + (SELECT count(*) FROM bearbeitungen)", []).unwrap(), 10);
    }
}
