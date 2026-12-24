# Lern-O-Mat auf dem vServer

Ein Programm unter systemd, davor der gemeinsame Traefik, wie bei den anderen Apps auf `*.apps.diefranks.eu`.

| Was | Wo auf dem Server |
|---|---|
| Programm (`.prev` ist die vorige Fassung) | `/opt/lern-o-mat/lern-o-mat` |
| Wörterbücher | `/opt/lern-o-mat/woerterbuch/` |
| Datenbank und wartende Fotos | `/var/lib/lern-o-mat/` |
| Zugang zur KI (nur root, nicht im Repo) | `/etc/lern-o-mat/ki.env` |
| Dienst | `/etc/systemd/system/lern-o-mat.service` |
| Deploy-Skript | `/usr/local/sbin/lern-o-mat-deploy` |
| Route | `/etc/traefik/dynamic/lern-o-mat.yml` |
| Adresse | `127.0.0.1:3008`, außen `https://lern-o-mat.apps.diefranks.eu` |

Die App hat eine eigene Anmeldung und hängt nicht an der Middleware `spielothek-auth@file`.

## Voraussetzungen auf dem eigenen Rechner

`rustup` mit den Zielen `wasm32-unknown-unknown` und `x86_64-unknown-linux-gnu`, dazu `trunk`, `zig` und `cargo-zigbuild`.
Auf dem Server wird nicht gebaut, dafür hat er zu wenig Speicher.

## Befehle

```sh
make deploy-init       # einmalig: Benutzer und Ordner anlegen
make deploy            # bauen, hochladen, neu starten, prüfen
make deploy-rollback   # vorige Fassung; die Datenbank bleibt, wie sie ist
make deploy-status     # auch: deploy-logs, deploy-restart
```

Nach dem ersten Start steht der Link für das Admin-Konto im Protokoll (`make deploy-logs`, 24 Stunden gültig).

## Zugang nur für Lern-O-Mat

Auf dem Server laufen auch andere Apps. Wer nur Lern-O-Mat ausliefern soll, bekommt in `/root/.ssh/authorized_keys`
eine Zeile, die den Schlüssel auf `/usr/local/sbin/lern-o-mat-deploy` beschränkt (keine Shell, keine Weiterleitungen):

```
restrict,pty,command="/usr/local/sbin/lern-o-mat-deploy $SSH_ORIGINAL_COMMAND" ssh-ed25519 … name@rechner
```

Damit gehen `make deploy`, `deploy-check`, `deploy-rollback`, `deploy-status`, `deploy-logs` und `deploy-restart`.
Änderungen am Dienst, an der Route, am Deploy-Skript und am ai-connector brauchen einen vollen Zugang (`make deploy-dienst`).
Wer Programme ausliefert, bestimmt, was die App tut, und kann so auch an ihre Daten kommen. Also nur an Vertraute geben.

Auf dem Rechner der Person braucht `~/.ssh/config` einen Eintrag `Host vServer` mit `User root`. Zum Entziehen die Zeile löschen.

## KI anschließen

```
Lern-O-Mat → ai-connector-Server (vServer, 127.0.0.1:3009) ← Worker → Ollama (Windows-PC)
```

`make ki-server-deploy` baut den ai-connector aus `../ai-connector`, richtet ihn ein und schreibt `/etc/lern-o-mat/ki.env`.
Passwort und Tokens entstehen auf dem Server und bleiben dort. Außen ist `https://ki.apps.diefranks.eu` erreichbar
(Konsole und Verbindung des Workers), die KI-Schnittstelle selbst nicht.

Den Windows-PC verbindet `ki/verbinden.ps1`. Anleitung, Zugänge und Fehlersuche: [docs/ki-verbindung.md](../docs/ki-verbindung.md).
