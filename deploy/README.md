# Lern-O-Mat auf dem vServer

Ein Programm unter systemd, davor der gemeinsame Traefik, wie bei den anderen Apps auf `*.apps.diefranks.eu`.

| Was | Wo auf dem Server |
|---|---|
| Programm (`.prev` ist die vorige Fassung) | `/opt/lern-o-mat/lern-o-mat` |
| Wörterbücher | `/opt/lern-o-mat/woerterbuch/` |
| Datenbank und wartende Fotos | `/var/lib/lern-o-mat/` |
| Zugang zur KI (nur root, nicht im Repo) | `/etc/lern-o-mat/ki.env` |
| Cloud-KI und E-Mail, freiwillig (nur root, nicht im Repo) | `/etc/lern-o-mat/cloud.env` |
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

**Zurück vor Fassung 4 der Datenbank** (Gruppen und Anfragen) nur mit der Kopie `/var/lib/lern-o-mat/lern-o-mat.vor-fassung-4.db`.
Das ältere Programm kennt weder offene Anfragen noch Sperren und ließe diese Konten hinein.

Nach dem ersten Start steht der Link für das Admin-Konto im Protokoll (`make deploy-logs`, 24 Stunden gültig).

## Sicherung

In der App unter „Verwaltung“ → „Sicherung“ einen Code holen und auf dem Windows-PC (in WSL) starten:

```sh
make sicherung-einrichten CODE=ABCD-EFGH   # danach jeden Tag um 18 Uhr, oder sobald der PC wieder an ist
make sicherung-status                      # auch: sicherung-jetzt, sicherung-weg
```

Die Dateien liegen in `%LOCALAPPDATA%\lern-o-mat-sicherung`, die neuesten 30 bleiben. Darin ist die ganze Datenbank samt Bildern im Lernzettel,
mit AES-256-GCM verschlüsselt. Nicht dabei sind Fotos von Aufschrieben, Anfragen, ausgefüllten Blättern und aus dem Chat.

**Wiederherstellen:** erst eine Datenbank daraus machen, das Programm fragt nach dem Code vom Papier:

```sh
make sicherung-oeffnen DATEI=lern-o-mat-2026-12-27.lomsich ZIEL=neu.db
```

Danach mit vollem Zugang zum Server: Dienst anhalten, die alte `/var/lib/lern-o-mat/lern-o-mat.db` samt `-wal` und `-shm` beiseitelegen, `neu.db` an ihre Stelle kopieren,
sie dem Benutzer `lern-o-mat` geben und den Dienst starten. `neu.db` enthält alles unverschlüsselt, also danach vom PC löschen.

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

## Admin kommt nicht mehr hinein

Sind Handy und Ersatzcodes weg, schaltet dieser Befehl den zweiten Schritt aus. Danach reicht wieder das Passwort. Er braucht vollen Zugang:

```sh
ssh vServer 'runuser -u lern-o-mat -- env DATEN_DIR=/var/lib/lern-o-mat /opt/lern-o-mat/lern-o-mat zweifaktor-aus NAME'
```

## KI anschließen

```
Lern-O-Mat → ai-connector-Server (vServer, 127.0.0.1:3009) ← Worker → Ollama (Windows-PC)
```

`make ki-server-deploy` baut den ai-connector aus `../ai-connector`, richtet ihn ein und schreibt `/etc/lern-o-mat/ki.env`.
Passwort und Tokens entstehen auf dem Server und bleiben dort. Außen ist unter `https://ki.apps.diefranks.eu` nur die
Verbindung des Workers erreichbar, weder Konsole noch KI-Schnittstelle. Läuft dort noch die alte Route mit Konsole: einmal
`make ki-server-zu`, siehe [docs/ki-verbindung.md](../docs/ki-verbindung.md).

Den Windows-PC verbindet `ki/verbinden.ps1`. Anleitung, Zugänge und Fehlersuche: [docs/ki-verbindung.md](../docs/ki-verbindung.md).

## Cloud-KI und E-Mail anschließen (freiwillig)

Ohne diese Datei geht nichts in die Cloud. Zu Kosten und Datenschutz erst [docs/ki-verbindung.md](../docs/ki-verbindung.md) lesen.

```sh
ssh -t vServer 'umask 077; touch /etc/lern-o-mat/cloud.env && nano /etc/lern-o-mat/cloud.env'
```

```ini
# Kostenlos, für den Chat:
CLOUDFLARE_KONTO=…
CLOUDFLARE_API_KEY=…
# Oder Mistral, kostet Geld:
# MISTRAL_API_KEY=…
# Nur für Nachrichten über Anfragen und Freischaltung:
SMTP_HOST=…
SMTP_NUTZER=…
SMTP_PASSWORT=…
MAIL_VON=…
MAIL_ADMIN=…
```

Gibt es die Datei schon, bleibt ihr Inhalt erhalten. Das Anlegen braucht einen vollen Zugang, ebenso einmalig `make deploy-dienst`, damit der Dienst die Datei liest.
Danach `make deploy-restart`. Unter „Verwaltung“ → „KI“ steht, ob die Verbindung klappt und wie viel verbraucht wurde.
