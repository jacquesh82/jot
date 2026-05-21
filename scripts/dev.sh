#!/usr/bin/env bash
# Stack DEV unifiée sur un seul port (3000) :
#
#   http://localhost:3000/         → website (Vite HMR, port interne 5174)
#   http://localhost:3000/demo/    → SPA     (Vite HMR, port interne 5173)
#   http://localhost:3000/api…/oauth/health/mcp/… → jot-server (interne 3001)
#
# Composants lancés en parallèle :
#   - cargo watch -p jot-server (API + MCP, rebuild + restart auto)
#   - vite (clients/web)        ⇒ HMR sur /demo/
#   - vite (clients/website)    ⇒ HMR sur /
#   - node scripts/dev-proxy.mjs (reverse proxy 3000 → 3001/5173/5174, WS HMR)
#
# Logs : /tmp/jot-dev-{api,spa,site,proxy}.log
# Ctrl-C arrête tout proprement.
#
#   scripts/dev.sh           # up (par défaut)
#   scripts/dev.sh logs      # tail -F des logs
#   scripts/dev.sh down      # stop tout
#   scripts/dev.sh status    # PID + health
#
# Vars d'env :
#   PROXY_PORT=3000           port exposé
#   API_PORT=3001             port interne jot-server
#   SPA_PORT=5173             port interne vite SPA
#   SITE_PORT=5174            port interne vite website
#   JOT_OPEN_REGISTRATION=1   passe --open-registration

set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT_DIR"

export PROXY_PORT=${PROXY_PORT:-3000}
export API_PORT=${API_PORT:-3001}
export SPA_PORT=${SPA_PORT:-5173}
export SITE_PORT=${SITE_PORT:-5174}
OPEN_REG=${JOT_OPEN_REGISTRATION:-1}

LOG_API=/tmp/jot-dev-api.log
LOG_SPA=/tmp/jot-dev-spa.log
LOG_SITE=/tmp/jot-dev-site.log
LOG_PROXY=/tmp/jot-dev-proxy.log
PID_DIR=/tmp/jot-dev-pids
mkdir -p "$PID_DIR"

c_green=$'\033[1;32m'; c_blue=$'\033[1;34m'; c_yellow=$'\033[1;33m'; c_red=$'\033[1;31m'; c_reset=$'\033[0m'
log()  { printf '%s▶%s %s\n' "$c_blue"   "$c_reset" "$*"; }
ok()   { printf '%s✓%s %s\n' "$c_green"  "$c_reset" "$*"; }
warn() { printf '%s!%s %s\n' "$c_yellow" "$c_reset" "$*" >&2; }
die()  { printf '%s✗%s %s\n' "$c_red"    "$c_reset" "$*" >&2; exit 1; }

ensure_cargo_watch() {
  command -v cargo-watch >/dev/null 2>&1 || { log "install cargo-watch"; cargo install cargo-watch; }
}
ensure_npm_deps() {
  [[ -d "$1/node_modules" ]] || { log "npm install ($1)"; ( cd "$1" && npm install ); }
}

start_api() {
  ensure_cargo_watch
  log "API+MCP : cargo watch → http://127.0.0.1:$API_PORT (logs: $LOG_API)"
  local args=(serve --bind "127.0.0.1:$API_PORT")
  [[ "$OPEN_REG" == "1" ]] && args+=(--open-registration)
  nohup cargo watch -q -w server -w shared \
    -x "run -p jot-server -- ${args[*]}" \
    >"$LOG_API" 2>&1 &
  echo $! > "$PID_DIR/api.pid"
}

start_spa() {
  ensure_npm_deps clients/web
  log "SPA     : vite → http://127.0.0.1:$SPA_PORT (logs: $LOG_SPA)"
  ( cd clients/web && DEV_BEHIND_PROXY=1 PROXY_PORT="$PROXY_PORT" SPA_PORT="$SPA_PORT" \
      nohup npm run dev >"$LOG_SPA" 2>&1 & echo $! > "$PID_DIR/spa.pid" )
}

start_site() {
  ensure_npm_deps clients/website
  log "Website : vite → http://127.0.0.1:$SITE_PORT (logs: $LOG_SITE)"
  ( cd clients/website && DEV_BEHIND_PROXY=1 PROXY_PORT="$PROXY_PORT" SITE_PORT="$SITE_PORT" \
      nohup npm run dev >"$LOG_SITE" 2>&1 & echo $! > "$PID_DIR/site.pid" )
}

start_proxy() {
  command -v node >/dev/null 2>&1 || die "node introuvable — requis pour le reverse proxy"
  log "Proxy   : node → http://localhost:$PROXY_PORT (logs: $LOG_PROXY)"
  nohup env PROXY_PORT="$PROXY_PORT" API_PORT="$API_PORT" SPA_PORT="$SPA_PORT" SITE_PORT="$SITE_PORT" \
    node "$ROOT_DIR/scripts/dev-proxy.mjs" \
    >"$LOG_PROXY" 2>&1 &
  echo $! > "$PID_DIR/proxy.pid"
}

stop_one() {
  local name=$1
  local pidfile="$PID_DIR/$name.pid"
  [[ -f "$pidfile" ]] || return 0
  local pid; pid=$(cat "$pidfile" 2>/dev/null || true)
  if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
    kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      sleep 0.2; kill -0 "$pid" 2>/dev/null || break
    done
    kill -KILL "$pid" 2>/dev/null || true
  fi
  rm -f "$pidfile"
}

cmd_down() {
  log "Stop API / SPA / site / proxy"
  stop_one api; stop_one spa; stop_one site; stop_one proxy
  pkill -f "cargo watch.*jot-server" 2>/dev/null || true
  pkill -f "target/debug/jot-server serve" 2>/dev/null || true
  pkill -f "scripts/dev-proxy.mjs" 2>/dev/null || true
  ok "Arrêté"
}

cmd_status() {
  for name in api spa site proxy; do
    local pidfile="$PID_DIR/$name.pid"
    if [[ -f "$pidfile" ]] && kill -0 "$(cat "$pidfile")" 2>/dev/null; then
      ok "$name PID $(cat "$pidfile")"
    else
      warn "$name arrêté"
    fi
  done
  echo "    public  : http://localhost:$PROXY_PORT       (proxy)"
  echo "    SPA     : http://localhost:$PROXY_PORT/demo/"
  echo "    health  : $(curl -fs "http://localhost:$PROXY_PORT/health" 2>/dev/null || echo '(injoignable)')"
}

cmd_logs() {
  log "tail -F des logs (Ctrl-C pour sortir)"
  exec tail -F "$LOG_API" "$LOG_SPA" "$LOG_SITE" "$LOG_PROXY"
}

cmd_up() {
  cmd_down >/dev/null 2>&1 || true
  : > "$LOG_API"; : > "$LOG_SPA"; : > "$LOG_SITE"; : > "$LOG_PROXY"
  start_api
  start_spa
  start_site
  start_proxy
  sleep 0.5
  cmd_status
  echo
  ok "Dev stack démarrée. ${c_yellow}Ctrl-C${c_reset} pour tout arrêter."
  echo "  Logs : scripts/dev.sh logs"
  trap 'echo; cmd_down; exit 0' INT TERM
  while true; do sleep 3600; done
}

case "${1:-up}" in
  up|"")     cmd_up ;;
  down|stop) cmd_down ;;
  status)    cmd_status ;;
  logs)      cmd_logs ;;
  *)
    cat <<EOF
Usage: $(basename "$0") <commande>

  up | (rien)   lance API+MCP (cargo watch) + SPA (vite) + site (vite) + proxy
  down | stop   arrête tout
  status        PID + health
  logs          tail -F des 4 logs

Tout passe par http://localhost:$PROXY_PORT
  /            → website
  /demo/       → SPA
  /api routes  → jot-server (interne :$API_PORT)
EOF
    ;;
esac
