# Lern-O-Mat

Aus Fotos von Unterrichtsaufschrieben werden Lernzettel, Quiz, Karteikarten, Probearbeiten und ein Lernpfad bis zur Klassenarbeit. Der Admin erstellt, die Klasse lernt mit dem, was er freigibt. Die KI läuft auf dem eigenen PC, nicht bei einem Anbieter.

Was die App können soll: [docs/anforderungen.md](docs/anforderungen.md)

## Starten

```sh
make ki-start    # lokale KI über ../ai-connector (Server in WSL, Worker und Ollama unter Windows)
make starten     # bauen und starten: http://localhost:3005
```

Beim ersten Start steht im Terminal ein Link, mit dem das Admin-Konto angelegt wird. Danach unter „Profil“ einen Einladungslink erzeugen und dabei die Lernzettel auswählen, die er freigibt.

Ohne KI läuft alles außer Erstellen, Chat und Rückmeldung zur Probearbeit. Aufträge und Fragen warten, bis der KI-Rechner wieder an ist.

## Entwickeln

| Befehl | Zweck |
|---|---|
| `make dev` | Backend auf 3005, Frontend mit Neuladen auf 5175 |
| `make test` | alle Tests |
| `make pruefen` | clippy |
| `make binary-local` | `dist/lern-o-mat`, ein Programm mit eingebautem Frontend |

Nötig: Rust mit Ziel `wasm32-unknown-unknown`, `trunk`, ein C-Compiler.

- `gemeinsam/`: Datentypen, Regeln (Noten, Lernpfad) und Grafiken als SVG, die Server und Browser teilen
- `backend/`: axum und SQLite; `ki.rs` Aufträge, `chat.rs` Chat, `internet.rs` Artikel aus Wikipedia, `pruefung.rs` Wörterbuch- und Formelprüfung, `fachbegriffe.txt` Fachwörter je Fach
- `frontend/`: Leptos, läuft als WebAssembly im Browser
- `ki/`: startet den ai-connector lokal
- `handschrift-test/`: Versuche, mit denen Modell und Prüfung ausgewählt wurden

## Auf dem vServer

`make deploy`, Näheres in [deploy/README.md](deploy/README.md).

Die KI rechnet auch dann auf dem eigenen PC. Verbinden mit `make ki-verbinden`, siehe [docs/ki-verbindung.md](docs/ki-verbindung.md).

## Einstellungen (Umgebungsvariablen)

| Name | Vorgabe | Bedeutung |
|---|---|---|
| `HOST`, `PORT` | `127.0.0.1`, `3005` | Adresse |
| `BASIS_URL` | aus Adresse | öffentliche Adresse für den ersten Link |
| `DATEN_DIR` | `daten` | Datenbank und wartende Fotos |
| `WOERTERBUCH_DIR` | `woerterbuch` | Wörterbücher (`make woerterbuch`) |
| `COOKIE_SICHER` | `0` | auf `1` setzen, sobald HTTPS davor ist |
| `KI_URL` | | Adresse des ai-connector |
| `KI_TOKEN` oder `KI_TOKEN_DATEI` | | App-Token |
| `KI_GERAETE_TOKEN` oder `…_DATEI` | | Geräte-Token, löscht Bilder beim Connector |
| `KI_MODELL` | `ollama/lern-o-mat-vl:8b` | Modell, nur lokale verwenden |
| `KI_PAUSE` | `20` | Sekunden bis zum nächsten Versuch, wenn die KI fehlt |
