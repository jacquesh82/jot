#!/usr/bin/env bash
# Rebuild + (re)start du serveur jot. Idempotent : stoppe l'instance existante
# avant de relancer. Logs dans /tmp/jot-server.log.
#
#   scripts/jot-server.sh           # rebuild release + restart + log path
#   scripts/jot-server.sh up        # idem
#   scripts/jot-server.sh down      # stop
#   scripts/jot-server.sh restart   # stop + start (sans rebuild)
#   scripts/jot-server.sh logs      # tail -f
#   scripts/jot-server.sh status    # PID + healthcheck + bind
#
# Vars d'env :
#   JOT_PORT=3000             port d'écoute
#   JOT_OPEN_REGISTRATION=1   passe --open-registration (défaut: 1)
#   JOT_PROFILE=release       release|debug (défaut: release)
#   SPA_BUILD=0               1 = rebuild aussi la SPA (npm run build)

set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT_DIR"

PORT=${JOT_PORT:-3000}
OPEN_REG=${JOT_OPEN_REGISTRATION:-1}
PROFILE=${JOT_PROFILE:-release}
SPA_BUILD=${SPA_BUILD:-0}
LOG=/tmp/jot-server.log
BIN_DEBUG=./target/debug/jot-server
BIN_RELEASE=./target/release/jot-server
[[ "$PROFILE" == "release" ]] && BIN=$BIN_RELEASE || BIN=$BIN_DEBUG

c_green=$'\033[1;32m'; c_blue=$'\033[1;34m'; c_yellow=$'\033[1;33m'; c_red=$'\033[1;31m'; c_reset=$'\033[0m'
log()  { printf '%s▶%s %s\n' "$c_blue"  "$c_reset" "$*"; }
ok()   { printf '%s✓%s %s\n' "$c_green" "$c_reset" "$*"; }
warn() { printf '%s!%s %s\n' "$c_yellow" "$c_reset" "$*" >&2; }
die()  { printf '%s✗%s %s\n' "$c_red"   "$c_reset" "$*" >&2; exit 1; }

# Identifie le PID du serveur. On matche `target/<profile>/jot serve` qu'il
# soit lancé en relatif (`./target/...`) ou en absolu — évite de tuer un autre
# binaire jot CLI (un `jot link`, par ex.) qui n'aurait pas `serve`.
pid_of_server() {
  pgrep -f "target/$PROFILE/jot-server serve" 2>/dev/null || true
}

cmd_build() {
  log "cargo build --$PROFILE -p jot-server"
  if [[ "$PROFILE" == "release" ]]; then
    cargo build --release -p jot-server
  else
    cargo build -p jot-server
  fi
  ok "Binaire prêt : $BIN"
  if [[ "$SPA_BUILD" == "1" ]]; then
    log "npm run build (spa)"
    ( cd spa && npm run build )
    ok "SPA buildée"
  fi
}

cmd_down() {
  local pid; pid=$(pid_of_server)
  if [[ -z "$pid" ]]; then
    warn "Aucun serveur jot actif"
    return 0
  fi
  log "Stop jot (PID $pid)"
  kill "$pid" 2>/dev/null || true
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    sleep 0.2
    [[ -z "$(pid_of_server)" ]] && { ok "Arrêté"; return 0; }
  done
  warn "Toujours en vie, kill -9"
  kill -9 "$pid" 2>/dev/null || true
}

cmd_start() {
  [[ -x "$BIN" ]] || die "Binaire absent ($BIN) — relance \`build\` d'abord"
  if [[ -n "$(pid_of_server)" ]]; then
    warn "Serveur déjà actif — utilise restart pour relancer"
    cmd_status
    return 0
  fi
  local args=(serve --bind "0.0.0.0:$PORT")
  [[ "$OPEN_REG" == "1" ]] && args+=(--open-registration)
  log "Lancement : $BIN ${args[*]}"
  nohup "$BIN" "${args[@]}" >"$LOG" 2>&1 &
  disown
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    sleep 0.3
    if curl -fs "http://localhost:$PORT/health" >/dev/null 2>&1; then
      ok "Actif sur http://localhost:$PORT (logs: $LOG)"
      cmd_status
      return 0
    fi
  done
  warn "Pas de réponse /health après 3s — voir : $LOG"
  tail -n 20 "$LOG" 2>/dev/null || true
  exit 1
}

cmd_status() {
  local pid; pid=$(pid_of_server)
  if [[ -n "$pid" ]]; then
    ok "PID $pid"
    local lan_ip; lan_ip=$(ip -4 addr show 2>/dev/null | awk '/inet 192\.168\./{print $2; exit}' | cut -d/ -f1)
    echo "    local   : http://localhost:$PORT"
    [[ -n "$lan_ip" ]] && echo "    LAN     : http://$lan_ip:$PORT"
    echo "    bind    : $(ss -tlnp 2>/dev/null | awk -v p=":$PORT$" '$0 ~ p {print $4; exit}')"
    echo "    health  : $(curl -fs "http://localhost:$PORT/health" 2>/dev/null || echo '(injoignable)')"
    echo "    logs    : $LOG"
  else
    warn "Serveur arrêté"
  fi
}

cmd_logs() {
  [[ -f "$LOG" ]] || die "$LOG inexistant"
  exec tail -f "$LOG"
}

case "${1:-up}" in
  up|"")    cmd_build; cmd_down; cmd_start ;;
  build)    cmd_build ;;
  start)    cmd_start ;;
  down|stop) cmd_down ;;
  restart)  cmd_down; cmd_start ;;
  logs)     cmd_logs ;;
  status)   cmd_status ;;
  *)
    cat <<EOF
Usage: $(basename "$0") <commande>

  up | (rien)   build + down + start  (par défaut)
  build         cargo build [--release] + (optionnel) SPA
  start         lance le binaire existant
  down | stop   tue le serveur
  restart       down + start (sans rebuild)
  logs          tail -f $LOG
  status        PID + URLs + healthcheck

Vars d'env :
  JOT_PORT=$PORT
  JOT_OPEN_REGISTRATION=$OPEN_REG
  JOT_PROFILE=$PROFILE          (release|debug)
  SPA_BUILD=$SPA_BUILD             (1 = npm run build aussi)

Exemples :
  scripts/jot-server.sh                 # rebuild release + restart
  SPA_BUILD=1 scripts/jot-server.sh     # rebuild release + SPA + restart
  JOT_PROFILE=debug scripts/jot-server.sh
  scripts/jot-server.sh restart         # sans rebuild
EOF
    ;;
esac
