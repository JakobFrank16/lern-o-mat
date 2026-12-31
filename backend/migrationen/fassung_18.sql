-- Fassung 18: Genaue Bilder zu Kapiteln, fertig aus Wikipedia. Sie liegen hier, damit beim Lernen niemand bei Wikipedia anklopft und sie mit dem Kapitel verschwinden.
BEGIN;
CREATE TABLE bilder (id INTEGER PRIMARY KEY AUTOINCREMENT, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, daten BLOB NOT NULL, am INTEGER NOT NULL);
CREATE INDEX bilder_kapitel ON bilder (kapitel);
PRAGMA user_version=18; COMMIT;
