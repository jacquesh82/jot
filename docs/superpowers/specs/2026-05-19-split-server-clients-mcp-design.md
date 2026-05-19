# Split serveur / clients + serveur MCP — design

- **Date** : 2026-05-19
- **Auteur** : Jacques HULLU (avec Claude)
- **Statut** : approuvé, prêt pour plan d'implémentation
- **Branche cible** : `chore/repo-split` (créée après merge de `feat/backlinks`)

## 1. Objectif

Séparer physiquement et logiquement la partie **serveur** (API HTTP + serveur
MCP) de la partie **clients** (CLI, TUI, WEB, Android, MCP stdio) dans le
repo `jot/`. Profiter de cette réorganisation pour introduire un **serveur
MCP** avec surface complète et auth OAuth.

Bénéfices attendus :

- Frontière nette et navigable entre code serveur, code client et code partagé.
- Source de vérité unique pour le protocole HTTP (DTOs + OpenAPI).
- Surface MCP cohérente avec deux transports (stdio local, Streamable HTTP
  embarqué dans `jot-server`).
- Modèle d'auth aligné sur la spec MCP 2025-06 (OAuth + PKCE + DCR).

## 2. Hors-scope

- Multi-tenant / multi-org.
- OIDC complet (id_token, userinfo).
- Fédération inter-instances jot.
- Refonte fonctionnelle des features existantes : la phase A est un
  déplacement pur, aucune sémantique ne change.
- Rewrite de la SPA en autre techno : seule la localisation du dossier change.

## 3. Arborescence cible

```
jot/
├── Cargo.toml                    # workspace virtuel racine
│                                 # members = [
│                                 #   "shared/*",
│                                 #   "server/*",
│                                 #   "clients/jot-cli",
│                                 #   "clients/jot-tui",
│                                 #   "clients/jot-mcp-stdio",
│                                 #   "clients/mobile-ffi",
│                                 # ]
│
├── shared/                       # crates partagées serveur ↔ clients
│   ├── Cargo.toml
│   ├── jot-core/                 # crypto E2EE, types domaine
│   └── jot-protocol/             # DTOs HTTP/MCP, codes d'erreur, OpenAPI
│
├── server/                       # tout ce qui tourne côté serveur
│   ├── Cargo.toml
│   ├── api/                      # routes axum, handlers HTTP (ex crates/api)
│   ├── storage/                  # sqlx, migrations (ex crates/storage)
│   ├── detect/                   # ex crates/detect
│   ├── mcp-core/                 # logique MCP transport-agnostique
│   └── jot-server/               # binaire axum (HTTP + endpoint MCP)
│
├── clients/                      # tout ce qui consomme le serveur
│   ├── Cargo.toml                # members Rust uniquement
│   ├── jot-cli/                  # binaire `jot` (sans TUI)
│   ├── jot-tui/                  # crate lib + binaire `jot-tui` (extrait)
│   ├── jot-mcp-stdio/            # binaire `jot-mcp` lancé par Claude Desktop/Code
│   ├── mobile-ffi/               # bridge Rust pour Flutter (ex crates/mobile-ffi)
│   ├── web/                      # ex spa/ (Vite/React)
│   ├── android/                  # ex mobile/ (Flutter)
│   └── website/                  # ex website/ (vitrine)
│
├── docs/                         # inchangé
├── scripts/                      # chemins mis à jour
├── dist/                         # inchangé
└── CLAUDE.md  CONTEXT.md  …      # chemins mis à jour
```

### 3.1 Choix structurels

- **Workspace Cargo virtuel racine** : un seul `cargo test` / `cargo build`
  pour développer. La frontière reste matérialisée par les dossiers
  `server/`, `clients/`, `shared/` et par les règles de dépendances :
  - `server/*` ne dépend **jamais** de `clients/*`.
  - `clients/*` ne dépend **jamais** de `server/*` (sauf `jot-protocol`).
  - `shared/*` ne dépend ni de `server/*` ni de `clients/*`.
- **`jot-tui` extrait** dans sa propre crate (cohérent avec la séparation,
  permet à terme un binaire `jot-tui` dédié). Le code TUI vit aujourd'hui
  dans `crates/cli/src/tui/`.
- **Dossiers non-Rust** (`clients/web`, `clients/android`, `clients/website`)
  cohabitent avec les crates Rust sous `clients/` ; le workspace Cargo de
  `clients/` les ignore naturellement (pas de `Cargo.toml`).

## 4. Crate `shared/jot-protocol`

Source unique de vérité pour les contrats traversant la frontière HTTP/MCP.

**Contenu** :

- DTOs sérialisables (`serde`) extraits depuis `server/api/src/routes/*.rs` :
  `NoteDto`, `BoardDto`, `BlockDto`, `LinkInitRequest`, `LinkInitResponse`,
  `SearchRequest`, `SearchResult`, `IdentityDto`, etc.
- `enum ApiErrorCode` + mapping HTTP (`unauthorized` → 401, `not_found` → 404…).
- Constante `PROTOCOL_VERSION` (`MAJOR.MINOR`), incluse dans les réponses
  d'erreur pour aider les clients à détecter une dérive de version.
- Schémas MCP : pour chaque tool, un JSON Schema d'entrée et un type Rust
  de sortie, partagés entre `server/mcp-core` (impl directe) et
  `clients/jot-mcp-stdio` (pont HTTP).

**Dépendances autorisées** : `serde`, `chrono`, `uuid`, `utoipa`,
`schemars`. **Interdit** : `axum`, `sqlx`, `dio`, tout framework I/O.

**Génération OpenAPI** :

- Toutes les structs portent `#[derive(utoipa::ToSchema)]`.
- `jot-server` expose une commande `jot-server openapi` qui écrit
  `openapi.json` à la racine du repo.
- Les clients TS (`clients/web`) et Dart (`clients/android`) régénèrent
  leurs types depuis ce fichier via un script
  (`clients/web/scripts/gen-types.sh`,
  `clients/android/scripts/gen_types.sh`).

## 5. Serveur MCP

### 5.1 `server/mcp-core` (crate lib)

- Implémente `rmcp::ServerHandler` (crate Rust officielle MCP).
- **Transport-agnostique** : pas d'I/O réseau, juste la logique tools/resources.
- Expose la **surface complète** de jot (~20 tools, voir §5.4).
- Appelle directement `server/storage` et `shared/jot-core` (pas de HTTP
  interne) — utilisé par `jot-server` pour l'endpoint MCP embarqué.
- Trait `JotOps` pour mocker en tests :
  ```rust
  trait JotOps {
      async fn list_notes(&self, ctx: &AuthContext, q: ListNotesQuery) -> Result<Vec<NoteDto>>;
      async fn create_note(&self, ctx: &AuthContext, req: CreateNoteReq) -> Result<NoteDto>;
      // …
  }
  ```
- Trait `AuthContext` fourni par le transport. `mcp-core` impose les scopes :
  - `jot.create_note` exige `notes:write`,
  - `jot.search` exige `notes:read`,
  - etc.

### 5.2 `server/jot-server` (binaire)

- Binaire axum unique exposant :
  - Routes HTTP existantes sous `/api/v1/*` (préfixe ajouté pour version).
  - Endpoint MCP `/mcp` avec transport **Streamable HTTP** (spec MCP
    2025-03-26, sans SSE legacy).
  - Endpoints OAuth (voir §6).
  - `/.well-known/oauth-authorization-server`,
    `/.well-known/oauth-protected-resource`.
- Sous-commande `jot-server openapi` pour générer le contrat.

### 5.3 `clients/jot-mcp-stdio` (binaire)

- Binaire `jot-mcp` installé par `jot mcp install` (qui écrit la config
  dans `~/.config/Claude/claude_desktop_config.json` ou équivalent).
- Transport stdio (`rmcp::stdio`).
- **N'a pas accès à `storage`** : c'est un client HTTP pur qui parle au
  `jot-server` distant via les DTOs de `jot-protocol`.
- Chaque tool MCP se traduit en appel HTTP correspondant
  (`jot.create_note` → `POST /api/v1/notes`).
- Petit binaire (pas de sqlx, pas de migration).

**Trade-off** : deux implémentations du câblage tools (mcp-core direct côté
serveur, mcp-stdio pont HTTP côté client). Mitigation : le **contrat tool**
(nom, JSON Schema in/out, scope requis) est défini une seule fois dans
`shared/jot-protocol::mcp`, seul le câblage diffère.

### 5.4 Surface MCP cible

Tools (liste indicative, à figer dans la phase C1) :

- **Notes** : `jot.search`, `jot.list_notes`, `jot.get_note`,
  `jot.create_note`, `jot.update_note`, `jot.delete_note`,
  `jot.append_block`, `jot.move_to_board`.
- **Boards** : `jot.list_boards`, `jot.get_board`, `jot.create_board`,
  `jot.delete_board`.
- **Tâches** : `jot.create_task`, `jot.toggle_task`, `jot.list_tasks`.
- **Journal** : `jot.list_journal_entries`, `jot.add_journal_entry`.
- **Audio** : `jot.upload_audio`, `jot.download_audio`.
- **Linking** : `jot.link_init`, `jot.link_status`, `jot.link_revoke`.

Resources :

- `jot://note/{id}` — contenu déchiffré rendu en markdown.
- `jot://board/{id}` — index des notes du board.
- `jot://search?q={…}` — résultats live.

## 6. Auth OAuth

Modèle conforme au [draft MCP Authorization
2025-06-18](https://modelcontextprotocol.io/specification/2025-06-18/basic/authorization).

### 6.1 Endpoints serveur (`jot-server`)

- `GET /.well-known/oauth-authorization-server` — metadata (RFC 8414).
- `GET /.well-known/oauth-protected-resource` — découverte AS (RFC 9728),
  consommée par les clients MCP.
- `POST /oauth/register` — Dynamic Client Registration (RFC 7591), utilisé
  par les clients MCP pour s'auto-enregistrer.
- `GET  /oauth/authorize` — page de consentement (HTML servi par
  `jot-server`, design minimal).
- `POST /oauth/token` — échange code → access_token + refresh_token.
- `POST /oauth/revoke` — révocation (RFC 7009).

### 6.2 Politique tokens

- **Access tokens JWT** signés Ed25519 avec la clé d'identité existante.
  TTL 15 min.
- **Refresh tokens** opaques (UUID), stockés en DB, rotables, TTL 30 jours.
- **PKCE obligatoire** (méthode S256). Pas de flow implicit, pas de
  client_credentials sans PKCE.
- **Scopes** :
  - Lecture : `notes:read`, `boards:read`, `tasks:read`, `journal:read`,
    `audio:read`.
  - Écriture : `notes:write`, `boards:write`, `tasks:write`,
    `journal:write`, `audio:write`.
  - Admin : `identity:manage`, `link:manage`.
  - Englobants : `mcp:*` (toutes lectures + écritures notes/boards),
    `*` (admin).

### 6.3 Clients

| Client            | Flow                                    | Stockage token             |
|-------------------|-----------------------------------------|----------------------------|
| `jot-cli`         | Authorization Code + PKCE (navigateur)  | OS keyring (`keyring` crate)|
| `jot-tui`         | Idem `jot-cli` (partage l'identité)     | Idem                       |
| `jot-mcp-stdio`   | Authorization Code + PKCE (callback     | OS keyring                 |
|                   | localhost) au premier lancement         |                            |
| `clients/web`     | Authorization Code + PKCE (SPA)         | `localStorage` (encrypted) |
| `clients/android` | Authorization Code + PKCE (Chrome Tabs) | Android Keystore           |
| `jot-server /mcp` | Bearer JWT (déjà fourni par le client)  | n/a                        |

### 6.4 Compatibilité ascendante

Les JWT « device » actuels restent valides jusqu'à expiration. La phase C
ajoute OAuth en parallèle ; la déprécation des anciens tokens device est
une étape finale (C5) après que tous les clients aient migré.

## 7. Stratégie de migration

**Pré-requis** : `feat/backlinks` mergée dans `main`.

### Phase A — Déplacement physique (1 PR `chore/repo-split`)

- `git mv` de tous les crates et dossiers vers la nouvelle arborescence.
- Création des `Cargo.toml` de workspace (`shared/`, `server/`, `clients/`,
  racine virtuelle).
- Mise à jour des `path = "..."` dans toutes les `[dependencies]`.
- Mise à jour de `scripts/*.sh`, `CLAUDE.md`, `CONTEXT.md`, `README.md`,
  `mobile/scripts/*`, CI workflows (`.github/workflows/*`).
- **Aucune modification de logique** : `cargo test --workspace` et la CI
  doivent passer identiques.
- Critère d'acceptation : tous les binaires se compilent, tous les tests
  passent, l'app Flutter et la SPA se construisent.

### Phase B — Extraction `jot-protocol` (1 PR)

- Création `shared/jot-protocol`.
- Déplacement des structs `serde` depuis `server/api/src/routes/*.rs`.
- Ajout `#[derive(utoipa::ToSchema)]`.
- Implémentation `jot-server openapi`.
- Scripts de génération de types côté `clients/web` et `clients/android`.
- Critère d'acceptation : `openapi.json` checké-in, clients TS/Dart
  consomment les types générés.

### Phase C — MCP + OAuth (3 à 5 PR)

- **C1** : `server/mcp-core` (lib + tests sans transport).
- **C2** : endpoint `/mcp` Streamable HTTP dans `jot-server`.
- **C3** : `clients/jot-mcp-stdio` + sous-commande `jot mcp install`.
- **C4** : OAuth complet (endpoints, page consentement, DCR, PKCE).
  Migration de `jot-cli` et `jot-tui` vers OAuth.
- **C5** : migration `clients/web` + `clients/android` vers OAuth,
  déprécation des JWT device legacy.

Chaque PR de phase C est indépendamment mergeable et testable.

## 8. Risques et mitigations

| Risque                                                         | Mitigation                                                                                          |
|---------------------------------------------------------------|-----------------------------------------------------------------------------------------------------|
| Phase A casse silencieusement un script ou une CI             | Audit explicite de `scripts/**` et `.github/workflows/**` dans la même PR ; smoke-test manuel       |
| Drift entre câblage mcp-core et mcp-stdio                     | Contrat de tool centralisé dans `shared/jot-protocol::mcp` ; tests de conformité partagés           |
| Token OAuth fuit via `localStorage` côté SPA                  | Chiffrer avec une clé dérivée de la session ; envisager `httpOnly` cookie en option future          |
| Régression E2EE pendant l'extraction de `jot-core`            | `jot-core` ne bouge **pas** en phase A (juste de dossier) ; pas d'API change avant phase B          |
| `feat/backlinks` introduit des nouveaux routes pendant l'attente | Avant de lancer la phase A, re-snapshot `server/api/src/routes/*.rs` ; pas de figeage anticipé   |

## 9. Critères de complétion globale

- Trois workspaces Cargo (`shared/`, `server/`, `clients/`) buildables
  indépendamment ; workspace racine virtuel buildable d'un coup.
- `openapi.json` généré et versionné.
- `jot-server` expose `/api/v1/*` + `/mcp` + endpoints OAuth.
- `jot-mcp` binaire installable via `jot mcp install`.
- Les 4 clients (CLI, TUI, WEB, Android) s'authentifient via OAuth.
- Documentation mise à jour : `README.md`, `CLAUDE.md`, `CONTEXT.md`,
  `docs/architecture.md` (à créer).
