#!/usr/bin/env bash
# Bootstrap a fresh Arch Linux dev box for jot's Android (Flutter + Rust FFI).
#
# What it does:
#   - Installs JDK 17, Android SDK, NDK, CMake, system-image, Flutter, scrcpy
#   - Creates the android-sdk group, gives the current user write access
#   - Appends ANDROID_HOME / PATH exports to ~/.bashrc (idempotent)
#   - Accepts SDK licenses and creates the `jot-test` AVD (Pixel 6 / API 36)
#
# Idempotent: safe to re-run; `--needed` and `--install` skip what already exists.

set -euo pipefail

if [[ "${EUID}" -eq 0 ]]; then
  echo "Run as your normal user, not root. sudo is invoked internally." >&2
  exit 1
fi

if ! command -v pacman >/dev/null; then
  echo "This script targets Arch Linux (pacman/yay required)." >&2
  exit 1
fi

AUR_HELPER=""
for c in yay paru; do
  if command -v "$c" >/dev/null; then AUR_HELPER="$c"; break; fi
done
if [[ -z "$AUR_HELPER" ]]; then
  echo "Need an AUR helper (yay or paru). Install one first." >&2
  exit 1
fi

ANDROID_HOME=/opt/android-sdk
AVD_NAME=jot-test
SYS_IMAGE="system-images;android-36;google_apis;x86_64"
PLATFORM_API="36"  # AVD platform; we also install 34 for plugins that pin it
NDK_VERSION="28.2.13676358"
CMAKE_VERSION="3.22.1"

step() { printf "\n\033[1;34m▶ %s\033[0m\n" "$*"; }

step "JDK 17 (official repo)"
sudo pacman -S --noconfirm --needed jdk17-openjdk
sudo archlinux-java set java-17-openjdk

step "Android SDK + Flutter + scrcpy (AUR + official)"
"$AUR_HELPER" -S --noconfirm --needed --answerclean N --answerdiff N \
  android-sdk \
  android-sdk-cmdline-tools-latest \
  android-sdk-platform-tools \
  android-emulator \
  android-platform \
  flutter
sudo pacman -S --noconfirm --needed scrcpy

step "android-sdk group + write permissions on $ANDROID_HOME"
getent group android-sdk >/dev/null || sudo groupadd android-sdk
sudo gpasswd -a "$USER" android-sdk >/dev/null
sudo chgrp -R android-sdk "$ANDROID_HOME"
sudo chmod -R g+w "$ANDROID_HOME"
sudo find "$ANDROID_HOME" -type d -exec chmod g+s {} +

# Flutter from AUR is installed in /usr/lib/flutter as root — Kotlin daemon
# needs to write its session file inside the SDK. Hand ownership to the user.
if [[ -d /usr/lib/flutter ]]; then
  sudo chown -R "$USER:$USER" /usr/lib/flutter
fi

step "~/.bashrc env exports"
if ! grep -q "ANDROID_HOME" "$HOME/.bashrc" 2>/dev/null; then
  cat >> "$HOME/.bashrc" <<'EOF'

# Android SDK + Flutter (added by scripts/setup-android-dev.sh)
export ANDROID_HOME=/opt/android-sdk
export ANDROID_SDK_ROOT=$ANDROID_HOME
export PATH=$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator
EOF
  echo "  → appended"
else
  echo "  → already present, skipping"
fi

export PATH="$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator"

step "Accept SDK licenses"
sg android-sdk -c "yes | sdkmanager --licenses" >/dev/null

step "Install SDK components (platforms, build-tools, NDK, CMake, system image)"
sg android-sdk -c "sdkmanager --install \
  'platforms;android-${PLATFORM_API}' \
  'build-tools;${PLATFORM_API}.0.0' \
  'platforms;android-34' \
  'build-tools;34.0.0' \
  'ndk;${NDK_VERSION}' \
  'cmake;${CMAKE_VERSION}' \
  '${SYS_IMAGE}'"

step "Create AVD '${AVD_NAME}' (if missing)"
if sg android-sdk -c "emulator -list-avds" | grep -qx "$AVD_NAME"; then
  echo "  → AVD '$AVD_NAME' already exists"
else
  echo "no" | sg android-sdk -c \
    "avdmanager create avd -n '$AVD_NAME' -k '$SYS_IMAGE' -d pixel_6 --force"
fi

step "Done"
cat <<EOF

Next:
  # open a fresh shell (or: source ~/.bashrc) so the new group + PATH take effect
  scripts/mobile-emulator.sh up         # boot the emulator + scrcpy window
  scripts/mobile-emulator.sh deploy     # build the debug APK and install it
  scripts/mobile-emulator.sh down       # stop emulator + scrcpy

Tip: the emulator runs headless (its Qt Wayland plugin is missing in the AUR
build). scrcpy mirrors the screen and forwards keyboard/mouse/touch.
EOF
