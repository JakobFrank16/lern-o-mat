-- Fassung 11: Lernzettel-Anfragen mit Verlauf und Material. `vorhaben`: das daraus begonnene Erstellen, `zettel`: der fertige Lernzettel, `geschlossen`: seit wann fertig oder abgelehnt.
-- `gelesen_…`: letzter gelesener Eintrag im Verlauf. Material ohne `anfrage` ist noch nicht abgeschickt, bei `weg` ist die Datei gelöscht. Nummern werden nie wieder vergeben.
BEGIN;
CREATE TABLE anfragen (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, titel TEXT NOT NULL, fach TEXT NOT NULL, klasse TEXT NOT NULL, beschreibung TEXT NOT NULL, stand TEXT NOT NULL,
  vorhaben INTEGER REFERENCES vorhaben ON DELETE SET NULL, zettel INTEGER REFERENCES lernzettel ON DELETE SET NULL, gelesen_nutzer INTEGER NOT NULL DEFAULT 0, gelesen_admin INTEGER NOT NULL DEFAULT 0, am INTEGER NOT NULL, geschlossen INTEGER);
CREATE INDEX anfragen_nutzer ON anfragen (nutzer);
CREATE TABLE anfrage_verlauf (id INTEGER PRIMARY KEY AUTOINCREMENT, anfrage INTEGER NOT NULL REFERENCES anfragen ON DELETE CASCADE, von_admin INTEGER NOT NULL, art TEXT NOT NULL, stand TEXT, text TEXT NOT NULL, am INTEGER NOT NULL);
CREATE INDEX anfrage_verlauf_anfrage ON anfrage_verlauf (anfrage);
CREATE TABLE anfrage_material (id INTEGER PRIMARY KEY AUTOINCREMENT, nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, anfrage INTEGER REFERENCES anfragen ON DELETE CASCADE, eintrag INTEGER REFERENCES anfrage_verlauf ON DELETE CASCADE,
  am INTEGER NOT NULL, weg INTEGER NOT NULL DEFAULT 0);
CREATE INDEX anfrage_material_anfrage ON anfrage_material (anfrage);
PRAGMA user_version=11; COMMIT;
