-- Fassung 7: Zu jedem Lernzettel gehört je Person ein eigener Lernpfad (`auto`). `lernstoff` merkt sich, wann sie zuletzt damit gelernt hat und ob alles weggeräumt ist.
-- Vorhandene Pfade zu genau einem Lernzettel werden dessen Pfad, bei mehreren der neueste. Alle Fristen beginnen mit dem Umbau.
-- `abschriften`: Fotos ausgefüllter Probearbeiten; Nummern werden nie wieder vergeben, damit kein Text bei einer anderen Arbeit landet.
BEGIN;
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
PRAGMA user_version=7; COMMIT;
