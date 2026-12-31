-- Fassung 12: Lernpfade aus Lerneinheiten. `plan`: die Einheiten mit ihren Schritten, leer heißt neu berechnen. `wuensche`: Themen, zu denen noch ein Lernzettel fehlt.
-- Geschaffte Schritte bleiben in `gelesen`; daraus entstehen bei älteren Pfaden die geschafften Einheiten. In `etappen` steht nur noch, was an einem Tag zu wiederholen ist.
BEGIN;
ALTER TABLE pfade ADD COLUMN plan TEXT NOT NULL DEFAULT '[]';
ALTER TABLE pfade ADD COLUMN minuten INTEGER NOT NULL DEFAULT 20;
ALTER TABLE pfade ADD COLUMN wuensche TEXT NOT NULL DEFAULT '[]';
CREATE TABLE stationen (pfad INTEGER NOT NULL REFERENCES pfade ON DELETE CASCADE, einheit INTEGER NOT NULL, art TEXT NOT NULL, sterne INTEGER NOT NULL, am TEXT NOT NULL, PRIMARY KEY (pfad, einheit, art));
DELETE FROM etappen;
PRAGMA user_version=12; COMMIT;
