-- Fassung 3: Eine Probearbeit umfasst alle Themen und Stufen, im Lernpfad auch über mehrere Zettel. Grafiken im Chat, Sterne, Rückmeldung der KI.
-- Ältere Arbeiten bleiben für alle, die sie schon bearbeitet haben.
BEGIN;
ALTER TABLE probearbeiten ADD COLUMN gesamt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE probearbeiten ADD COLUMN pfad INTEGER REFERENCES pfade ON DELETE CASCADE;
ALTER TABLE nachrichten ADD COLUMN grafik TEXT;
ALTER TABLE gelesen ADD COLUMN sterne INTEGER NOT NULL DEFAULT 1;
ALTER TABLE bearbeitungen ADD COLUMN feedback TEXT;
DELETE FROM etappen;
DELETE FROM auftraege WHERE art = 'probearbeit' AND status != 'fertig';
INSERT INTO auftraege (art, ziel, erstellt) SELECT 'probearbeit', id, unixepoch() FROM lernzettel;
PRAGMA user_version=3; COMMIT;
