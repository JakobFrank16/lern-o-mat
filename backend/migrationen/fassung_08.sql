-- Fassung 8: Aussehen der App für Mitschüler, eine einzige Zeile.
BEGIN;
CREATE TABLE gestaltung (id INTEGER PRIMARY KEY CHECK (id = 1), inhalt TEXT NOT NULL, am INTEGER NOT NULL);
PRAGMA user_version=8; COMMIT;
