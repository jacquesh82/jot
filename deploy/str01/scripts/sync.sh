#!/usr/bin/env bash
# Rsync the repo to STR01 under /srv/jot-src for in-place builds.
set -euo pipefail

SSH_KEY="${SSH_KEY:-$HOME/.ssh/ttx_str01_ed25519}"
HOST="${HOST:-debian@vps-ed4a5ac0.vps.ovh.net}"
DEST="${DEST:-/srv/jot-src}"

REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"

ssh -i "$SSH_KEY" "$HOST" "sudo mkdir -p $DEST && sudo chown debian:debian $DEST"

rsync -az --delete \
    -e "ssh -i $SSH_KEY" \
    --exclude='/target' \
    --exclude='/dist' \
    --exclude='/clients/web/node_modules' \
    --exclude='/clients/web/dist' \
    --exclude='/clients/website/node_modules' \
    --exclude='/clients/website/dist' \
    --exclude='/mobile/build' \
    --exclude='/mobile/.dart_tool' \
    --exclude='/.git' \
    --exclude='*.db' \
    --exclude='.env' \
    --exclude='/deploy/str01/jot/.env' \
    "$REPO_ROOT/" "$HOST:$DEST/"

echo "✔ synced to $HOST:$DEST"
