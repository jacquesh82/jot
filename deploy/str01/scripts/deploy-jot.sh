#!/usr/bin/env bash
# Build and (re)start the jot stack on STR01. Idempotent.
set -euo pipefail

SSH_KEY="${SSH_KEY:-$HOME/.ssh/ttx_str01_ed25519}"
HOST="${HOST:-debian@vps-ed4a5ac0.vps.ovh.net}"
DEST="${DEST:-/srv/jot-src}"

ssh -i "$SSH_KEY" "$HOST" "bash -lc '
set -euo pipefail
cd $DEST/deploy/str01/jot
[ -f .env ] || cp .env.example .env
# Cert must exist.
sudo test -f /etc/letsencrypt/live/jot.mindlog.today/fullchain.pem \
  || { echo \"Cert missing — run bootstrap-cert.sh first.\"; exit 2; }
docker compose build
docker compose up -d
docker compose ps
'"
