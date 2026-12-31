-- Fassung 5: Antworten, die nicht der Server gibt. `herkunft`: leer (Server), eingefuegt (aus einer anderen App) oder geraet (KI im Browser).
BEGIN;
ALTER TABLE nachrichten ADD COLUMN herkunft TEXT NOT NULL DEFAULT '';
PRAGMA user_version=5; COMMIT;
