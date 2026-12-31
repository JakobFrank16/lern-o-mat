-- Fassung 14: Quiz mit vielen Aufgabenarten, Probearbeiten auch für eine Person allein, gemeinsamer Lernstand.
-- `quizfragen`: Vorrat je Kapitel. `runden`: ein Quiz mit seinen Fragen, Antworten und Punkten. `leistungen`: jede ausgewertete Antwort, `frage` sagt welche, `herkunft` das Quiz oder die Bearbeitung.
-- `arbeitswuensche`: bestellte Probearbeiten, bis die KI sie geschrieben hat. Gehört eine Arbeit einer Person (`nutzer`), stehen in `mit` alle ihre Lernzettel.
-- `beginn` und `bis` gehören zum Prüfungsmodus; ohne `bis` gibt es keine Zeitgrenze.
BEGIN;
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
PRAGMA user_version=14; COMMIT;
