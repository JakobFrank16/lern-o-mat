-- Fassung 13: Lernpfade entstehen nur noch, wenn jemand sie selbst plant. Von selbst angelegte, die niemand angefangen oder eingestellt hat, verschwinden,
-- ebenso der Merker „benutzt“ zu Lernzetteln, mit denen noch nicht gelernt wurde.
BEGIN;
DELETE FROM pfade WHERE auto IS NOT NULL AND NOT termin AND ziel = 2 AND minuten = 20 AND titel = (SELECT titel FROM lernzettel WHERE id = pfade.auto)
  AND NOT EXISTS (SELECT 1 FROM gelesen WHERE pfad = pfade.id) AND NOT EXISTS (SELECT 1 FROM stationen WHERE pfad = pfade.id);
DELETE FROM lernstoff WHERE NOT weg AND NOT EXISTS (SELECT 1 FROM karten k JOIN zettel z ON z.id = k.zettel WHERE k.nutzer = lernstoff.nutzer AND z.ganz = lernstoff.zettel)
  AND NOT EXISTS (SELECT 1 FROM quiz q WHERE q.nutzer = lernstoff.nutzer AND q.zettel = lernstoff.zettel)
  AND NOT EXISTS (SELECT 1 FROM pfade p, json_each(p.zettel) j JOIN zettel z ON z.id = j.value WHERE p.nutzer = lernstoff.nutzer AND z.ganz = lernstoff.zettel);
DELETE FROM auftraege WHERE art = 'themen';
PRAGMA user_version=13; COMMIT;
