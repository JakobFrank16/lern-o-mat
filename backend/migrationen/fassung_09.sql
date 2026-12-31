-- Fassung 9: Freigaben merken sich ihre Empfänger. Geltende bekommen die Mitglieder, die die Gruppe gerade hat; niemand verliert oder gewinnt dabei Zugriff.
-- `art` alles: der ganze Lernzettel für ausgewählte Personen, höchstens einmal je Zettel. `ziel` ist der Name der Gruppe bei der Freigabe, falls es sie nicht mehr gibt.
BEGIN;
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
PRAGMA user_version=9; COMMIT;
