#!/usr/bin/env bash
# Läuft auf dem vServer (make ki-server-deploy). Mehrmals ausführen schadet nicht:
# Vorhandenes Passwort und vorhandene Tokens bleiben.
set -euo pipefail
umask 077
URL=http://127.0.0.1:3009
ENVDATEI=/etc/ai-connector/ai-connector.env
KI_ENV=/etc/lern-o-mat/ki.env

[ -s "$ENVDATEI" ] || printf 'MLXLAB_PASSWORD=%s\n' "$(python3 -c 'import secrets; print(secrets.token_urlsafe(24))')" >"$ENVDATEI"
systemctl daemon-reload
systemctl enable --quiet ai-connector
systemctl restart ai-connector
for _ in $(seq 1 40); do curl -fsS -o /dev/null "$URL/healthz" 2>/dev/null && break; sleep 0.5; done
curl -fsS -o /dev/null "$URL/healthz"

# Lern-O-Mat anmelden: App-Token zum Fragen, Geräte-Token zum Löschen der Bilder.
[ -s "$KI_ENV" ] || python3 - "$URL" "$ENVDATEI" "$KI_ENV" <<'P'
import json, os, sys, urllib.request
url, envdatei, ziel = sys.argv[1:]
passwort = open(envdatei).read().split("MLXLAB_PASSWORD=", 1)[1].splitlines()[0]
def post(pfad, daten, token=None):
    kopf = {"Content-Type": "application/json"} | ({"Authorization": f"Bearer {token}"} if token else {})
    return json.load(urllib.request.urlopen(urllib.request.Request(url + pfad, json.dumps(daten).encode(), kopf), timeout=20))
geraet = post("/api/login", {"password": passwort, "device": "lern-o-mat", "user": "admin"})["token"]
app = post("/api/clients", {"name": "lern-o-mat"}, geraet)["token"]
with open(ziel + ".neu", "w") as f:
    f.write(f"KI_URL={url}\nKI_TOKEN={app}\nKI_GERAETE_TOKEN={geraet}\n")
os.replace(ziel + ".neu", ziel)
P
systemctl restart lern-o-mat
echo "ai-connector läuft, Lern-O-Mat ist angeschlossen"
