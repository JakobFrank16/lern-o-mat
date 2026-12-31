-- Fassung 4: Zugangsanfragen, Gruppen mit einzelnen Freigaben, ältere Fassungen von Kapiteln, Recherche als eigener Schritt, Protokoll der KI.
-- `freigaben`: Ohne `probe` gilt sie für den Lernzettel (`art` lesen oder quiz), mit `probe` für genau diese Arbeit. Zurückgenommene bleiben mit Zeitpunkt stehen.
-- `ab`: Vorher nicht noch einmal versuchen. `quellen`: Aus welchen Arbeiten die eines Lernpfads zusammengesetzt ist.
BEGIN;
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
PRAGMA user_version=4; COMMIT;
