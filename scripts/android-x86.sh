#!/usr/bin/env bash
# Android-x86 dans QEMU/KVM, bridgé sur br0 (cf scripts/lan-bridge.sh).
# La VM décroche un bail DHCP sur 192.168.1.0/24 → vraie présence L2.
#
# Workflow :
#   1.  scripts/lan-bridge.sh up
#   2.  scripts/android-x86.sh download    # ~700 Mo
#   3.  scripts/android-x86.sh init        # crée le qcow2
#   4.  scripts/android-x86.sh install     # boot l'ISO pour installer sur disque
#   5.  scripts/android-x86.sh up          # démarre la VM installée
#   6.  scripts/android-x86.sh connect     # adb connect <ip-de-la-vm>
#   7.  scripts/android-x86.sh deploy      # build APK x86_64 + adb install

set -euo pipefail

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export PATH="$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator"
VM_DIR=${VM_DIR:-$HOME/.cache/jot/android-x86}
ISO_URL=${ISO_URL:-https://master.dl.sourceforge.net/project/android-x86/Release%209.0/android-x86_64-9.0-r2.iso}
ISO=${ISO:-$VM_DIR/android-x86.iso}
DISK=${DISK:-$VM_DIR/disk.qcow2}
DISK_SIZE=${DISK_SIZE:-16G}
RAM=${RAM:-4096}
CPUS=${CPUS:-4}
BRIDGE=${BRIDGE:-br0}
ADB=${ADB:-/opt/android-sdk/platform-tools/adb}
MAC=${MAC:-52:54:00:6a:6f:74}  # 6a 6f 74 = "jot"
ADB_PORT=${ADB_PORT:-5555}
# Profils d'écran sélectionnables au boot (PROFILE=phone|tablet, défaut phone).
# Au lieu d'éditer /grub/menu.lst sur le disque (qui exige loop/nbd côté hôte,
# absents du noyau Arch), on boot directement le kernel via QEMU -kernel/-initrd
# avec une cmdline contrôlée — le menu de choix devient un argument CLI.
PROFILE=${PROFILE:-phone}
case "$PROFILE" in
  phone)
    SCREEN_W=1080 SCREEN_H=2340 SCREEN_DPI=420  ;;
  tablet)
    SCREEN_W=1920 SCREEN_H=1200 SCREEN_DPI=240  ;;
  *)
    echo "PROFILE inconnu : $PROFILE (phone|tablet)" >&2; exit 2 ;;
esac

KERNEL=$VM_DIR/kernel
INITRD=$VM_DIR/initrd.img
APPEND=${APPEND:-"quiet root=/dev/ram0 androidboot.hardware=android_x86_64 SRC=/android-9.0-r2 video=${SCREEN_W}x${SCREEN_H}-32"}
PIDFILE=$VM_DIR/qemu.pid
LOGFILE=$VM_DIR/qemu.log

c_green=$'\033[1;32m'; c_blue=$'\033[1;34m'; c_yellow=$'\033[1;33m'; c_red=$'\033[1;31m'; c_reset=$'\033[0m'
log()  { printf '%s▶%s %s\n' "$c_blue"  "$c_reset" "$*"; }
ok()   { printf '%s✓%s %s\n' "$c_green" "$c_reset" "$*"; }
warn() { printf '%s!%s %s\n' "$c_yellow" "$c_reset" "$*" >&2; }
die()  { printf '%s✗%s %s\n' "$c_red"   "$c_reset" "$*" >&2; exit 1; }

prep_dirs() { mkdir -p "$VM_DIR"; }

require_cmd() {
  command -v "$1" >/dev/null || die "$1 introuvable — installe-le avant"
}

cmd_download() {
  prep_dirs
  require_cmd curl
  require_cmd bsdtar
  if [[ ! -s "$ISO" ]]; then
    log "Téléchargement Android-x86 9.0-r2 (~700 Mo) → $ISO"
    curl -L --fail --progress-bar -o "$ISO.part" "$ISO_URL"
    mv "$ISO.part" "$ISO"
    ok "ISO prête"
  else
    ok "ISO déjà téléchargée ($(du -h "$ISO" | cut -f1))"
  fi
  if [[ ! -s "$KERNEL" || ! -s "$INITRD" ]]; then
    log "Extraction de kernel + initrd.img depuis l'ISO"
    ( cd "$VM_DIR" && bsdtar -xf "$ISO" kernel initrd.img )
    ok "Kernel : $KERNEL"
    ok "Initrd : $INITRD"
  else
    ok "Kernel + initrd déjà extraits"
  fi
}

cmd_init() {
  prep_dirs
  require_cmd qemu-img
  if [[ -s "$DISK" ]]; then
    warn "Disque déjà présent : $DISK"
    return
  fi
  log "Création du disque qcow2 ($DISK_SIZE)"
  qemu-img create -f qcow2 "$DISK" "$DISK_SIZE" >/dev/null
  ok "Disque prêt"
}

check_bridge() {
  if ! ip -br link show "$BRIDGE" 2>/dev/null | grep -q UP; then
    die "Bridge $BRIDGE inactif — lance d'abord : scripts/lan-bridge.sh up"
  fi
  if ! grep -qE "^allow ${BRIDGE}\$" /etc/qemu/bridge.conf 2>/dev/null; then
    die "/etc/qemu/bridge.conf n'autorise pas $BRIDGE — relance scripts/lan-bridge.sh up"
  fi
}

qemu_common_args() {
  cat <<EOF
-enable-kvm
-cpu host
-smp $CPUS
-m $RAM
-machine q35,accel=kvm
-device virtio-balloon
-drive file=$DISK,if=virtio,format=qcow2,cache=writeback
-netdev bridge,id=net0,br=$BRIDGE
-device virtio-net-pci,netdev=net0,mac=$MAC
-device intel-hda
-device hda-output,audiodev=pa0
-audiodev pa,id=pa0
-vga std -global VGA.vgamem_mb=32
-display gtk,gl=off
-rtc base=localtime,clock=host
-usb -device usb-tablet
EOF
}

cmd_install() {
  prep_dirs
  [[ -s "$ISO"  ]] || die "ISO absente — scripts/android-x86.sh download"
  [[ -s "$DISK" ]] || die "Disque absent — scripts/android-x86.sh init"
  check_bridge
  log "Boot installeur (sélectionne 'Installation' dans grub puis installe sur le disque virtio)"
  # shellcheck disable=SC2046
  exec qemu-system-x86_64 $(qemu_common_args) \
    -cdrom "$ISO" \
    -boot d \
    -name "jot-android-x86 (install)"
}

cmd_up() {
  prep_dirs
  [[ -s "$DISK" ]] || die "Disque absent — fais d'abord install"
  [[ -s "$KERNEL" && -s "$INITRD" ]] || die "kernel/initrd absents — relance: scripts/android-x86.sh download"
  if [[ -s "$PIDFILE" ]] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
    warn "VM déjà en cours (PID $(cat "$PIDFILE"))"
    return
  fi
  check_bridge
  log "Démarrage de la VM — profil $PROFILE (${SCREEN_W}×${SCREEN_H} @ ${SCREEN_DPI}dpi)"
  log "kernel cmdline : $APPEND"
  # shellcheck disable=SC2046
  nohup qemu-system-x86_64 $(qemu_common_args) \
    -kernel "$KERNEL" -initrd "$INITRD" -append "$APPEND" \
    -name "jot-android-x86 ($PROFILE)" \
    -pidfile "$PIDFILE" \
    >"$LOGFILE" 2>&1 &
  disown
  ok "VM lancée — log : $LOGFILE"
  sleep 2
  cmd_status
}

cmd_down() {
  if [[ ! -s "$PIDFILE" ]]; then
    warn "Aucun pidfile"
    return
  fi
  local pid; pid=$(cat "$PIDFILE")
  if kill -0 "$pid" 2>/dev/null; then
    log "Stop QEMU (PID $pid)"
    kill "$pid" 2>/dev/null || true
    sleep 1
    kill -9 "$pid" 2>/dev/null || true
  fi
  rm -f "$PIDFILE"
  ok "VM arrêtée"
}

cmd_status() {
  echo
  if [[ -s "$PIDFILE" ]] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
    ok "VM en cours (PID $(cat "$PIDFILE"))"
  else
    warn "VM arrêtée"
  fi
  # Détecte l'IP attribuée par DHCP : on regarde la table ARP du bridge.
  local ip
  ip=$(ip neigh show 2>/dev/null | awk -v m="$MAC" 'tolower($5)==m && $1 ~ /^[0-9]+\./ {print $1; exit}')
  if [[ -n "$ip" ]]; then
    ok "IP de la VM : $ip"
    echo "    adb connect $ip:$ADB_PORT"
  else
    warn "IP non détectée (donne quelques secondes après le boot)"
  fi
}

cmd_connect() {
  command -v "$ADB" >/dev/null || die "$ADB introuvable"
  local ip; ip=$(ip neigh show 2>/dev/null | awk -v m="$MAC" 'tolower($5)==m && $1 ~ /^[0-9]+\./ {print $1; exit}')
  [[ -n "$ip" ]] || die "IP de la VM inconnue — relance après le boot complet"
  log "adb connect $ip:$ADB_PORT"
  "$ADB" connect "$ip:$ADB_PORT"
  ok "Connecté"
}

cmd_deploy() {
  command -v "$ADB" >/dev/null || die "$ADB introuvable"
  local ip; ip=$(ip neigh show 2>/dev/null | awk -v m="$MAC" 'tolower($5)==m && $1 ~ /^[0-9]+\./ {print $1; exit}')
  [[ -n "$ip" ]] || die "IP de la VM inconnue"
  ( cd "$ROOT_DIR/clients/android"
    log "flutter build apk --debug --target-platform android-x64"
    flutter build apk --debug --target-platform android-x64 ) || die "build raté"

  log "adb connect $ip:$ADB_PORT"
  "$ADB" connect "$ip:$ADB_PORT" >/dev/null
  log "adb install -r"
  "$ADB" -s "$ip:$ADB_PORT" install -r "$ROOT_DIR/clients/android/build/app/outputs/flutter-apk/app-debug.apk"
  log "Lancement de l'app"
  "$ADB" -s "$ip:$ADB_PORT" shell am start -n dev.jot.jot_mobile/dev.jot.jot_mobile.MainActivity \
    -p dev.jot.jot_mobile -c android.intent.category.LAUNCHER 1
  ok "Déployé"
}

cmd_screen() {
  command -v "$ADB" >/dev/null || die "$ADB introuvable"
  local ip; ip=$(ip neigh show 2>/dev/null | awk -v m="$MAC" 'tolower($5)==m && $1 ~ /^[0-9]+\./ {print $1; exit}')
  [[ -n "$ip" ]] || die "IP de la VM inconnue"
  "$ADB" connect "$ip:$ADB_PORT" >/dev/null
  log "Densité $SCREEN_DPI dpi + size ${SCREEN_W}×${SCREEN_H} (Galaxy S24)"
  "$ADB" -s "$ip:$ADB_PORT" shell wm size "${SCREEN_W}x${SCREEN_H}" >/dev/null
  "$ADB" -s "$ip:$ADB_PORT" shell wm density "$SCREEN_DPI" >/dev/null
  ok "Écran configuré"
}

cmd_logs() {
  command -v "$ADB" >/dev/null || die "$ADB introuvable"
  local ip; ip=$(ip neigh show 2>/dev/null | awk -v m="$MAC" 'tolower($5)==m && $1 ~ /^[0-9]+\./ {print $1; exit}')
  [[ -n "$ip" ]] || die "IP de la VM inconnue"
  "$ADB" -s "$ip:$ADB_PORT" logcat | grep --line-buffered -E "flutter|jot|\[dio\]|\[tasks\]"
}

case "${1:-status}" in
  download) cmd_download ;;
  init)     cmd_init     ;;
  install)  cmd_install  ;;
  up)       cmd_up       ;;
  down)     cmd_down     ;;
  status)   cmd_status   ;;
  connect)  cmd_connect  ;;
  deploy)   cmd_deploy   ;;
  screen)   cmd_screen   ;;
  logs)     cmd_logs     ;;
  *)
    cat <<EOF
Usage: $(basename "$0") <commande>

  download   Récupère l'ISO Android-x86 9.0-r2 (~700 Mo)
  init       Crée le disque qcow2 ($DISK_SIZE)
  install    Boot l'ISO pour installer Android sur le disque
  up         Démarre la VM (mode normal)
  down       Arrête la VM
  status     PID + IP DHCP détectée
  connect    adb connect <ip>:$ADB_PORT
  deploy     flutter build x86_64 + adb install + launch
  screen     applique ${SCREEN_W}×${SCREEN_H}@${SCREEN_DPI}dpi (wm size/density via adb)
  logs       Tail filtré sur l'app

Vars d'env :
  PROFILE=$PROFILE       phone (1080×2340@420dpi) | tablet (1920×1200@240dpi)
  VM_DIR=$VM_DIR
  BRIDGE=$BRIDGE
  RAM=$RAM CPUS=$CPUS DISK_SIZE=$DISK_SIZE

Exemples :
  PROFILE=phone  scripts/android-x86.sh up   # mode téléphone (par défaut)
  PROFILE=tablet scripts/android-x86.sh up   # mode tablette
EOF
    ;;
esac
