#!/usr/bin/env bash
# Build jot for Windows x86_64 (static, cross-compiled via zigbuild)
# Can run on Linux or macOS.
set -euo pipefail

TARGET="x86_64-pc-windows-gnu"
BIN_NAME="jot-windows-x86_64.exe"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"

# ── Prerequisites (auto-install cargo-zigbuild + zig) ─────────────────────────

# shellcheck source=_common.sh
source "$ROOT/scripts/_common.sh"

# ── Rust target ───────────────────────────────────────────────────────────────

if ! rustup target list --installed | grep -q "$TARGET"; then
  echo ">> Adding Rust target $TARGET"
  rustup target add "$TARGET"
fi

# ── SPA ───────────────────────────────────────────────────────────────────────

echo ">> Building SPA"
bash "$ROOT/scripts/build-spa.sh"

# ── Binary ────────────────────────────────────────────────────────────────────

echo ">> Building $BIN_NAME + jot-server-windows-x86_64.exe + jot-mcp-windows-x86_64.exe"
cd "$ROOT"
cargo zigbuild --release -p cli -p jot-server -p jot-mcp-stdio --target "$TARGET"

mkdir -p "$DIST"
cp "target/$TARGET/release/jot.exe" "$DIST/$BIN_NAME"
cp "target/$TARGET/release/jot-server.exe" "$DIST/jot-server-windows-x86_64.exe"
cp "target/$TARGET/release/jot-mcp.exe" "$DIST/jot-mcp-windows-x86_64.exe"
echo ">> Output: dist/$BIN_NAME  dist/jot-server-windows-x86_64.exe  dist/jot-mcp-windows-x86_64.exe"
