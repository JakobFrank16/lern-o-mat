-- Fassung 15: Eine Einheit im Lernpfad ist ein Durchgang. `durchgaenge`: angefangene mit allen Aufgaben und Antworten; `marke` sagt, zu welchem Stand des Lernzettels sie gehören.
-- In `stationen` stehen von früher noch „lesen“, „karten“, „quiz“ und „wiederholen“. Sie zeigen, welche Einheiten begonnen sind.
BEGIN;
CREATE TABLE zweifaktor (nutzer INTEGER PRIMARY KEY REFERENCES nutzer ON DELETE CASCADE, geheim BLOB NOT NULL, aktiv INTEGER NOT NULL DEFAULT 0, zuletzt INTEGER NOT NULL DEFAULT 0);
CREATE TABLE ersatzcodes (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, hash TEXT NOT NULL, PRIMARY KEY (nutzer, hash));
CREATE TABLE einstellungen (name TEXT PRIMARY KEY, wert TEXT NOT NULL);
-- Seiten, die Mitschüler mit einer Anfrage geschickt haben. Sie gehen nie an Claude.
ALTER TABLE seiten ADD COLUMN fremd INTEGER NOT NULL DEFAULT 0;
UPDATE seiten SET fremd = 1 WHERE id IN (SELECT v.seite FROM vorhaben_seiten v JOIN anfragen a ON a.vorhaben = v.vorhaben JOIN anfrage_material x ON x.anfrage = a.id AND x.nutzer = a.nutzer);
PRAGMA user_version=16; COMMIT;
