# Lern-O-Mat

Regeln, die man dem Code nicht ansieht:

- Anforderungen stehen in `docs/anforderungen.md`. Vor Änderungen am Verhalten lesen.
- Deutsch für Code, Oberfläche und Doku. Einfache Sprache in der Oberfläche.
- Heftfotos und abgelesene Seiten nur an lokale Modelle (`ollama/…`), Ausnahme siehe Claude. Alles andere, auch Lernzettel aus Heften, darf an Mistral, wenn ein Schlüssel eingerichtet ist. Chatfragen und Korrekturen samt Lernzettel dürfen auch an Cloudflare. Sonst bekommt Cloudflare nichts, damit die kostenlose Menge für den Chat reicht: Lernzettel, Grafiken und Tipps warten auf den KI-Rechner. Einzige Ausnahme: Für Notfall-Bilder dürfen der englische Name des Dings und die Ansicht dorthin, nur wenn der Admin es einschaltet. Stellt der Admin Claude als Schreiber ein, dürfen Themen, Internet-Quellen, der abgelesene Text seiner eigenen Aufschriebe und der daraus entstehende Lernzettel an Claude, nie Fotos und nie Seiten von Mitschülern (`seiten.fremd`), nur über `claude-code/*` im ai-connector mit dem Abo des Admins, nie für Mitschüler. Quizfragen und Probearbeiten schreibt nur der eigene KI-Rechner, nie ein Cloud-Dienst. Für alles andere nie `claude-code/*`. Jede Person darf ihren Lernzettel selbst in ihre eigene KI kopieren.
- Heftfotos und abgelesene Texte des Nutzers (`handschrift-test/fotos`, `handschrift-test/ergebnisse`, `daten/`) nicht ausgeben oder ansehen. Zum Testen künstliche Seiten verwenden.
- Die Prüfung ändert Text nur bei eindeutigen Fällen und zeigt jede Änderung an.
- Antworten, Ergebnisse und Fortschritt sieht nur die Person selbst, auch der Admin nicht. Musterlösungen erst nach der Abgabe.
- Vor dem Fertigmelden: `make test` und `make pruefen`.
- Es können mehrere Claude-Sitzungen gleichzeitig an diesem Repo arbeiten. Darum vor der ersten Änderung einen eigenen Worktree mit eigenem Branch anlegen, vom lokalen `main` aus: `git worktree add .claude/worktrees/<thema> -b <thema> main`, und nur dort arbeiten. Offene Änderungen im Hauptordner und fremde Worktrees gehören anderen: nicht ändern, committen, stashen oder zurücksetzen. Nicht committete Änderungen fehlen im neuen Worktree; baut die Aufgabe darauf auf, erst nachfragen. Nach `main` nur auf Wunsch zusammenführen, danach den eigenen Worktree und Branch entfernen.
