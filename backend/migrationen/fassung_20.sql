-- Fassung 20: `vorhaben.uebrig` merkt sich, welche Stellen der Aufschriebe zu keinem Thema passen: Nummer der Seite und worum es dort geht.
BEGIN;
ALTER TABLE vorhaben ADD COLUMN uebrig TEXT NOT NULL DEFAULT '[]';
PRAGMA user_version=20; COMMIT;
