#!/usr/bin/env bash
# Issue the Let's Encrypt cert for jot.mindlog.today on STR01.
# DNS-01 challenge (works regardless of who owns :80 right now).
set -euo pipefail

SSH_KEY="${SSH_KEY:-$HOME/.ssh/ttx_str01_ed25519}"
HOST="${HOST:-debian@vps-ed4a5ac0.vps.ovh.net}"
EMAIL="${EMAIL:-jacques@hullu.fr}"
DOMAIN="jot.mindlog.today"

cat <<EOF
Run on the server (interactive DNS-01 challenge — you place the TXT record):

  ssh -i $SSH_KEY $HOST
  sudo docker run -it --rm \\
      -v /etc/letsencrypt:/etc/letsencrypt \\
      -v /var/lib/letsencrypt:/var/lib/letsencrypt \\
      certbot/certbot certonly --manual --preferred-challenges dns \\
      --agree-tos -m $EMAIL -d $DOMAIN

Resulting paths (read-only mounted into jot-web):
  /etc/letsencrypt/live/$DOMAIN/fullchain.pem
  /etc/letsencrypt/live/$DOMAIN/privkey.pem
EOF
