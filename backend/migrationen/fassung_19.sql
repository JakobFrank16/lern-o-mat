-- Fassung 19: `bildvorschlaege`: gemalte Bilder, die auf das Ja des Admins warten; `ersetzt` nennt das Bild, an dessen Stelle sie kämen. `bild_abgelehnt`: was der Admin nicht wollte, damit es nicht wiederkommt.
-- `erinnerungen`: je angemeldetem Gerät höchstens eine, `zuletzt` ist der Tag der letzten.
BEGIN;
CREATE TABLE bildvorschlaege (id INTEGER PRIMARY KEY AUTOINCREMENT, kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, bild INTEGER NOT NULL REFERENCES bilder ON DELETE CASCADE, ersetzt INTEGER, darstellung TEXT NOT NULL, am INTEGER NOT NULL);
CREATE TABLE bild_abgelehnt (kapitel INTEGER NOT NULL REFERENCES zettel ON DELETE CASCADE, titel TEXT NOT NULL, PRIMARY KEY (kapitel, titel));
CREATE TABLE erinnerungen (sitzung TEXT PRIMARY KEY REFERENCES sitzungen ON DELETE CASCADE, adresse TEXT NOT NULL UNIQUE, minute INTEGER NOT NULL, zuletzt TEXT NOT NULL DEFAULT '');
PRAGMA user_version=19; COMMIT;
