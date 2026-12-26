#!/usr/bin/env bash
# Lokale KI zum Entwickeln: ai-connector-Server in WSL, Worker als Windows-Programm, Ollama unter Windows.
# Der Worker läuft unter Windows, weil WSL (NAT) Ollama auf 127.0.0.1 nicht erreicht.
#   ki/lokal.sh start | stop | status
# Zugangsdaten und Zustand liegen außerhalb des Repos in $STATE und unter %LOCALAPPDATA%\lern-o-mat-ki.
set -euo pipefail
AIC="${AIC_DIR:-$HOME/dev/ai-connector}"
STATE="${STATE:-$HOME/.local/state/lern-o-mat/ki}"
PORT=18484
URL="http://localhost:$PORT"
umask 077
mkdir -p "$STATE"
WINBASIS="$(cd /mnt/c && powershell.exe -NoProfile -Command '$env:LOCALAPPDATA' | tr -d '\r')\\lern-o-mat-ki"
WIN="$(wslpath "$WINBASIS")"

json() { python3 -c "import sys,json; d=json.load(sys.stdin); print($1)"; }
api() { local m=$1 p=$2; shift 2; curl -fsS -m 20 -X "$m" -H @"$STATE/kopf" -H 'Content-Type: application/json' "$@" "$URL$p"; }
lebt() { [[ -s "$STATE/$1.pid" ]] && kill -0 "$(cat "$STATE/$1.pid")" 2>/dev/null; }
warte() { for _ in $(seq 1 100); do "$@" >/dev/null 2>&1 && return 0; sleep 0.2; done; return 1; }
# Der Worker ist ein Windows-Prozess: nur das Programm aus genau diesem Ordner zählt.
winworker() { (cd /mnt/c && powershell.exe -NoProfile -Command "\$p = Get-Process ai-connector -ErrorAction SilentlyContinue | Where-Object Path -eq '$WINBASIS\\ai-connector.exe'; $1" | tr -d '\r'); }
worker_da() { [[ "$(winworker '@($p).Count')" != 0 ]]; }
verbunden() { api GET /api/workers | json "'ja' if any(w.get('connected') for w in d) else sys.exit(1)"; }

start() {
  [[ -s "$STATE/passwort" ]] || python3 -c 'import secrets; print(secrets.token_urlsafe(24), end="")' >"$STATE/passwort"
  if ! lebt server; then
    MLXLAB_PASSWORD="$(cat "$STATE/passwort")" MLXLAB_DATA="$STATE/server" MLXLAB_TOOLS="$STATE/tools" MLXLAB_MDNS=0 \
      MLXLAB_ADDR="127.0.0.1:$PORT" MLXLAB_CONSOLE_HOSTS=localhost setsid nohup "$AIC/bin/ai-connector-server" >"$STATE/server.log" 2>&1 &
    echo $! >"$STATE/server.pid"
  fi
  warte curl -fsS "$URL/healthz" || { echo "Server startet nicht, siehe $STATE/server.log"; exit 1; }
  if [[ ! -s "$STATE/kopf" ]] || ! api GET /api/workers >/dev/null 2>&1; then
    local t; t="$(python3 -c 'import json,sys; print(json.dumps({"password":open(sys.argv[1]).read(),"device":"lokal.sh","user":"admin"}))' "$STATE/passwort" \
      | curl -fsS -H 'Content-Type: application/json' -d @- "$URL/api/login" | json "d['token']")"
    printf 'Authorization: Bearer %s' "$t" >"$STATE/kopf"
  fi
  sed 's/^Authorization: Bearer //' "$STATE/kopf" >"$STATE/geraete-token"  # für die App: damit löscht sie Aufträge
  mkdir -p "$WIN/worker"
  [[ -s "$WIN/worker.json" ]] || api POST /api/workers -d '{"name":"PC (lokal)"}' | json "json.dumps({'hub':'$URL','token':d['token']})" >"$WIN/worker.json"
  [[ -s "$STATE/app-token" ]] || api POST /api/clients -d '{"name":"lern-o-mat"}' | json "d['token']" >"$STATE/app-token"
  if ! worker_da; then
    cmp -s "$AIC/bin/ai-connector.exe" "$WIN/ai-connector.exe" || cp "$AIC/bin/ai-connector.exe" "$WIN/ai-connector.exe"
    # Claude Code schreibt nur Text, ohne Dateien und Internet, wie in verbinden.ps1.
    printf '{"allowedTools": ["TodoWrite"], "maxSessions": 2}' >"$WIN/worker/agents.json"
    # Nur Ollama anbieten; MLXLAB_HOME hält alles in einem Ordner.
    (cd "$WIN" && MLXLAB_RUNTIMES=ollama MLXLAB_HOME="$WINBASIS\\home" WSLENV="MLXLAB_RUNTIMES:MLXLAB_HOME" \
      setsid nohup ./ai-connector.exe worker --config "$WINBASIS\\worker.json" --state "$WINBASIS\\worker" >"$STATE/worker.log" 2>&1 &)
  fi
  warte verbunden || { echo "Worker verbindet sich nicht, siehe $STATE/worker.log"; exit 1; }
  echo "läuft: $URL"
}

stop() {
  winworker 'if ($p) { $p | Stop-Process -Force }' >/dev/null
  if lebt server; then kill "$(cat "$STATE/server.pid")"; fi
  rm -f "$STATE/server.pid" "$STATE/worker.pid"
  echo gestoppt
}

status() {
  lebt server && echo "server: läuft" || { echo "server: aus"; return; }
  worker_da && echo "worker: läuft" || echo "worker: aus"
  curl -fsS -m 10 -H "Authorization: Bearer $(cat "$STATE/app-token")" "$URL/v1/models" | json "'\n'.join(f\"  {m['id']}  Bilder: {m.get('images')}\" for m in d['data'] if m['id'].startswith('ollama/'))"
}

case "${1:-}" in start|stop|status) "$1" ;; *) sed -n '2,6p' "$0"; exit 1 ;; esac
