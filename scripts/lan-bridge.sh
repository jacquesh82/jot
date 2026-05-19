#!/usr/bin/env bash
# Convert `enp5s0` into a slave of bridge `br0` via NetworkManager so QEMU
# guests get a real DHCP lease on 192.168.1.0/24. Keeps `eno1` untouched so
# the host stays reachable even if the bridge migration fails.
#
# Companion of scripts/android-x86.sh (Android-x86 in QEMU with true L2).

set -euo pipefail

LAN_IF=${LAN_IF:-enp5s0}
BRIDGE=${BRIDGE:-br0}
SLAVE_CON="${BRIDGE}-slave-${LAN_IF}"
BRIDGE_CONF=/etc/qemu/bridge.conf

c_green=$'\033[1;32m'; c_blue=$'\033[1;34m'; c_yellow=$'\033[1;33m'; c_red=$'\033[1;31m'; c_reset=$'\033[0m'
log()  { printf '%s▶%s %s\n' "$c_blue"  "$c_reset" "$*"; }
ok()   { printf '%s✓%s %s\n' "$c_green" "$c_reset" "$*"; }
warn() { printf '%s!%s %s\n' "$c_yellow" "$c_reset" "$*" >&2; }
die()  { printf '%s✗%s %s\n' "$c_red"   "$c_reset" "$*" >&2; exit 1; }

require_root() {
  if [[ $EUID -ne 0 ]]; then
    log "sudo requis pour modifier NetworkManager"
    exec sudo -E "$0" "$@"
  fi
}

cmd_up() {
  require_root "$@"
  command -v nmcli >/dev/null || die "nmcli introuvable"
  command -v iptables >/dev/null || die "iptables introuvable"

  log "Préparation du bridge $BRIDGE sur $LAN_IF (eno1 reste intact)"

  # Bridge connection — DHCP du routeur LAN.
  if ! nmcli -t -f NAME con show | grep -qx "$BRIDGE"; then
    nmcli con add type bridge ifname "$BRIDGE" con-name "$BRIDGE" \
      bridge.stp no ipv4.method auto ipv6.method auto autoconnect yes
    ok "Profil bridge $BRIDGE créé"
  else
    ok "Profil bridge $BRIDGE déjà présent"
  fi

  # Désactiver l'ancienne connexion sur $LAN_IF si elle existe (sauf si elle
  # est déjà notre slave).
  local current
  current=$(nmcli -t -f GENERAL.CONNECTION device show "$LAN_IF" 2>/dev/null | awk -F: '{print $2}' || true)
  if [[ -n "$current" && "$current" != "$SLAVE_CON" ]]; then
    log "Désactivation de l'ancienne connexion '$current' sur $LAN_IF"
    nmcli con down "$current" 2>/dev/null || true
  fi

  # Slave connection.
  if ! nmcli -t -f NAME con show | grep -qx "$SLAVE_CON"; then
    nmcli con add type ethernet ifname "$LAN_IF" con-name "$SLAVE_CON" \
      master "$BRIDGE" slave-type bridge autoconnect yes
    ok "Profil slave $SLAVE_CON créé"
  fi

  nmcli con up "$SLAVE_CON" >/dev/null
  nmcli con up "$BRIDGE" >/dev/null
  ok "Bridge actif"

  # /etc/qemu/bridge.conf — autoriser le helper SUID à brancher des taps.
  install -d -m 755 "$(dirname "$BRIDGE_CONF")"
  if ! grep -qE "^allow ${BRIDGE}\$" "$BRIDGE_CONF" 2>/dev/null; then
    echo "allow $BRIDGE" >> "$BRIDGE_CONF"
    ok "$BRIDGE_CONF : ajout de 'allow $BRIDGE'"
  fi

  cmd_status
}

cmd_down() {
  require_root "$@"
  log "Restauration : sortir $LAN_IF du bridge"
  nmcli con down "$SLAVE_CON" 2>/dev/null || true
  nmcli con delete "$SLAVE_CON" 2>/dev/null || true
  nmcli con down "$BRIDGE" 2>/dev/null || true
  nmcli con delete "$BRIDGE" 2>/dev/null || true
  # Reconnecter $LAN_IF avec un profil DHCP simple si plus rien.
  if ! nmcli -t -f NAME con show --active | grep -q .; then
    warn "Aucune connexion active — création d'un profil DHCP de secours sur $LAN_IF"
    nmcli con add type ethernet ifname "$LAN_IF" con-name "fallback-$LAN_IF" \
      ipv4.method auto autoconnect yes >/dev/null
    nmcli con up "fallback-$LAN_IF" >/dev/null
  fi
  ok "Bridge retiré"
}

cmd_status() {
  echo
  log "État réseau"
  ip -br addr show "$BRIDGE" 2>/dev/null || warn "$BRIDGE absent"
  ip -br addr show "$LAN_IF"
  echo
  log "Connexions NM"
  nmcli -t -f NAME,TYPE,DEVICE con show --active | column -t -s:
  echo
  if [[ -r "$BRIDGE_CONF" ]]; then
    log "$BRIDGE_CONF"
    cat "$BRIDGE_CONF"
  fi
}

case "${1:-up}" in
  up)     cmd_up "$@"   ;;
  down)   cmd_down "$@" ;;
  status) cmd_status    ;;
  *)
    cat <<EOF
Usage: $(basename "$0") [up|down|status]

  up      Bridge enp5s0 → br0, autorise qemu-bridge-helper sur br0
  down    Retire le bridge, recrée un profil DHCP simple sur enp5s0
  status  Affiche l'état actuel

Vars d'env :
  LAN_IF=$LAN_IF
  BRIDGE=$BRIDGE
EOF
    ;;
esac
