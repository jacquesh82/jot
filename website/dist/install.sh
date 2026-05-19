#!/bin/sh
# jot installer — Linux & macOS
#
# Usage:
#   curl -fsSL jot.mindlog.today/install.sh | sh
#   curl -fsSL jot.mindlog.today/install.sh | sh -s -- --version v0.1.0
#   curl -fsSL jot.mindlog.today/install.sh | sh -s -- --dir /usr/local/bin
#
# Env vars:
#   JOT_VERSION   release tag to install (default: latest)
#   JOT_INSTALL_DIR  install dir (default: first writable of ~/.local/bin, /usr/local/bin)
#   JOT_REPO      repo slug (default: jacquesh82/jot)
#   JOT_NO_MODIFY_PATH  if set, skip PATH hint

set -eu

REPO="${JOT_REPO:-jacquesh82/jot}"
VERSION="${JOT_VERSION:-latest}"
INSTALL_DIR="${JOT_INSTALL_DIR:-}"
BIN_NAME="jot"

# ── Output helpers (color if tty) ────────────────────────────────────────────
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  C_BOLD=$(printf '\033[1m'); C_DIM=$(printf '\033[2m'); C_RED=$(printf '\033[31m')
  C_GREEN=$(printf '\033[32m'); C_YELLOW=$(printf '\033[33m'); C_BLUE=$(printf '\033[34m')
  C_RESET=$(printf '\033[0m')
else
  C_BOLD=""; C_DIM=""; C_RED=""; C_GREEN=""; C_YELLOW=""; C_BLUE=""; C_RESET=""
fi

info()  { printf '%s>%s %s\n'      "$C_BLUE"  "$C_RESET" "$*"; }
ok()    { printf '%s✓%s %s\n'      "$C_GREEN" "$C_RESET" "$*"; }
warn()  { printf '%s!%s %s\n'      "$C_YELLOW" "$C_RESET" "$*" >&2; }
fail()  { printf '%serror:%s %s\n' "$C_RED" "$C_RESET" "$*" >&2; exit 1; }

# ── Parse args ────────────────────────────────────────────────────────────────
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:-}"; shift 2 ;;
    --version=*) VERSION="${1#*=}"; shift ;;
    --dir) INSTALL_DIR="${2:-}"; shift 2 ;;
    --dir=*) INSTALL_DIR="${1#*=}"; shift ;;
    -h|--help)
      cat <<EOF
jot installer

usage: install.sh [--version <tag>] [--dir <path>]

options:
  --version <tag>   install a specific release tag (default: latest)
  --dir     <path>  install dir (default: ~/.local/bin or /usr/local/bin)
  -h, --help        show this help
EOF
      exit 0 ;;
    *) fail "unknown arg: $1 (try --help)" ;;
  esac
done

# ── Detect OS ────────────────────────────────────────────────────────────────
detect_os() {
  uname_s=$(uname -s 2>/dev/null || echo unknown)
  case "$uname_s" in
    Linux)  echo linux  ;;
    Darwin) echo macos  ;;
    *)      echo "unsupported os: $uname_s" >&2; return 1 ;;
  esac
}

# ── Detect arch ──────────────────────────────────────────────────────────────
detect_arch() {
  uname_m=$(uname -m 2>/dev/null || echo unknown)
  case "$uname_m" in
    x86_64|amd64)   echo x86_64 ;;
    aarch64|arm64)  echo aarch64 ;;
    armv7l|armv7)   echo armv7   ;;
    *) echo "unsupported arch: $uname_m" >&2; return 1 ;;
  esac
}

# ── Detect libc (musl vs glibc) ──────────────────────────────────────────────
# Currently the release ships musl static binaries on Linux, so libc detection
# is informational — kept for future variants.
detect_libc() {
  if [ -f /etc/alpine-release ]; then echo musl; return; fi
  if command -v ldd >/dev/null 2>&1 && ldd --version 2>&1 | grep -qi musl; then
    echo musl; return
  fi
  echo gnu
}

# ── HTTP client (curl or wget) ───────────────────────────────────────────────
http_get() {
  url="$1"; out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl --fail --location --progress-bar --output "$out" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget --quiet --show-progress -O "$out" "$url"
  else
    fail "neither curl nor wget found — install one and retry"
  fi
}

http_get_text() {
  url="$1"
  if command -v curl >/dev/null 2>&1; then
    curl --fail --silent --location "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget --quiet -O- "$url"
  else
    fail "neither curl nor wget found — install one and retry"
  fi
}

# ── Resolve latest version from GitHub API ───────────────────────────────────
resolve_version() {
  if [ "$VERSION" != "latest" ]; then echo "$VERSION"; return; fi
  api="https://api.github.com/repos/$REPO/releases/latest"
  tag=$(http_get_text "$api" 2>/dev/null \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    | head -n1)
  [ -n "$tag" ] || fail "could not resolve latest version from $api"
  echo "$tag"
}

# ── Pick install dir ─────────────────────────────────────────────────────────
pick_install_dir() {
  if [ -n "$INSTALL_DIR" ]; then echo "$INSTALL_DIR"; return; fi
  for d in "$HOME/.local/bin" "/usr/local/bin"; do
    if [ -d "$d" ] && [ -w "$d" ]; then echo "$d"; return; fi
    if [ ! -d "$d" ] && mkdir -p "$d" 2>/dev/null; then echo "$d"; return; fi
  done
  # last resort: ~/.local/bin (will try to create on install)
  echo "$HOME/.local/bin"
}

# ── PATH hint ────────────────────────────────────────────────────────────────
print_path_hint() {
  dir="$1"
  case ":$PATH:" in *":$dir:"*) return ;; esac
  [ -n "${JOT_NO_MODIFY_PATH:-}" ] && return

  warn "$dir is not in your PATH."
  shell_name=$(basename "${SHELL:-sh}")
  case "$shell_name" in
    bash) rc="$HOME/.bashrc" ;;
    zsh)  rc="$HOME/.zshrc"  ;;
    fish) rc="$HOME/.config/fish/config.fish" ;;
    *)    rc="$HOME/.profile" ;;
  esac
  case "$shell_name" in
    fish)
      printf '   add it with:\n     %sset -U fish_user_paths %s $fish_user_paths%s\n' "$C_DIM" "$dir" "$C_RESET" >&2
      ;;
    *)
      printf '   add it with:\n     %secho '\''export PATH="%s:$PATH"'\'' >> %s%s\n' "$C_DIM" "$dir" "$rc" "$C_RESET" >&2
      ;;
  esac
}

# ── Main ─────────────────────────────────────────────────────────────────────
OS=$(detect_os) || fail "could not detect OS"
ARCH=$(detect_arch) || fail "could not detect architecture"
LIBC=$(detect_libc)

info "detected: $C_BOLD$OS/$ARCH$C_RESET (libc=$LIBC)"

VERSION=$(resolve_version)
info "version:  $C_BOLD$VERSION$C_RESET"

# Map (OS, ARCH) → asset name (mirrors scripts/build-*.sh and GitHub releases)
case "$OS-$ARCH" in
  linux-x86_64)   ASSET="jot-linux-x86_64" ;;
  linux-aarch64)  ASSET="jot-linux-aarch64" ;;
  macos-aarch64)  ASSET="jot-macos-aarch64" ;;
  macos-x86_64)   ASSET="jot-macos-x86_64" ;;
  *) fail "no prebuilt binary for $OS-$ARCH — try building from source:
       git clone https://github.com/$REPO && cd jot && cargo build --release -p cli" ;;
esac

URL="https://github.com/$REPO/releases/download/$VERSION/$ASSET"
INSTALL_DIR=$(pick_install_dir)

info "asset:    $C_BOLD$ASSET$C_RESET"
info "target:   $C_BOLD$INSTALL_DIR/$BIN_NAME$C_RESET"

# Pre-flight: ensure we can write
mkdir -p "$INSTALL_DIR" 2>/dev/null || fail "cannot create $INSTALL_DIR"

# Download to a temp file then move atomically
TMP=$(mktemp 2>/dev/null || mktemp -t jot-install)
trap 'rm -f "$TMP"' EXIT INT TERM

info "downloading $URL"
http_get "$URL" "$TMP" || fail "download failed (asset may not exist for $VERSION)"

# Verify it's not an HTML 404
if head -c 5 "$TMP" | grep -q '<'; then
  fail "downloaded file looks like HTML (asset missing for $OS-$ARCH at $VERSION)"
fi

chmod +x "$TMP"

# Move into place — sudo if needed
if [ -w "$INSTALL_DIR" ]; then
  mv "$TMP" "$INSTALL_DIR/$BIN_NAME"
else
  warn "$INSTALL_DIR is not writable, attempting sudo"
  command -v sudo >/dev/null 2>&1 || fail "no sudo available and $INSTALL_DIR not writable"
  sudo mv "$TMP" "$INSTALL_DIR/$BIN_NAME"
  sudo chmod +x "$INSTALL_DIR/$BIN_NAME"
fi
trap - EXIT INT TERM

ok "installed $C_BOLD$BIN_NAME $VERSION$C_RESET → $INSTALL_DIR/$BIN_NAME"

# Smoke test if in PATH
if command -v "$BIN_NAME" >/dev/null 2>&1; then
  installed=$(command -v "$BIN_NAME")
  if [ "$installed" = "$INSTALL_DIR/$BIN_NAME" ]; then
    ok "$BIN_NAME is on PATH"
  else
    warn "another '$BIN_NAME' is shadowing yours at $installed"
  fi
else
  print_path_hint "$INSTALL_DIR"
fi

printf '\n%s$%s %sjot serve%s    %s# start the server\n' "$C_DIM" "$C_RESET" "$C_BOLD" "$C_RESET" "$C_DIM"
printf '%s$%s %sjot tui%s      %s# interactive TUI\n'    "$C_DIM" "$C_RESET" "$C_BOLD" "$C_RESET" "$C_DIM"
printf '%s$%s %sjot --help%s%s\n\n'                       "$C_DIM" "$C_RESET" "$C_BOLD" "$C_RESET" "$C_RESET"
