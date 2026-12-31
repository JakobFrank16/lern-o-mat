-- Fassung 6: Gespräche lassen sich oben anpinnen.
BEGIN;
ALTER TABLE chats ADD COLUMN oben INTEGER NOT NULL DEFAULT 0;
PRAGMA user_version=6; COMMIT;
