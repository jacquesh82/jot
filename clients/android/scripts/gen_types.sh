#!/usr/bin/env bash
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
SPEC="$ROOT/openapi.json"
OUT_DIR="$ROOT/clients/android/lib/api/generated"

cd "$ROOT"
cargo run -q -p api --bin gen-openapi > "$SPEC"

mkdir -p "$OUT_DIR"
npx --yes @openapitools/openapi-generator-cli generate \
  -i "$SPEC" \
  -g dart \
  -o "$OUT_DIR" \
  --skip-validate-spec

echo "wrote $OUT_DIR"
