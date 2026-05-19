#!/usr/bin/env bash
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
SPEC="$ROOT/openapi.json"
OUT="$ROOT/clients/web/src/api/types.gen.ts"

cd "$ROOT"
cargo run -q -p api --bin gen-openapi > "$SPEC"

cd "$ROOT/clients/web"
mkdir -p src/api
npx --yes openapi-typescript@^7 "$SPEC" -o "$OUT"
echo "wrote $OUT"
