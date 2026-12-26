#!/usr/bin/env bash
# Nimmt Konsole und Passwort-Anmeldung des ai-connector aus dem Internet (make ki-server-zu).
# Braucht vollen Zugang zum vServer. Mehrmals ausführen schadet nicht. Klappt etwas nicht, gilt wieder die alte Route.
set -euo pipefail
cd "$(dirname "$0")"
HOST=${DEPLOY_HOST:-vServer}
KI=${AIC_URL:-https://ki.apps.diefranks.eu}
APP=${APP_URL:-https://lern-o-mat.apps.diefranks.eu}
ROUTE=/etc/traefik/dynamic/ai-connector.yml
# Außerhalb des Ordners, den Traefik liest.
ALT=/etc/traefik/ai-connector.yml.vorher

code() { curl -s -o /dev/null -m 15 -w '%{http_code}' "$@" || true; }

# Erst muss der neue Weg da sein, sonst käme kein PC mehr hinein.
[ "$(code -X POST -H 'Content-Type: application/json' -d '{"code":""}' "$APP/api/ki/verbinden")" = 401 ] || {
  echo "Der Lern-O-Mat auf dem Server kennt „PC verbinden“ noch nicht. Erst make deploy, dann noch einmal."; exit 1; }

ssh "$HOST" "cp -p $ROUTE $ALT"
scp -q traefik-ai-connector.yml "$HOST:$ROUTE"

pruefe() {
  local w
  for w in /console/ /api/login /api/workers /v1/models; do [ "$(code "$KI$w")" = 404 ] || return 1; done
  # Ohne Token abgelehnt, aber erreichbar.
  for w in /api/worker/connect /tools/mlxlab/windows-amd64; do [ "$(code "$KI$w")" = 401 ] || return 1; done
}
for _ in $(seq 1 20); do
  if pruefe; then echo "Fertig. Von außen geht nur noch die Verbindung des KI-Rechners."; exit 0; fi
  sleep 1
done
ssh "$HOST" "cp -p $ALT $ROUTE"
echo "Das hat nicht geklappt. Die alte Route gilt wieder."; exit 1
