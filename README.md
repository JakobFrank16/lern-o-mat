# Lern-O-Mat

Aus Fotos von Unterrichtsaufschrieben werden Lernzettel, Quiz, Probearbeiten und ein Lernpfad bis zur Klassenarbeit. Der Admin erstellt, die Klasse lernt mit dem, was er freigibt. Die KI läuft auf dem eigenen PC. Wer möchte, schließt zusätzlich Mistral an, dann muss der PC für die meisten Aufgaben nicht laufen.

Was die App können soll: [docs/anforderungen.md](docs/anforderungen.md)

## Starten

```sh
make ki-start    # lokale KI über ../ai-connector (Server in WSL, Worker und Ollama unter Windows)
make starten     # bauen und starten: http://localhost:3005
```

Beim ersten Start steht im Terminal ein Link, mit dem das Admin-Konto angelegt wird. Danach unter „Profil“ → „Verwaltung“ Gruppen anlegen, Anfragen annehmen und Material freigeben oder einen Einladungslink erzeugen.

Ohne KI läuft alles außer Erstellen, Chat und Rückmeldung zu freien Antworten in Quiz und Probearbeit. Aufträge und Fragen warten, bis der KI-Rechner wieder an ist.

## Entwickeln

| Befehl | Zweck |
|---|---|
| `make dev` | Backend auf 3005, Frontend mit Neuladen auf 5175 |
| `make test` | alle Tests |
| `make pruefen` | clippy |
| `make binary-local` | `dist/lern-o-mat`, ein Programm mit eingebautem Frontend |

Nötig: Rust mit Ziel `wasm32-unknown-unknown`, `trunk`, ein C-Compiler.

- `gemeinsam/`: Datentypen, Regeln (Noten, Lernpfad) und Grafiken als SVG, die Server und Browser teilen
- `backend/`: axum und SQLite; `anbieter.rs` Anbindung an KI-Rechner (Ollama und Claude Code), Cloudflare und Mistral, `ki.rs` Aufträge, `chat.rs` Chat, `freigabe.rs` Freigaben an Personen und Gruppen, `vorschau.rs` getrennte Vorschau der Nutzeransicht und Gestaltung, `verwaltung.rs` Anfragen, Gruppen und Freigaben, `bearbeiten.rs` Ändern von Hand, `quellen.rs` Bildungsplan und Fachseiten, `internet.rs` Wikipedia als Notbehelf, `post.rs` E-Mails, `pruefung.rs` Wörterbuch- und Formelprüfung, `fachbegriffe.txt` Fachwörter je Fach
- `frontend/`: Leptos, läuft als WebAssembly im Browser
- `ki/`: startet den ai-connector lokal
- `handschrift-test/`: Versuche, mit denen Modell und Prüfung ausgewählt wurden

## Auf dem vServer

`make deploy`, Näheres in [deploy/README.md](deploy/README.md).

Ohne Cloud-Dienst rechnet die KI auch dann auf dem eigenen PC. Verbinden mit `make ki-verbinden`, siehe [docs/ki-verbindung.md](docs/ki-verbindung.md).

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
| `CLAUDE_JE_TAG` | `10` | so viele Lernzettel darf Claude in 24 Stunden schreiben |
| `CLOUDFLARE_API_KEY` oder `…_DATEI` | | schaltet Cloudflare für den Chat ein (kostenlos, geht vor Mistral, siehe [docs/ki-verbindung.md](docs/ki-verbindung.md)) |
| `CLOUDFLARE_KONTO` oder `…_DATEI` | | Konto-ID bei Cloudflare |
| `CLOUDFLARE_MODELL` | `@cf/google/gemma-4-26b-a4b-it` | Modell bei Cloudflare |
| `MISTRAL_API_KEY` oder `…_DATEI` | | schaltet Mistral ein (kostet Geld, siehe [docs/ki-verbindung.md](docs/ki-verbindung.md)) |
| `MISTRAL_MODELL` | `mistral-small-latest` | Modell bei Mistral |
| `MISTRAL_HEFTE` | `0` | `1`: auch Heftfotos und abgelesene Seiten in die Cloud, egal welcher Dienst |
| `MISTRAL_TOKEN_JE_TAG` | `1000000` | Grenze für 24 Stunden, danach wartet alles, egal welcher Dienst |
| `MISTRAL_URL` | `https://api.mistral.ai` | andere Adresse, etwa zum Testen |
| `SMTP_HOST`, `SMTP_PORT` | , `465` | Postausgang; ohne ihn gibt es keine E-Mails |
| `SMTP_NUTZER`, `SMTP_PASSWORT` oder `…_DATEI` | | Zugang dazu |
| `MAIL_VON`, `MAIL_ADMIN` | | Absender und wohin neue Anfragen gemeldet werden |
