BEGIN;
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
PRAGMA user_version=17; COMMIT;
