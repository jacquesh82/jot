#!/usr/bin/env bash
# Expose the Android emulator and jot server to the local LAN (192.168.1.0/24)
# via DNAT on `enp5s0`. Does NOT bridge — keeps the AVD safely behind QEMU's
# user-mode NAT but makes its services reachable from sibling machines.
#
# Idempotent: re-running is safe. Revert with `./lan-expose.sh down`.

set -euo pipefail

ADB=${ADB:-/opt/android-sdk/platform-tools/adb}
LAN_IF=${LAN_IF:-enp5s0}
ADB_PORT=${ADB_PORT:-5555}

c_green=$'\033[1;32m'; c_blue=$'\033[1;34m'; c_yellow=$'\033[1;33m'; c_reset=$'\033[0m'
log()  { printf '%s▶%s %s\n' "$c_blue"  "$c_reset" "$*"; }
ok()   { printf '%s✓%s %s\n' "$c_green" "$c_reset" "$*"; }
warn() { printf '%s!%s %s\n' "$c_yellow" "$c_reset" "$*" >&2; }

require_root() {
  if [[ $EUID -ne 0 ]]; then
    log "sudo requis pour modifier iptables"
    exec sudo -E "$0" "$@"
  fi
}

cmd_up() {
  require_root "$@"
  log "DNAT $LAN_IF:$ADB_PORT → 127.0.0.1:$ADB_PORT (adb)"
  iptables -t nat -C PREROUTING -i "$LAN_IF" -p tcp --dport "$ADB_PORT" \
      -j REDIRECT --to-port "$ADB_PORT" 2>/dev/null \
    || iptables -t nat -A PREROUTING -i "$LAN_IF" -p tcp --dport "$ADB_PORT" \
        -j REDIRECT --to-port "$ADB_PORT"

  log "ouvrir le port en INPUT"
  iptables -C INPUT -i "$LAN_IF" -p tcp --dport "$ADB_PORT" -j ACCEPT 2>/dev/null \
    || iptables -A INPUT -i "$LAN_IF" -p tcp --dport "$ADB_PORT" -j ACCEPT

  # jot server: déjà sur 0.0.0.0:3000 — laisser INPUT ouvert
  iptables -C INPUT -i "$LAN_IF" -p tcp --dport 3000 -j ACCEPT 2>/dev/null \
    || iptables -A INPUT -i "$LAN_IF" -p tcp --dport 3000 -j ACCEPT

  ok "Règles posées"
  cmd_status
}

cmd_down() {
  require_root "$@"
  log "Suppression des règles"
  iptables -t nat -D PREROUTING -i "$LAN_IF" -p tcp --dport "$ADB_PORT" \
      -j REDIRECT --to-port "$ADB_PORT" 2>/dev/null || true
  iptables -D INPUT -i "$LAN_IF" -p tcp --dport "$ADB_PORT" -j ACCEPT 2>/dev/null || true
  iptables -D INPUT -i "$LAN_IF" -p tcp --dport 3000 -j ACCEPT 2>/dev/null || true
  ok "OK"
}

cmd_status() {
  local lan_ip
  lan_ip=$(ip -4 addr show "$LAN_IF" | awk '/inet /{print $2}' | cut -d/ -f1 | head -1)
  echo
  log "État actuel"
  iptables -t nat -S PREROUTING | grep -E "$LAN_IF.*$ADB_PORT" || warn "DNAT adb absent"
  iptables -S INPUT | grep -E "$LAN_IF.*(3000|$ADB_PORT)" || true
  echo
  ok "Sur le LAN : autres machines peuvent désormais :"
  echo "    jot server   → http://${lan_ip:-192.168.1.111}:3000"
  echo "    adb emulator → adb connect ${lan_ip:-192.168.1.111}:$ADB_PORT"
}

cmd_adb_tcp() {
  log "Active adb over TCP/$ADB_PORT dans l'émulateur"
  "$ADB" tcpip "$ADB_PORT"
  ok "adb prêt — depuis un autre poste : adb connect $(ip -4 addr show "$LAN_IF" | awk '/inet /{print $2}' | cut -d/ -f1 | head -1):$ADB_PORT"
}

case "${1:-up}" in
  up)       cmd_up "$@"      ;;
  down)     cmd_down "$@"    ;;
  status)   cmd_status       ;;
  adb-tcp)  cmd_adb_tcp      ;;
  *)
    cat <<EOF
Usage: $(basename "$0") [up|down|status|adb-tcp]

  up        Pose les règles DNAT/ACCEPT pour adb (5555) et jot (3000) sur $LAN_IF (défaut)
  down      Retire ces règles
  status    Affiche les règles actives et les URLs LAN
  adb-tcp   Active adb-over-TCP côté émulateur (pas root)

Vars d'env :
  LAN_IF=$LAN_IF       interface LAN à exposer
  ADB_PORT=$ADB_PORT   port adb à mapper
EOF
    ;;
esac
