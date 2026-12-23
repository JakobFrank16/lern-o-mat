# Lern-O-Mat

Regeln, die man dem Code nicht ansieht:

- Anforderungen stehen in `docs/anforderungen.md`. Vor Änderungen am Verhalten lesen.
- Deutsch für Code, Oberfläche und Doku. Einfache Sprache in der Oberfläche.
- Nur lokale KI-Modelle (`ollama/…`), nie `claude-code/*`. Schulhefte liegen nur auf dem eigenen Rechner und dem eigenen vServer, nie bei einem KI-Anbieter.
- Heftfotos und abgelesene Texte des Nutzers (`handschrift-test/fotos`, `handschrift-test/ergebnisse`, `daten/`) nicht ausgeben oder ansehen. Zum Testen künstliche Seiten verwenden.
- Die Prüfung ändert Text nur bei eindeutigen Fällen und zeigt jede Änderung an.
- Antworten, Ergebnisse und Fortschritt sieht nur die Person selbst, auch der Admin nicht. Musterlösungen erst nach der Abgabe.
- Vor dem Fertigmelden: `make test` und `make pruefen`.
