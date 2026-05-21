#!/usr/bin/env bash
# (Re)start the SNI edge router on STR01. Idempotent.
# Prereq: ttx-enterprise-gateway has already been moved to 127.0.0.1:8443
# (see docs/reconfigure-ttx-gateway.md). This script refuses to start the
# edge if the public ports are still bound by something else.
set -euo pipefail

SSH_KEY="${SSH_KEY:-$HOME/.ssh/ttx_str01_ed25519}"
HOST="${HOST:-debian@vps-ed4a5ac0.vps.ovh.net}"
DEST="${DEST:-/srv/jot-src}"

ssh -i "$SSH_KEY" "$HOST" "bash -lc '
set -euo pipefail
cd $DEST/deploy/str01/edge

# Sanity: is :443 free for us to take over?
busy=\$(sudo ss -tlnp \"sport = :443\" | tail -n +2 || true)
if [ -n \"\$busy\" ]; then
  echo \"⚠  :443 is currently bound by:\"
  echo \"\$busy\"
  echo
  echo \"If this is ttx-enterprise-gateway, move it to 127.0.0.1:8443 first:\"
  echo \"  see docs/reconfigure-ttx-gateway.md\"
  exit 2
fi

docker compose up -d
docker compose ps
sudo ss -tlnp \"sport = :443 or sport = :80\"
'"
