#!/usr/bin/env bash
# Drive the local Android emulator for jot's Flutter app.
#
# Subcommands:
#   up       Start the AVD (headless) + scrcpy mirror window
#   deploy   Build the debug APK, install it on the running emulator, launch it
#   logs     Tail Flutter/jot logs from the emulator
#   down     Kill scrcpy and the emulator
#   status   Show emulator + app state
#
# Assumes scripts/setup-android-dev.sh has been run on this machine.

set -euo pipefail

ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export ANDROID_HOME
export PATH="$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator"

AVD_NAME="${JOT_AVD:-jot-test}"
DEVICE_SERIAL="${JOT_EMULATOR_SERIAL:-emulator-5554}"
APP_ID="dev.jot.jot_mobile"
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MOBILE_DIR="$REPO_ROOT/clients/android"
EMU_LOG="/tmp/jot-emulator.log"
SCRCPY_LOG="/tmp/jot-scrcpy.log"

die() { echo "✗ $*" >&2; exit 1; }
info() { printf "\033[1;34m▶\033[0m %s\n" "$*"; }
ok()   { printf "\033[1;32m✓\033[0m %s\n" "$*"; }

require_avd() {
  emulator -list-avds 2>/dev/null | grep -qx "$AVD_NAME" \
    || die "AVD '$AVD_NAME' not found. Run scripts/setup-android-dev.sh first."
}

emulator_pid() {
  pgrep -f "qemu-system-x86_64.* -avd $AVD_NAME" | head -1 || true
}

wait_boot() {
  info "Waiting for Android to finish booting…"
  until adb -s "$DEVICE_SERIAL" shell getprop sys.boot_completed 2>/dev/null | grep -q 1; do
    sleep 3
  done
  ok "emulator booted"
}

cmd_up() {
  require_avd
  if [[ -n "$(emulator_pid)" ]]; then
    ok "emulator already running (PID $(emulator_pid))"
  else
    info "Starting $AVD_NAME (headless, QT_QPA_PLATFORM=xcb)…"
    # The AUR `android-emulator` package ships without the Qt Wayland plugin,
    # so we force xcb and call the binary directly to avoid the /usr/bin shim
    # resetting env. -no-window keeps it pure-CPU/GPU compute; scrcpy gives
    # the UI.
    nohup env QT_QPA_PLATFORM=xcb "$ANDROID_HOME/emulator/emulator" \
      -avd "$AVD_NAME" -no-window -no-snapshot-save -no-boot-anim -no-metrics \
      -gpu swiftshader_indirect \
      >"$EMU_LOG" 2>&1 &
    sleep 3
  fi
  wait_boot

  if pgrep -f "scrcpy.* $DEVICE_SERIAL" >/dev/null; then
    ok "scrcpy already attached"
  else
    info "Launching scrcpy mirror window…"
    nohup scrcpy -s "$DEVICE_SERIAL" --window-title="jot — $DEVICE_SERIAL" \
      >"$SCRCPY_LOG" 2>&1 &
    ok "scrcpy started (logs: $SCRCPY_LOG)"
  fi
}

cmd_deploy() {
  [[ -d "$MOBILE_DIR" ]] || die "clients/android/ not found at $MOBILE_DIR"

  # Generate android/ scaffolding if missing (it's gitignored).
  if [[ ! -d "$MOBILE_DIR/android" ]]; then
    info "Generating android/ scaffolding…"
    (cd "$MOBILE_DIR" && flutter create . \
      --project-name jot_mobile --org dev.jot --platforms android >/dev/null)
  fi

  info "flutter pub get"
  (cd "$MOBILE_DIR" && flutter pub get >/dev/null)

  info "flutter build apk --debug"
  (cd "$MOBILE_DIR" && flutter build apk --debug)
  APK="$MOBILE_DIR/build/app/outputs/flutter-apk/app-debug.apk"
  [[ -f "$APK" ]] || die "APK not produced at $APK"
  ok "APK built ($(du -h "$APK" | cut -f1))"

  if ! adb devices | grep -q "^$DEVICE_SERIAL\s"; then
    die "Emulator $DEVICE_SERIAL not running. Run: $0 up"
  fi

  info "Installing on $DEVICE_SERIAL"
  adb -s "$DEVICE_SERIAL" install -r "$APK" | tail -1

  info "Launching $APP_ID"
  adb -s "$DEVICE_SERIAL" shell monkey -p "$APP_ID" \
    -c android.intent.category.LAUNCHER 1 >/dev/null
  ok "deployed"
}

cmd_logs() {
  adb -s "$DEVICE_SERIAL" logcat -v time \
    flutter:V "$APP_ID":V '*:E'
}

cmd_down() {
  pkill -f "scrcpy.* $DEVICE_SERIAL" 2>/dev/null && ok "scrcpy stopped" || true
  if [[ -n "$(emulator_pid)" ]]; then
    adb -s "$DEVICE_SERIAL" emu kill 2>/dev/null || true
    sleep 2
    if [[ -n "$(emulator_pid)" ]]; then
      kill "$(emulator_pid)" 2>/dev/null || true
    fi
    ok "emulator stopped"
  else
    info "emulator was not running"
  fi
}

cmd_status() {
  if [[ -n "$(emulator_pid)" ]]; then
    ok "emulator: running (PID $(emulator_pid))"
  else
    echo "emulator: stopped"
  fi
  if pgrep -f "scrcpy.* $DEVICE_SERIAL" >/dev/null; then
    ok "scrcpy:   running"
  else
    echo "scrcpy:   stopped"
  fi
  adb devices | grep -E "^$DEVICE_SERIAL\s" || echo "adb:      $DEVICE_SERIAL not visible"
  if adb -s "$DEVICE_SERIAL" shell pm list packages 2>/dev/null | grep -q "$APP_ID"; then
    ok "app:      $APP_ID installed"
  else
    echo "app:      $APP_ID not installed"
  fi
}

case "${1:-}" in
  up)     cmd_up ;;
  deploy) cmd_deploy ;;
  logs)   cmd_logs ;;
  down)   cmd_down ;;
  status) cmd_status ;;
  *) cat <<EOF
Usage: $(basename "$0") {up|deploy|logs|down|status}

  up       Boot the AVD '$AVD_NAME' (headless) + scrcpy window
  deploy   flutter build apk --debug → install → launch $APP_ID
  logs     Tail filtered logcat for the running app
  down     Kill scrcpy and the emulator cleanly
  status   Show emulator + scrcpy + app state

Env overrides: JOT_AVD, JOT_EMULATOR_SERIAL
EOF
    exit 1 ;;
esac
