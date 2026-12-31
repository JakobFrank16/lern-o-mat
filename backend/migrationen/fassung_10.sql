-- Fassung 10: Wann eine Person einen Lernzettel zuletzt neu bekommen und damit bei null angefangen hat.
BEGIN;
CREATE TABLE neustart (nutzer INTEGER NOT NULL REFERENCES nutzer ON DELETE CASCADE, zettel INTEGER NOT NULL REFERENCES lernzettel ON DELETE CASCADE, am INTEGER NOT NULL, PRIMARY KEY (nutzer, zettel));
PRAGMA user_version=10; COMMIT;
