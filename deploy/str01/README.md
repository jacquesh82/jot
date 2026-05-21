# Déploiement jot sur STR01 — séparation totale de ttx-enterprise

Trois compose projects **indépendants**, sur des réseaux disjoints :

```
                Public :80/:443
                       │
                       ▼
   ┌──────────────── edge ────────────────┐
   │  edge-sni  (nginx stream, SNI demux) │  ← compose project "edge"
   └──┬───────────────────────────┬───────┘
      │ jot.mindlog.today         │ *.crisis-lab.eu
      ▼                           ▼
  127.0.0.1:9443             127.0.0.1:8443
      │                           │
  ┌───┴─────────────┐         ┌───┴───────────────────┐
  │ jot-web (TLS)   │         │ ttx-enterprise-gateway│
  │   ↳ jot-api     │         │   ↳ ttx stack         │
  │ network jot-net │         │ network enterprise_…  │
  │ vol  jot-data   │         │ (intouché)            │
  └─────────────────┘         └───────────────────────┘
        compose "jot"               compose "enterprise"
```

- **Aucune attache** de jot à `enterprise_ttx-net`.
- L'edge ne déchiffre rien (SNI passthrough sur :443) — chaque backend a son
  propre cert Let's Encrypt et sa propre config TLS.
- Le seul changement côté ttx : son **port mapping** passe de
  `0.0.0.0:443` à `127.0.0.1:8443`. Aucune modif de l'image, de la config
  nginx interne, ni du réseau ttx. Détaillé dans
  [`docs/reconfigure-ttx-gateway.md`](docs/reconfigure-ttx-gateway.md).

## Arborescence

```
deploy/str01/
├── edge/                       # SNI L4 router (compose: edge)
│   ├── nginx.conf              #   :80 → 301, :443 → SNI demux
│   └── docker-compose.yml      #   network_mode: host
├── jot/                        # jot stack (compose: jot)
│   ├── Dockerfile.api          #   binaire jot-server (REST + /mcp)
│   ├── Dockerfile.web          #   SPA + nginx (TLS + reverse-proxy API)
│   ├── nginx/
│   │   ├── jot-web.conf
│   │   └── jot-proxy.inc
│   ├── docker-compose.yml      #   jot-api, jot-web, jot-net, vol jot-data
│   └── .env.example
├── docs/
│   └── reconfigure-ttx-gateway.md
└── scripts/
    ├── sync.sh                 # rsync repo → /srv/jot-src
    ├── bootstrap-cert.sh       # certbot DNS-01 pour jot.mindlog.today
    ├── deploy-jot.sh           # build + up jot stack
    └── deploy-edge.sh          # up edge stack (refuse si :443 occupé)
```

## Procédure complète (première fois)

### 0. DNS

`jot.mindlog.today A <IP publique de STR01>` — vérifier la propagation
avant l'étape 2.

### 1. Pousser les sources

```bash
./scripts/sync.sh
```

### 2. Émettre le certificat

```bash
./scripts/bootstrap-cert.sh
# imprime la commande certbot DNS-01 à exécuter sur le serveur
```

### 3. Préparer le stack jot

```bash
./scripts/deploy-jot.sh
# build + up — jot-web écoute sur 127.0.0.1:9443 uniquement
```

Test interne (sans passer par l'edge) :
```bash
ssh ... 'curl -k --resolve jot.mindlog.today:9443:127.0.0.1 \
        https://jot.mindlog.today:9443/health'
```

### 4. Basculer ttx-gateway sur loopback *(intervention infra ponctuelle)*

Suivre [`docs/reconfigure-ttx-gateway.md`](docs/reconfigure-ttx-gateway.md).
Une fois fait, `:80` et `:443` publics deviennent libres.

### 5. Démarrer l'edge

```bash
./scripts/deploy-edge.sh
```

Vérification finale :
```bash
curl https://jot.mindlog.today/health           # → OK
curl https://str01.crisis-lab.eu/api/health     # → toujours OK
```

## Mises à jour jot

```bash
./scripts/sync.sh && ./scripts/deploy-jot.sh
```

L'edge et ttx ne sont pas touchés.

## Rollback total

```bash
# Sur le serveur
docker compose -f /srv/jot-src/deploy/str01/edge/docker-compose.yml down
docker compose -f /srv/jot-src/deploy/str01/jot/docker-compose.yml down
# Puis remettre ttx-gateway sur 0.0.0.0:80/443 (voir docs/)
```

Volume `jot-data` conservé. Suppression irréversible : `docker volume rm jot-data`.

## Parité (CLAUDE.md)

- API : `https://jot.mindlog.today/` (routes au root : `/boards`, `/notes`, …)
- MCP : `https://jot.mindlog.today/mcp`
- OAuth : `https://jot.mindlog.today/.well-known/oauth-authorization-server`
- SPA : `https://jot.mindlog.today/`
- CLI : `jot login https://jot.mindlog.today`
- Mobile : `serverUrl = https://jot.mindlog.today`
