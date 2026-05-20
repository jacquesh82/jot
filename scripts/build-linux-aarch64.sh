#!/usr/bin/env bash
# Build jot for Linux ARM64 (musl, static binary)
set -euo pipefail

TARGET="aarch64-unknown-linux-musl"
BIN_NAME="jot-linux-aarch64"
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

echo ">> Building $BIN_NAME + jot-server-linux-aarch64 + jot-mcp-linux-aarch64"
cd "$ROOT"
cargo zigbuild --release -p cli -p jot-server -p jot-mcp-stdio --target "$TARGET"

mkdir -p "$DIST"
cp "target/$TARGET/release/jot" "$DIST/$BIN_NAME"
cp "target/$TARGET/release/jot-server" "$DIST/jot-server-linux-aarch64"
cp "target/$TARGET/release/jot-mcp" "$DIST/jot-mcp-linux-aarch64"
echo ">> Output: dist/$BIN_NAME  dist/jot-server-linux-aarch64  dist/jot-mcp-linux-aarch64"
