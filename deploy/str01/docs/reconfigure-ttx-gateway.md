# One-time change to ttx-enterprise-gateway port mapping

## Why this change is unavoidable

STR01 has a single public IP. Only one process can bind `0.0.0.0:80` and
`0.0.0.0:443`. Today `ttx-enterprise-gateway` owns them. For the new edge-sni
router to take over those ports, ttx-gateway must publish on host-loopback
ports instead. The nginx config **inside** the container stays unchanged —
ttx keeps listening on `:80`/`:443` *inside* the container, only its
host-side mapping moves.

After this change, ttx is reachable via `127.0.0.1:8443` on the host. The
edge-sni router will forward all non-jot SNI traffic to that port. End users
hit `https://str01.crisis-lab.eu` exactly as before — same cert, same vhosts.

## The exact change

In `/app/enterprise/docker-compose.yml`, on the `gateway` service:

```yaml
services:
  gateway:
    # …existing fields unchanged…
    ports:
-     - "80:80"
-     - "443:443"
+     - "127.0.0.1:8080:80"
+     - "127.0.0.1:8443:443"
```

Nothing else changes. No image rebuild. No nginx config edit.

## Apply

```bash
sudo docker compose -f /app/enterprise/docker-compose.yml up -d gateway
```

Compose recreates **only** the gateway container with the new port mapping.
Other ttx services stay running.

## Verify

```bash
# Gateway no longer on public :443
sudo ss -tlnp | grep -E ':80\s|:443\s'    # should be empty (or edge-sni only)
# Gateway answers on loopback
curl -k --resolve str01.crisis-lab.eu:8443:127.0.0.1 \
     https://str01.crisis-lab.eu:8443/api/health
```

## Rollback

Revert the `ports:` block and rerun `docker compose up -d gateway`. The
edge-sni router will free the public ports automatically (stop it first if
needed: `docker compose -f /srv/jot-src/deploy/str01/edge/docker-compose.yml down`).
