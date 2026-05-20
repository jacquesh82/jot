#!/usr/bin/env bash
# Build the Android debug APK from clients/android/.
# Requires Flutter SDK and the Android SDK (ANDROID_HOME or local.properties).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"
ANDROID_DIR="$ROOT/clients/android"

if ! command -v flutter &>/dev/null; then
  echo ">> flutter not found in PATH — skipping Android build" >&2
  exit 0
fi

# Honour the SDK path written by `flutter doctor` if env is missing.
if [[ -z "${ANDROID_HOME:-}" ]] && [[ -f "$ANDROID_DIR/android/local.properties" ]]; then
  SDK_DIR="$(grep -E '^sdk\.dir=' "$ANDROID_DIR/android/local.properties" | cut -d= -f2-)"
  [[ -n "$SDK_DIR" ]] && export ANDROID_HOME="$SDK_DIR"
fi

echo ">> Building Android debug APK"
cd "$ANDROID_DIR"
flutter pub get
flutter build apk --debug

APK_SRC="$ANDROID_DIR/build/app/outputs/flutter-apk/app-debug.apk"
APK_DST="$DIST/jot-android-debug.apk"
mkdir -p "$DIST"
cp "$APK_SRC" "$APK_DST"
echo ">> Output: $APK_DST"
