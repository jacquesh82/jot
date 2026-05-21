#!/bin/sh
# jot installer — Linux & macOS
#
# Usage:
#   curl -fsSL jot.mindlog.today/install.sh | sh
#   curl -fsSL jot.mindlog.today/install.sh | sh -s -- --version v0.1.0
#   curl -fsSL jot.mindlog.today/install.sh | sh -s -- --dir /usr/local/bin
#   curl -fsSL jot.mindlog.today/install.sh | sh -s -- --component all
#   curl -fsSL jot.mindlog.today/install.sh | sh -s -- --component server
#
# Components:
#   cli      jot CLI/TUI (default)
#   server   jot-server daemon
#   mcp      jot-mcp stdio bridge (for Claude Desktop/Code)
#   all      all three
#
# Env vars:
#   JOT_VERSION       release tag to install from GitHub (default: latest from website)
#   JOT_INSTALL_DIR   install dir (default: first writable of ~/.local/bin, /usr/local/bin)
#   JOT_COMPONENT     same as --component (default: cli)
#   JOT_REPO          repo slug (default: jacquesh82/jot) — only used when --version is set
#   JOT_BASE_URL      override download base (default: https://jot.mindlog.today/downloads)
#   JOT_NO_MODIFY_PATH  if set, skip PATH hint

set -eu

REPO="${JOT_REPO:-jacquesh82/jot}"
VERSION="${JOT_VERSION:-latest}"
INSTALL_DIR="${JOT_INSTALL_DIR:-}"
COMPONENT="${JOT_COMPONENT:-cli}"
BASE_URL="${JOT_BASE_URL:-https://jot.mindlog.today/downloads}"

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
    --component) COMPONENT="${2:-}"; shift 2 ;;
    --component=*) COMPONENT="${1#*=}"; shift ;;
    -h|--help)
      cat <<EOF
jot installer

usage: install.sh [--version <tag>] [--dir <path>] [--component <name>]

options:
  --version   <tag>   install a specific release tag (default: latest)
  --dir       <path>  install dir (default: ~/.local/bin or /usr/local/bin)
  --component <name>  cli (default) | server | mcp | all
  -h, --help          show this help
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

# ── Resolve version ──────────────────────────────────────────────────────────
# Default: keep "latest" sentinel — install_one() will fetch from $BASE_URL.
# If user passed --version, honor that and download from GitHub releases.
resolve_version() {
  echo "$VERSION"
}

# ── Pick install dir ─────────────────────────────────────────────────────────
pick_install_dir() {
  if [ -n "$INSTALL_DIR" ]; then echo "$INSTALL_DIR"; return; fi
  for d in "$HOME/.local/bin" "/usr/local/bin"; do
    if [ -d "$d" ] && [ -w "$d" ]; then echo "$d"; return; fi
    if [ ! -d "$d" ] && mkdir -p "$d" 2>/dev/null; then echo "$d"; return; fi
  done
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

# ── Expand component selection to a list of (asset_prefix bin_name) pairs ───
# Echoes one entry per line: "<asset_prefix> <bin_name>"
expand_components() {
  comp="$1"
  case "$comp" in
    cli)    printf 'jot jot\n' ;;
    server) printf 'jot-server jot-server\n' ;;
    mcp)    printf 'jot-mcp jot-mcp\n' ;;
    all)    printf 'jot jot\njot-server jot-server\njot-mcp jot-mcp\n' ;;
    *) fail "unknown component: $comp (cli|server|mcp|all)" ;;
  esac
}

install_one() {
  asset_prefix="$1"
  bin_name="$2"
  os="$3"
  arch="$4"
  version="$5"
  install_dir="$6"

  case "$os-$arch" in
    linux-x86_64|linux-aarch64|macos-x86_64|macos-aarch64) ;;
    *) fail "no prebuilt binary for $os-$arch — try building from source:
       git clone https://github.com/$REPO && cd jot && cargo build --release -p cli -p jot-server -p jot-mcp-stdio" ;;
  esac

  asset="${asset_prefix}-${os}-${arch}"
  if [ "$version" = "latest" ]; then
    url="$BASE_URL/$asset"
  else
    url="https://github.com/$REPO/releases/download/$version/$asset"
  fi

  info "asset:    $C_BOLD$asset$C_RESET"
  info "target:   $C_BOLD$install_dir/$bin_name$C_RESET"

  tmp=$(mktemp 2>/dev/null || mktemp -t jot-install)
  trap 'rm -f "$tmp"' EXIT INT TERM

  info "downloading $url"
  http_get "$url" "$tmp" || fail "download failed (asset may not exist for $version)"

  if head -c 5 "$tmp" | grep -q '<'; then
    fail "downloaded file looks like HTML (asset missing for $os-$arch at $version)"
  fi

  chmod +x "$tmp"

  if [ -w "$install_dir" ]; then
    mv "$tmp" "$install_dir/$bin_name"
  else
    warn "$install_dir is not writable, attempting sudo"
    command -v sudo >/dev/null 2>&1 || fail "no sudo available and $install_dir not writable"
    sudo mv "$tmp" "$install_dir/$bin_name"
    sudo chmod +x "$install_dir/$bin_name"
  fi
  trap - EXIT INT TERM

  ok "installed $C_BOLD$bin_name $version$C_RESET → $install_dir/$bin_name"
}

# ── Main ─────────────────────────────────────────────────────────────────────
OS=$(detect_os) || fail "could not detect OS"
ARCH=$(detect_arch) || fail "could not detect architecture"
LIBC=$(detect_libc)

info "detected: $C_BOLD$OS/$ARCH$C_RESET (libc=$LIBC)"
info "component:$C_BOLD $COMPONENT$C_RESET"

VERSION=$(resolve_version)
info "version:  $C_BOLD$VERSION$C_RESET"

INSTALL_DIR=$(pick_install_dir)
mkdir -p "$INSTALL_DIR" 2>/dev/null || fail "cannot create $INSTALL_DIR"

# Iterate over the requested components.
expand_components "$COMPONENT" | while IFS=' ' read -r asset_prefix bin_name; do
  install_one "$asset_prefix" "$bin_name" "$OS" "$ARCH" "$VERSION" "$INSTALL_DIR"
done

# PATH hint after installs (use the first installed binary as the probe).
first_bin=$(expand_components "$COMPONENT" | head -n1 | awk '{print $2}')
if command -v "$first_bin" >/dev/null 2>&1; then
  installed=$(command -v "$first_bin")
  if [ "$installed" = "$INSTALL_DIR/$first_bin" ]; then
    ok "$first_bin is on PATH"
  else
    warn "another '$first_bin' is shadowing yours at $installed"
  fi
else
  print_path_hint "$INSTALL_DIR"
fi

printf '\n'
case "$COMPONENT" in
  cli|all)
    printf '%s$%s %sjot --help%s    %s# CLI help\n'        "$C_DIM" "$C_RESET" "$C_BOLD" "$C_RESET" "$C_DIM"
    ;;
esac
case "$COMPONENT" in
  server|all)
    printf '%s$%s %sjot-server serve%s    %s# start the daemon\n' "$C_DIM" "$C_RESET" "$C_BOLD" "$C_RESET" "$C_DIM"
    ;;
esac
case "$COMPONENT" in
  mcp|all)
    printf '%s$%s %sjot mcp install --target claude-desktop%s    %s# register MCP\n' "$C_DIM" "$C_RESET" "$C_BOLD" "$C_RESET" "$C_DIM"
    ;;
esac
printf '%s\n' "$C_RESET"
