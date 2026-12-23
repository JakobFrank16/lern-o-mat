# Verbindung zur KI

Der vServer ist zu klein für ein KI-Modell. Es läuft mit Ollama auf dem Windows-PC, der ai-connector vermittelt:

```
Lern-O-Mat  →  ai-connector-Server  ←  Worker  →  Ollama
(vServer)      (vServer)               (PC)        (PC)
```

1. Der Worker auf dem PC baut die Verbindung zu `https://ki.apps.diefranks.eu` auf und hält sie. Am Router ist nichts zu öffnen.
2. Der Lern-O-Mat fragt den ai-connector über `127.0.0.1:3009`. Der reicht die Frage durch die offene Verbindung an den PC.
3. Die Antwort kommt denselben Weg zurück. Danach löscht der Lern-O-Mat Auftrag und Bilder.

Ist der PC aus, warten Aufträge und Fragen. Heftseiten gehen nur über den eigenen vServer zum eigenen PC, nie zu einem KI-Anbieter.

## PC verbinden

Nötig sind Windows und ein laufendes Ollama.

1. Passwort anzeigen, auf einem Rechner mit Zugang zum vServer: `ssh vServer cat /etc/ai-connector/ai-connector.env` (der Teil nach `MLXLAB_PASSWORD=`).
2. Auf dem PC das Skript starten. In WSL, im Ordner des Repos:

   ```sh
   make ki-verbinden
   ```

   Oder in PowerShell, im Ordner mit der Datei:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\verbinden.ps1
   ```

3. Passwort eingeben. Es wird nicht gespeichert.

[`ki/verbinden.ps1`](../ki/verbinden.ps1) prüft Ollama und legt bei Bedarf das Modell an, holt ein eigenes Token für den PC, lädt den Worker vom vServer, richtet den Autostart ein und wartet auf die Verbindung. Das Skript braucht nur diese eine Datei und lässt sich beliebig oft ausführen.

| In WSL | In PowerShell | Zweck |
|---|---|---|
| `make ki-verbinden` | `verbinden.ps1` | verbinden oder reparieren |
| `make ki-verbinden ARGS=-Status` | `verbinden.ps1 -Status` | zeigen, was läuft |
| `make ki-verbinden ARGS=-Neu` | `verbinden.ps1 -Neu` | Worker aktualisieren, neues Token |
| `make ki-verbinden ARGS=-Trennen` | `verbinden.ps1 -Trennen` | Autostart, Token und Zugang entfernen |

## Zugänge

| Was | Wo | Wofür |
|---|---|---|
| Passwort | vServer, `/etc/ai-connector/ai-connector.env` | Anmeldung in der Konsole und im Skript |
| App-Token und Geräte-Token | vServer, `/etc/lern-o-mat/ki.env` | Lern-O-Mat fragt die KI und löscht Bilder |
| Worker-Token | PC, `%LOCALAPPDATA%\lern-o-mat-ki\vserver\worker-lern-o-mat.json` | der PC meldet sich beim vServer |

Keiner davon gehört ins Repo. Geht der PC verloren, in der Konsole (`https://ki.apps.diefranks.eu`, Name `admin`) unter „Worker“ den Zugang widerrufen.

Von außen erreichbar sind nur die Konsole und die Verbindung des Workers. Die KI-Schnittstelle (`/v1`, `/embed`) sperrt Traefik.

## Wenn es nicht geht

| Anzeige | Abhilfe |
|---|---|
| Im Lern-O-Mat: „Der KI-Rechner ist aus“ | PC und Ollama starten, dann `-Status` |
| „Der KI-Server ist nicht erreichbar“ | `make ki-server-status`, `make ki-server-logs` |
| „Der KI-Server lehnt den Zugang ab“ | Auf dem vServer `/etc/lern-o-mat/ki.env` löschen, dann `make ki-server-deploy` |
| „Der Server kennt diesen PC nicht“ | Skript noch einmal ohne Zusatz ausführen |

Der Server selbst wird mit `make ki-server-deploy` eingerichtet, siehe [deploy/README.md](../deploy/README.md). `ki/lokal.sh` ist etwas anderes: ein eigener ai-connector auf dem PC zum Entwickeln. Beide dürfen gleichzeitig laufen.
