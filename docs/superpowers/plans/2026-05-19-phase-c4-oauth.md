# Phase C4 — OAuth 2.1 + PKCE + DCR Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an OAuth 2.1 Authorization Server to `jot-server` aligned
with the [MCP Authorization 2025-06
draft](https://modelcontextprotocol.io/specification/2025-06-18/basic/authorization).
Add scoped JWT access tokens + opaque refresh tokens, RFC 7591 Dynamic
Client Registration, mandatory PKCE (S256), well-known metadata
endpoints, and a minimal consent page. Migrate `clients/jot-cli`,
`clients/jot-tui`, and `clients/jot-mcp-stdio` to OAuth — the
web/Android migrations happen in C5.

**Architecture:** A new `server/auth` crate owns OAuth domain logic
(client registry, authorization codes, token issuance/refresh/revoke).
`jot-server` mounts the AS endpoints and gates `/api/v1/*` and `/mcp`
behind a Bearer-validation layer that produces a scope-bearing
`AuthContext`. Tokens are JWT signed with the existing Ed25519 identity
key; refresh tokens are opaque UUIDs persisted in `server/storage`.
Existing device JWTs continue to work in parallel (transitional).

**Tech Stack:** Rust, axum, `oauth2` crate (server primitives + client
helpers), `jsonwebtoken`, `argon2` for client_secret hashing,
`askama` for the consent page template, `rand` (CSPRNG) for codes/state.

**Pre-requisites:**
- Phases A, B, C1, C2, C3 merged.
- Branch `feat/oauth` cut from `main`.

**Out of scope:**
- OIDC `id_token` / `userinfo`.
- Multi-tenant / org-scoped clients.
- Web and Android client migration (Phase C5).
- Full deprecation of device JWTs (Phase C5).

---

### Task 1: Database schema for OAuth state

**Files:**
- Create: `server/storage/migrations/<next-id>_oauth.sql`
- Modify: `server/storage/src/oauth.rs` (new module)
- Modify: `server/storage/src/lib.rs`

- [ ] **Step 1: Pick the next migration number**

```bash
ls server/storage/migrations/ | sort -n | tail -1
```

Use the next sequential number for the new migration file.

- [ ] **Step 2: Write the migration**

`server/storage/migrations/<N>_oauth.sql`:

```sql
CREATE TABLE IF NOT EXISTS oauth_clients (
    client_id           TEXT PRIMARY KEY NOT NULL,
    client_secret_hash  TEXT,                -- argon2; NULL for public clients
    client_type         TEXT NOT NULL,       -- 'public' | 'confidential'
    client_name         TEXT NOT NULL,
    redirect_uris       TEXT NOT NULL,       -- JSON array of strings
    grant_types         TEXT NOT NULL,       -- JSON array
    response_types      TEXT NOT NULL,       -- JSON array
    scope               TEXT NOT NULL,       -- space-separated, default offer
    token_endpoint_auth_method TEXT NOT NULL,-- 'none' | 'client_secret_post'
    created_at          TEXT NOT NULL,
    metadata            TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS oauth_auth_codes (
    code                TEXT PRIMARY KEY NOT NULL,
    client_id           TEXT NOT NULL REFERENCES oauth_clients(client_id) ON DELETE CASCADE,
    identity_id         TEXT NOT NULL,
    device_id           TEXT NOT NULL,
    redirect_uri        TEXT NOT NULL,
    scope               TEXT NOT NULL,
    code_challenge      TEXT NOT NULL,       -- S256 challenge value
    code_challenge_method TEXT NOT NULL,     -- always 'S256' in our impl
    expires_at          TEXT NOT NULL,
    consumed            INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_oauth_auth_codes_client
    ON oauth_auth_codes(client_id);

CREATE TABLE IF NOT EXISTS oauth_refresh_tokens (
    token_id            TEXT PRIMARY KEY NOT NULL,    -- UUID
    client_id           TEXT NOT NULL REFERENCES oauth_clients(client_id) ON DELETE CASCADE,
    identity_id         TEXT NOT NULL,
    device_id           TEXT NOT NULL,
    scope               TEXT NOT NULL,
    expires_at          TEXT NOT NULL,
    revoked_at          TEXT,
    rotated_from        TEXT REFERENCES oauth_refresh_tokens(token_id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_oauth_refresh_identity
    ON oauth_refresh_tokens(identity_id, revoked_at);
```

- [ ] **Step 3: Create `server/storage/src/oauth.rs`**

Implement basic CRUD + lookup functions:

```rust
use crate::pool::DbPool;
use anyhow::Result;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct OauthClient {
    pub client_id: String,
    pub client_secret_hash: Option<String>,
    pub client_type: ClientType,
    pub client_name: String,
    pub redirect_uris: Vec<String>,
    pub grant_types: Vec<String>,
    pub response_types: Vec<String>,
    pub scope: String,
    pub token_endpoint_auth_method: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientType { Public, Confidential }

pub async fn insert_client(pool: &DbPool, c: &OauthClient) -> Result<()> { /* … */ todo!() }
pub async fn find_client(pool: &DbPool, id: &str) -> Result<Option<OauthClient>> { todo!() }

pub struct StoredAuthCode {
    pub code: String,
    pub client_id: String,
    pub identity_id: Uuid,
    pub device_id: Uuid,
    pub redirect_uri: String,
    pub scope: String,
    pub code_challenge: String,
    pub expires_at: DateTime<Utc>,
    pub consumed: bool,
}
pub async fn save_auth_code(pool: &DbPool, c: &StoredAuthCode) -> Result<()> { todo!() }
pub async fn consume_auth_code(pool: &DbPool, code: &str)
    -> Result<Option<StoredAuthCode>> { todo!() }

pub struct StoredRefreshToken {
    pub token_id: Uuid,
    pub client_id: String,
    pub identity_id: Uuid,
    pub device_id: Uuid,
    pub scope: String,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}
pub async fn save_refresh(pool: &DbPool, t: &StoredRefreshToken) -> Result<()> { todo!() }
pub async fn find_refresh(pool: &DbPool, id: Uuid)
    -> Result<Option<StoredRefreshToken>> { todo!() }
pub async fn revoke_refresh(pool: &DbPool, id: Uuid) -> Result<()> { todo!() }
pub async fn rotate_refresh(pool: &DbPool, old: Uuid, new: &StoredRefreshToken)
    -> Result<()> { todo!() }
```

- [ ] **Step 4: Wire `pub mod oauth;` into `server/storage/src/lib.rs`**

- [ ] **Step 5: Verify build + migrations apply**

Run: `cargo build -p storage`

Run jot-server on a scratch DB:

```bash
cargo run -p jot-server -- serve --db /tmp/oauth-test.db &
sleep 2
sqlite3 /tmp/oauth-test.db ".tables" | grep oauth
kill %1
```

Expected: the three `oauth_*` tables exist.

- [ ] **Step 6: Commit**

```bash
git add server/storage
git commit -m "feat(storage): OAuth tables (clients, codes, refresh tokens)"
```

---

### Task 2: Create `server/auth` crate

**Files:**
- Create: `server/auth/Cargo.toml`
- Create: `server/auth/src/lib.rs`
- Create: `server/auth/src/jwt.rs`
- Create: `server/auth/src/pkce.rs`
- Create: `server/auth/src/codes.rs`
- Create: `server/auth/src/refresh.rs`
- Modify: `Cargo.toml` (root members)

- [ ] **Step 1: Manifest**

```toml
[package]
name = "auth"
version.workspace = true
edition.workspace = true

[lib]
name = "auth"

[dependencies]
jot-core     = { path = "../../shared/jot-core" }
jot-protocol = { path = "../../shared/jot-protocol" }
storage      = { path = "../storage" }
jsonwebtoken = { version = "10", features = ["rust_crypto"] }
ed25519-dalek = { version = "2", features = ["pkcs8", "pem"] }
argon2       = "0.5"
sha2         = "0.10"
base64       = "0.22"
rand         = "0.8"
uuid         = { version = "1", features = ["v4"] }
chrono       = { version = "0.4", features = ["serde"] }
serde        = { version = "1", features = ["derive"] }
thiserror    = "1"
anyhow       = "1"
url          = "2"
async-trait  = "0.1"
```

- [ ] **Step 2: Root `Cargo.toml` membership**

Add `"server/auth",`.

- [ ] **Step 3: `src/lib.rs` skeleton**

```rust
//! OAuth 2.1 primitives for jot-server.
pub mod codes;
pub mod jwt;
pub mod pkce;
pub mod refresh;
pub mod scopes;
```

- [ ] **Step 4: `src/pkce.rs`**

```rust
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest, Sha256};

/// Verify that `verifier` produces `challenge` under method S256.
/// PKCE is mandatory; we never accept "plain".
pub fn verify_s256(verifier: &str, challenge: &str) -> bool {
    let hash = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash) == challenge
}
```

Tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn s256_round_trip() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let c = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert!(verify_s256(v, c));
    }
    #[test]
    fn s256_rejects_mismatch() {
        assert!(!verify_s256("wrong", "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"));
    }
}
```

- [ ] **Step 5: `src/jwt.rs`**

```rust
use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{encode, decode, EncodingKey, DecodingKey, Header, Algorithm, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct AccessClaims {
    pub sub: Uuid,            // identity_id
    pub device_id: Uuid,
    pub client_id: String,
    pub scope: String,        // space-separated
    pub iat: i64,
    pub exp: i64,
    pub iss: String,          // jot-server URL
    pub aud: String,          // resource URL (jot-server URL)
}

pub struct JwtIssuer {
    encoding: EncodingKey,
    decoding: DecodingKey,
    issuer: String,
    audience: String,
    pub access_ttl: Duration,
}

impl JwtIssuer {
    pub fn new(ed25519_pem: &[u8], issuer: String, audience: String) -> anyhow::Result<Self> {
        Ok(Self {
            encoding: EncodingKey::from_ed_pem(ed25519_pem)?,
            decoding: DecodingKey::from_ed_pem(ed25519_pem)?,
            issuer,
            audience,
            access_ttl: Duration::minutes(15),
        })
    }

    pub fn issue(
        &self,
        identity_id: Uuid,
        device_id: Uuid,
        client_id: String,
        scope: String,
    ) -> anyhow::Result<(String, DateTime<Utc>)> {
        let now = Utc::now();
        let exp = now + self.access_ttl;
        let claims = AccessClaims {
            sub: identity_id,
            device_id,
            client_id,
            scope,
            iat: now.timestamp(),
            exp: exp.timestamp(),
            iss: self.issuer.clone(),
            aud: self.audience.clone(),
        };
        let token = encode(&Header::new(Algorithm::EdDSA), &claims, &self.encoding)?;
        Ok((token, exp))
    }

    pub fn validate(&self, token: &str) -> anyhow::Result<AccessClaims> {
        let mut v = Validation::new(Algorithm::EdDSA);
        v.set_audience(&[&self.audience]);
        v.set_issuer(&[&self.issuer]);
        let data = decode::<AccessClaims>(token, &self.decoding, &v)?;
        Ok(data.claims)
    }
}
```

Tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;

    fn issuer_for_test() -> JwtIssuer {
        let key = SigningKey::generate(&mut OsRng);
        let pem = key.to_pkcs8_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF).unwrap();
        JwtIssuer::new(pem.as_bytes(), "https://jot".into(), "https://jot".into()).unwrap()
    }

    #[test]
    fn round_trip() {
        let iss = issuer_for_test();
        let (token, _) = iss.issue(Uuid::new_v4(), Uuid::new_v4(), "c1".into(), "notes:read".into()).unwrap();
        let claims = iss.validate(&token).unwrap();
        assert_eq!(claims.scope, "notes:read");
        assert_eq!(claims.client_id, "c1");
    }
}
```

- [ ] **Step 6: `src/codes.rs` and `src/refresh.rs`**

```rust
// codes.rs
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;

pub fn generate() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}
```

```rust
// refresh.rs
use uuid::Uuid;
pub fn new_id() -> Uuid { Uuid::new_v4() }
```

- [ ] **Step 7: `src/scopes.rs`**

Re-export `mcp_core::scopes::*` for convenience, or duplicate the
constants if `mcp-core` is not a dep:

```rust
pub const NOTES_READ: &str = "notes:read";
// …mirror mcp_core::scopes
```

Prefer to depend on `mcp-core` to avoid drift — add `mcp-core = { path =
"../mcp-core" }` to `server/auth/Cargo.toml` and re-export.

- [ ] **Step 8: Build, test, commit**

```bash
cargo test -p auth
git add server/auth Cargo.toml
git commit -m "feat(auth): PKCE, JWT issuer, code/refresh generators"
```

---

### Task 3: Implement RFC 7591 Dynamic Client Registration

**Files:**
- Modify: `server/auth/src/lib.rs` (add `register` module)
- Create: `server/auth/src/register.rs`

- [ ] **Step 1: Implement client registration**

```rust
// server/auth/src/register.rs
use crate::scopes;
use anyhow::Result;
use argon2::{password_hash::{rand_core::OsRng, SaltString}, Argon2, PasswordHasher};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use storage::oauth::{ClientType, OauthClient};

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub client_name: String,
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub grant_types: Vec<String>,
    #[serde(default)]
    pub response_types: Vec<String>,
    #[serde(default)]
    pub token_endpoint_auth_method: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    pub client_id: String,
    pub client_secret: Option<String>,     // only for confidential clients
    pub client_id_issued_at: i64,
    pub client_secret_expires_at: i64,     // 0 = never
    pub grant_types: Vec<String>,
    pub response_types: Vec<String>,
    pub redirect_uris: Vec<String>,
    pub token_endpoint_auth_method: String,
    pub scope: String,
}

pub struct RegisterOutcome {
    pub stored: OauthClient,
    pub response: RegisterResponse,
}

pub fn register(req: RegisterRequest) -> Result<RegisterOutcome> {
    validate_redirect_uris(&req.redirect_uris)?;

    let auth_method = req.token_endpoint_auth_method
        .unwrap_or_else(|| "none".into());
    let client_type = match auth_method.as_str() {
        "none" => ClientType::Public,
        "client_secret_post" | "client_secret_basic" => ClientType::Confidential,
        other => anyhow::bail!("unsupported auth method: {other}"),
    };

    let client_id = Uuid::new_v4().to_string();
    let (secret, secret_hash) = if matches!(client_type, ClientType::Confidential) {
        let secret = crate::codes::generate();
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(secret.as_bytes(), &salt)
            .map_err(|e| anyhow::anyhow!("argon2: {e}"))?
            .to_string();
        (Some(secret), Some(hash))
    } else {
        (None, None)
    };

    let scope = req.scope.unwrap_or_else(default_scope);
    let grant_types = if req.grant_types.is_empty() {
        vec!["authorization_code".into(), "refresh_token".into()]
    } else { req.grant_types };
    let response_types = if req.response_types.is_empty() {
        vec!["code".into()]
    } else { req.response_types };

    let stored = OauthClient {
        client_id: client_id.clone(),
        client_secret_hash: secret_hash,
        client_type,
        client_name: req.client_name,
        redirect_uris: req.redirect_uris.clone(),
        grant_types: grant_types.clone(),
        response_types: response_types.clone(),
        scope: scope.clone(),
        token_endpoint_auth_method: auth_method.clone(),
    };

    let response = RegisterResponse {
        client_id,
        client_secret: secret,
        client_id_issued_at: chrono::Utc::now().timestamp(),
        client_secret_expires_at: 0,
        grant_types,
        response_types,
        redirect_uris: req.redirect_uris,
        token_endpoint_auth_method: auth_method,
        scope,
    };

    Ok(RegisterOutcome { stored, response })
}

fn validate_redirect_uris(uris: &[String]) -> Result<()> {
    if uris.is_empty() { anyhow::bail!("redirect_uris cannot be empty"); }
    for u in uris {
        let parsed = url::Url::parse(u)?;
        let scheme = parsed.scheme();
        let is_loopback = matches!(parsed.host_str(),
            Some("127.0.0.1") | Some("::1") | Some("localhost"));
        let is_https = scheme == "https";
        let is_custom = scheme != "http" && scheme != "https";
        if !(is_https || (scheme == "http" && is_loopback) || is_custom) {
            anyhow::bail!("redirect_uri must be https, http loopback, or custom scheme: {u}");
        }
    }
    Ok(())
}

fn default_scope() -> String {
    [
        scopes::NOTES_READ, scopes::NOTES_WRITE,
        scopes::BOARDS_READ, scopes::BOARDS_WRITE,
        scopes::JOURNAL_READ, scopes::JOURNAL_WRITE,
        scopes::AUDIO_READ, scopes::AUDIO_WRITE,
        scopes::LINK_MANAGE,
    ].join(" ")
}
```

- [ ] **Step 2: Test happy and rejection paths**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_client_registers_with_no_secret() {
        let out = register(RegisterRequest {
            client_name: "Claude Desktop".into(),
            redirect_uris: vec!["http://127.0.0.1:42424/callback".into()],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        }).unwrap();
        assert!(out.response.client_secret.is_none());
        assert_eq!(out.stored.client_type, ClientType::Public);
    }
    #[test]
    fn rejects_plain_http_remote() {
        let err = register(RegisterRequest {
            client_name: "x".into(),
            redirect_uris: vec!["http://evil.example/cb".into()],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        }).unwrap_err();
        assert!(err.to_string().contains("redirect_uri"));
    }
}
```

- [ ] **Step 3: Commit**

```bash
cargo test -p auth
git add server/auth
git commit -m "feat(auth): RFC 7591 dynamic client registration"
```

---

### Task 4: Mount well-known metadata endpoints

**Files:**
- Create: `server/jot-server/src/oauth/metadata.rs`
- Modify: `server/jot-server/src/main.rs` (mount routes)

- [ ] **Step 1: Implement metadata handlers**

```rust
use axum::{Json, extract::State};
use serde_json::json;

pub async fn authorization_server(State(cfg): State<crate::AppCfg>) -> Json<serde_json::Value> {
    let base = &cfg.public_base_url;
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "revocation_endpoint": format!("{base}/oauth/revoke"),
        "registration_endpoint": format!("{base}/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none", "client_secret_post"],
        "scopes_supported": [
            "notes:read", "notes:write",
            "boards:read", "boards:write",
            "tasks:read",  "tasks:write",
            "journal:read","journal:write",
            "audio:read",  "audio:write",
            "link:manage", "identity:manage",
            "mcp:*"
        ]
    }))
}

pub async fn protected_resource(State(cfg): State<crate::AppCfg>) -> Json<serde_json::Value> {
    let base = &cfg.public_base_url;
    Json(json!({
        "resource": base,
        "authorization_servers": [base],
        "scopes_supported": ["mcp:*"],
        "bearer_methods_supported": ["header"]
    }))
}
```

- [ ] **Step 2: Mount under `.well-known`**

In `server/jot-server/src/main.rs::serve`, add:

```rust
.route("/.well-known/oauth-authorization-server",
    axum::routing::get(crate::oauth::metadata::authorization_server))
.route("/.well-known/oauth-protected-resource",
    axum::routing::get(crate::oauth::metadata::protected_resource))
```

- [ ] **Step 3: Smoke-test**

```bash
cargo run -p jot-server -- serve --bind 127.0.0.1:3001 &
sleep 2
curl -s http://127.0.0.1:3001/.well-known/oauth-authorization-server | jq .
kill %1
```

Expected: a JSON document with `authorization_endpoint`,
`token_endpoint`, etc.

- [ ] **Step 4: Commit**

```bash
git add server/jot-server
git commit -m "feat(jot-server): /.well-known OAuth metadata endpoints"
```

---

### Task 5: Implement `/oauth/register`, `/oauth/authorize`, `/oauth/token`, `/oauth/revoke`

**Files:**
- Create: `server/jot-server/src/oauth/register.rs`
- Create: `server/jot-server/src/oauth/authorize.rs`
- Create: `server/jot-server/src/oauth/token.rs`
- Create: `server/jot-server/src/oauth/revoke.rs`
- Create: `server/jot-server/templates/consent.html`
- Modify: `server/jot-server/src/main.rs` (mount routes)
- Modify: `server/jot-server/Cargo.toml` (add `askama`)

- [ ] **Step 1: `/oauth/register`**

```rust
pub async fn handler(
    State(state): State<crate::AppState>,
    Json(req): Json<auth::register::RegisterRequest>,
) -> Result<Json<auth::register::RegisterResponse>, AppError> {
    let outcome = auth::register::register(req)?;
    storage::oauth::insert_client(&state.pool, &outcome.stored).await?;
    Ok(Json(outcome.response))
}
```

Mount: `.route("/oauth/register", axum::routing::post(register::handler))`.

- [ ] **Step 2: `/oauth/authorize` GET (consent page) + POST (decision)**

```rust
#[derive(Deserialize)]
pub struct AuthorizeQuery {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: String,
    pub code_challenge_method: String,
}

pub async fn get(
    State(state): State<crate::AppState>,
    Query(q): Query<AuthorizeQuery>,
    // Existing session middleware: user must be logged in via a session
    // cookie (issued by /login). If not, redirect to /login.
    user: AuthenticatedUser,
) -> Result<Html<String>, AppError> {
    if q.response_type != "code" { /* error */ }
    if q.code_challenge_method != "S256" { /* error */ }
    let client = storage::oauth::find_client(&state.pool, &q.client_id).await?
        .ok_or_else(|| AppError::bad_request("unknown client"))?;
    if !client.redirect_uris.contains(&q.redirect_uri) {
        return Err(AppError::bad_request("redirect_uri not registered"));
    }
    let template = ConsentTemplate {
        client_name: client.client_name,
        scope: q.scope.clone().unwrap_or_else(|| client.scope.clone()),
        q,
        csrf: state.csrf.issue(&user)?,
    };
    Ok(Html(template.render()?))
}

pub async fn post(
    State(state): State<crate::AppState>,
    user: AuthenticatedUser,
    Form(decision): Form<ConsentDecision>,
) -> Result<Redirect, AppError> {
    state.csrf.verify(&user, &decision.csrf)?;
    if decision.action != "approve" {
        // redirect with error=access_denied
        return Ok(Redirect::to(&deny_url(&decision)));
    }
    let code = auth::codes::generate();
    let stored = storage::oauth::StoredAuthCode {
        code: code.clone(),
        client_id: decision.client_id.clone(),
        identity_id: user.identity_id,
        device_id: user.device_id,
        redirect_uri: decision.redirect_uri.clone(),
        scope: decision.scope.clone(),
        code_challenge: decision.code_challenge.clone(),
        expires_at: chrono::Utc::now() + chrono::Duration::seconds(60),
        consumed: false,
    };
    storage::oauth::save_auth_code(&state.pool, &stored).await?;
    let mut url = url::Url::parse(&decision.redirect_uri)?;
    url.query_pairs_mut().append_pair("code", &code);
    if let Some(s) = &decision.state {
        url.query_pairs_mut().append_pair("state", s);
    }
    Ok(Redirect::to(url.as_str()))
}
```

The `AuthenticatedUser` extractor is satisfied by an existing
session cookie. If jot-server today has no session login flow (it only
ever spoke to JSON clients with JWTs), Task 5 also needs a minimal
`/login` POST endpoint that:
- accepts an existing device JWT,
- exchanges it for a server-side session cookie used by the consent
  flow only.

Detail it as Step 2a:

- [ ] **Step 2a: Minimal device-JWT-backed session for the consent page**

Implement `POST /login` that accepts `{"device_token": "…"}`, validates
the device JWT, issues a `Set-Cookie: jot_session=<jwt-hmac>` for 1
hour. Persist nothing server-side (stateless session).

- [ ] **Step 3: `/oauth/token`**

```rust
#[derive(Deserialize)]
#[serde(tag = "grant_type", rename_all = "snake_case")]
pub enum TokenRequest {
    AuthorizationCode {
        code: String,
        redirect_uri: String,
        client_id: String,
        code_verifier: String,
    },
    RefreshToken {
        refresh_token: String,
        client_id: String,
        scope: Option<String>,
    },
}

#[derive(Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: &'static str,           // always "Bearer"
    pub expires_in: i64,
    pub refresh_token: String,
    pub scope: String,
}

pub async fn handler(
    State(state): State<crate::AppState>,
    Form(req): Form<TokenRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    match req {
        TokenRequest::AuthorizationCode {
            code, redirect_uri, client_id, code_verifier,
        } => {
            let stored = storage::oauth::consume_auth_code(&state.pool, &code).await?
                .ok_or_else(|| AppError::bad_request("invalid_grant"))?;
            if stored.consumed { return Err(AppError::bad_request("invalid_grant")); }
            if stored.client_id != client_id { return Err(AppError::bad_request("invalid_grant")); }
            if stored.redirect_uri != redirect_uri { return Err(AppError::bad_request("invalid_grant")); }
            if chrono::Utc::now() > stored.expires_at { return Err(AppError::bad_request("invalid_grant")); }
            if !auth::pkce::verify_s256(&code_verifier, &stored.code_challenge) {
                return Err(AppError::bad_request("invalid_grant"));
            }
            issue_tokens(&state, &stored.client_id,
                stored.identity_id, stored.device_id, &stored.scope).await
        }
        TokenRequest::RefreshToken { refresh_token, client_id, scope } => {
            let token_id = uuid::Uuid::parse_str(&refresh_token)?;
            let stored = storage::oauth::find_refresh(&state.pool, token_id).await?
                .ok_or_else(|| AppError::bad_request("invalid_grant"))?;
            if stored.client_id != client_id { return Err(AppError::bad_request("invalid_grant")); }
            if stored.revoked_at.is_some() { return Err(AppError::bad_request("invalid_grant")); }
            if chrono::Utc::now() > stored.expires_at { return Err(AppError::bad_request("invalid_grant")); }
            let new_scope = scope.unwrap_or(stored.scope.clone());
            // Rotate: revoke old, issue new pair.
            issue_tokens_rotating(&state, &stored, &new_scope).await
        }
    }
}
```

Helper:

```rust
async fn issue_tokens(
    state: &crate::AppState,
    client_id: &str,
    identity_id: Uuid,
    device_id: Uuid,
    scope: &str,
) -> Result<Json<TokenResponse>, AppError> {
    let (access, exp) = state.jwt.issue(
        identity_id, device_id, client_id.to_string(), scope.to_string())?;
    let refresh_id = auth::refresh::new_id();
    storage::oauth::save_refresh(&state.pool, &storage::oauth::StoredRefreshToken {
        token_id: refresh_id,
        client_id: client_id.to_string(),
        identity_id, device_id,
        scope: scope.to_string(),
        expires_at: chrono::Utc::now() + chrono::Duration::days(30),
        revoked_at: None,
    }).await?;
    Ok(Json(TokenResponse {
        access_token: access,
        token_type: "Bearer",
        expires_in: (exp - chrono::Utc::now()).num_seconds(),
        refresh_token: refresh_id.to_string(),
        scope: scope.to_string(),
    }))
}
```

(Implement `issue_tokens_rotating` analogously, calling
`storage::oauth::rotate_refresh`.)

- [ ] **Step 4: `/oauth/revoke`**

```rust
#[derive(Deserialize)]
pub struct RevokeReq {
    pub token: String,
    pub token_type_hint: Option<String>,
}

pub async fn handler(
    State(state): State<crate::AppState>,
    Form(req): Form<RevokeReq>,
) -> Result<axum::http::StatusCode, AppError> {
    if let Ok(id) = uuid::Uuid::parse_str(&req.token) {
        storage::oauth::revoke_refresh(&state.pool, id).await.ok();
    }
    // Access tokens are short-lived JWTs — we don't track them.
    Ok(axum::http::StatusCode::OK)
}
```

- [ ] **Step 5: Templates**

`server/jot-server/templates/consent.html` (askama):

```html
<!doctype html>
<html><body>
<h1>Authorize {{ client_name }}</h1>
<p>{{ client_name }} is requesting access to your jot account with these
permissions:</p>
<ul>{% for s in scope_list %}<li>{{ s }}</li>{% endfor %}</ul>
<form method="post" action="/oauth/authorize">
  <input type="hidden" name="csrf" value="{{ csrf }}"/>
  <input type="hidden" name="client_id" value="{{ q.client_id }}"/>
  <input type="hidden" name="redirect_uri" value="{{ q.redirect_uri }}"/>
  <input type="hidden" name="scope" value="{{ scope }}"/>
  <input type="hidden" name="code_challenge" value="{{ q.code_challenge }}"/>
  <input type="hidden" name="state" value="{{ q.state.clone().unwrap_or_default() }}"/>
  <button type="submit" name="action" value="approve">Approve</button>
  <button type="submit" name="action" value="deny">Deny</button>
</form>
</body></html>
```

Add `askama = "0.12"` to `server/jot-server/Cargo.toml`.

- [ ] **Step 6: Mount all routes**

In `serve()`:

```rust
.route("/oauth/register",  axum::routing::post(oauth::register::handler))
.route("/oauth/authorize", axum::routing::get(oauth::authorize::get).post(oauth::authorize::post))
.route("/oauth/token",     axum::routing::post(oauth::token::handler))
.route("/oauth/revoke",    axum::routing::post(oauth::revoke::handler))
.route("/login",           axum::routing::post(oauth::session::login))
```

- [ ] **Step 7: End-to-end happy path test**

`server/jot-server/tests/oauth_e2e.rs`:

```rust
#[tokio::test]
async fn pkce_authorization_code_round_trip() {
    let app = test_helpers::spawn().await;
    // 1. Register a client.
    let client = app.post_json("/oauth/register", json!({
        "client_name": "test",
        "redirect_uris": ["http://127.0.0.1:4242/cb"],
    })).await;
    // 2. Login (issue session cookie) using a pre-baked device JWT.
    app.login_with_device(&app.device_token).await;
    // 3. Build PKCE pair.
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    // 4. GET /oauth/authorize, parse consent page, POST approve.
    let code = app.complete_authorize(&client["client_id"].as_str().unwrap(),
        "http://127.0.0.1:4242/cb", "notes:read", challenge).await;
    // 5. POST /oauth/token.
    let token = app.post_form("/oauth/token", &[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", "http://127.0.0.1:4242/cb"),
        ("client_id", client["client_id"].as_str().unwrap()),
        ("code_verifier", verifier),
    ]).await;
    assert!(token["access_token"].is_string());
    assert!(token["refresh_token"].is_string());
}
```

- [ ] **Step 8: Commit**

```bash
cargo test -p jot-server
git add server/jot-server
git commit -m "feat(jot-server): OAuth endpoints (register, authorize, token, revoke)"
```

---

### Task 6: Switch the Bearer auth layer to OAuth tokens

**Files:**
- Modify: `server/jot-server/src/auth.rs`

The C2 implementation accepted device JWTs and synthesized a fixed
scope set. Now it must accept either OAuth access tokens (scopes from
the `scope` claim) or device JWTs (legacy, transitional).

- [ ] **Step 1: Implement dual validation**

```rust
pub async fn extract_auth_context(
    state: &AppState,
    token: &str,
) -> Result<AuthContext, AppError> {
    // Try OAuth first.
    if let Ok(claims) = state.jwt.validate(token) {
        return Ok(AuthContext {
            identity_id: claims.sub,
            device_id: claims.device_id,
            scopes: claims.scope.split_whitespace()
                .map(String::from).collect(),
        });
    }
    // Fallback: device JWT (Phase A/B/C2 path).
    if let Ok(claims) = state.device_jwt.validate(token) {
        return Ok(AuthContext {
            identity_id: claims.identity_id,
            device_id: claims.device_id,
            scopes: legacy_device_scopes(),
        });
    }
    Err(AppError::unauthorized("invalid token"))
}

fn legacy_device_scopes() -> std::collections::BTreeSet<String> {
    // Same set jot-server C2 was using.
    [
        "notes:read","notes:write","boards:read","boards:write",
        "tasks:read","tasks:write","journal:read","journal:write",
        "audio:read","audio:write","link:manage",
    ].iter().map(|s| s.to_string()).collect()
}
```

- [ ] **Step 2: Add a test that covers both paths**

```rust
#[tokio::test]
async fn accepts_oauth_token() { /* … */ }
#[tokio::test]
async fn accepts_legacy_device_token() { /* … */ }
#[tokio::test]
async fn rejects_garbage() { /* … */ }
```

- [ ] **Step 3: Commit**

```bash
cargo test -p jot-server
git add server/jot-server
git commit -m "feat(jot-server): accept both OAuth and legacy device tokens"
```

---

### Task 7: Migrate `clients/jot-cli` to OAuth

**Files:**
- Create: `clients/jot-cli/src/oauth.rs`
- Modify: `clients/jot-cli/src/commands/login.rs` (or create if absent)
- Modify: `clients/jot-cli/src/main.rs`

- [ ] **Step 1: Implement the OAuth client flow**

```rust
//! OAuth Authorization Code + PKCE flow for jot-cli.

use anyhow::{Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest, Sha256};
use rand::RngCore;
use std::net::TcpListener;

pub struct LoginOutcome {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub scope: String,
}

pub async fn run(server_url: &str, scope: &str) -> Result<LoginOutcome> {
    // 1. Register a client dynamically (one client per machine, cached).
    let client = ensure_registered(server_url).await?;
    // 2. Build PKCE.
    let verifier = random_url_safe(32);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    // 3. Bind localhost listener for callback.
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/cb");
    let state_param = random_url_safe(16);
    // 4. Open browser to /oauth/authorize.
    let auth_url = format!(
        "{server_url}/oauth/authorize?response_type=code&client_id={cid}&\
         redirect_uri={ru}&scope={sc}&state={st}&\
         code_challenge={ch}&code_challenge_method=S256",
        cid = urlencoding::encode(&client.client_id),
        ru  = urlencoding::encode(&redirect_uri),
        sc  = urlencoding::encode(scope),
        st  = state_param,
        ch  = challenge,
    );
    println!("Opening {auth_url}");
    webbrowser::open(&auth_url).ok();
    // 5. Accept first callback request, parse `code`.
    let code = wait_for_callback(listener, &state_param)?;
    // 6. POST /oauth/token.
    let resp = reqwest::Client::new()
        .post(format!("{server_url}/oauth/token"))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("client_id", client.client_id.as_str()),
            ("code_verifier", verifier.as_str()),
        ])
        .send().await?
        .error_for_status()?
        .json::<TokenResponse>().await?;
    Ok(LoginOutcome {
        access_token: resp.access_token,
        refresh_token: resp.refresh_token,
        expires_in: resp.expires_in,
        scope: resp.scope,
    })
}

fn random_url_safe(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

// `ensure_registered`, `wait_for_callback`, `TokenResponse`: hand-roll
// or pull from the existing patterns in the codebase. Persist the
// registered client_id under ~/.config/jot/oauth_client.json so
// `jot login` doesn't re-register every time.
```

Deps: `webbrowser = "1"`, `urlencoding = "2"`.

- [ ] **Step 2: Persist tokens to the keyring**

After login, write:
- `access_token`, `refresh_token`, `expires_at` to
  `~/.config/jot/tokens.json` (refresh + metadata)
- the access token also to keyring entry `jot:default` so
  `jot-mcp-stdio` (Phase C3) picks it up unchanged.

- [ ] **Step 3: Auto-refresh helper**

```rust
pub async fn ensure_fresh(server_url: &str) -> Result<String> {
    let tokens = load_tokens()?;
    if tokens.expires_at > chrono::Utc::now() + chrono::Duration::seconds(30) {
        return Ok(tokens.access_token);
    }
    // Refresh.
    let resp = reqwest::Client::new()
        .post(format!("{server_url}/oauth/token"))
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", tokens.refresh_token.as_str()),
            ("client_id", tokens.client_id.as_str()),
        ])
        .send().await?
        .error_for_status()?
        .json::<TokenResponse>().await?;
    save_tokens(/* … */)?;
    Ok(resp.access_token)
}
```

Wire `ensure_fresh` into every HTTP call site in `clients/jot-cli`.

- [ ] **Step 4: New `jot login` subcommand**

```rust
// commands/login.rs
pub async fn run(server_url: String) -> Result<()> {
    let scope = "notes:read notes:write boards:read boards:write \
                 tasks:read tasks:write journal:read journal:write \
                 audio:read audio:write link:manage";
    let out = crate::oauth::run(&server_url, scope).await?;
    crate::oauth::save_tokens(&out, &server_url)?;
    println!("Logged in. Token expires in {}s.", out.expires_in);
    Ok(())
}
```

- [ ] **Step 5: Verify end-to-end**

Run jot-server, then:

```bash
cargo run -p jot-cli -- login --server http://127.0.0.1:3001
```

Browser opens → approve consent → cli prints "Logged in".

Then a token-gated call:

```bash
cargo run -p jot-cli -- list
```

Expected: works (auto-refresh kicks in once first access expires).

- [ ] **Step 6: Commit**

```bash
git add clients/jot-cli
git commit -m "feat(jot-cli): OAuth Auth Code + PKCE login"
```

---

### Task 8: Migrate `clients/jot-tui` to the same flow

**Files:**
- Modify: `clients/jot-tui/src/...`

- [ ] **Step 1: Reuse `clients/jot-cli/src/oauth.rs`**

If `jot-tui` is a separate crate (Phase A note: extraction was deferred),
extract `oauth` into a small shared crate `clients/jot-auth` and re-use
from both `jot-cli` and `jot-tui`. Otherwise, both already share
sources — no work.

- [ ] **Step 2: Replace the JWT-config-file login flow with a call to `oauth::run`**

- [ ] **Step 3: Commit**

```bash
git add clients/
git commit -m "feat(jot-tui): OAuth login flow"
```

---

### Task 9: Update `clients/jot-mcp-stdio` to refresh tokens automatically

**Files:**
- Modify: `clients/jot-mcp-stdio/src/bridge.rs`
- Modify: `clients/jot-mcp-stdio/src/http_ops.rs`

- [ ] **Step 1: Read token from the same `~/.config/jot/tokens.json` as jot-cli**

Replace the keyring read in `Config::load_token` with a tokens-file read,
or keep keyring as an option. Either way: detect expiry and call
`/oauth/token` (refresh_token grant) when needed. Re-use the same
helper as `clients/jot-cli/src/oauth.rs::ensure_fresh`.

- [ ] **Step 2: Verify the bridge survives a forced expiry**

Set the access token expiry to 5 seconds in jot-server (env override),
then send two MCP requests 10 seconds apart. The second must succeed
via auto-refresh.

- [ ] **Step 3: Commit**

```bash
git add clients/jot-mcp-stdio
git commit -m "feat(jot-mcp-stdio): auto-refresh OAuth tokens"
```

---

### Task 10: Open the PR

**Files:** none

- [ ] **Step 1: Push and open**

```bash
git push -u origin feat/oauth
gh pr create --title "feat(oauth): OAuth 2.1 + PKCE + DCR (Phase C4)" --body "$(cat <<'EOF'
## Summary
- New `server/auth` crate: PKCE S256, Ed25519 JWT issuer, code/refresh helpers, RFC 7591 DCR.
- jot-server endpoints: `/.well-known/oauth-authorization-server`, `/.well-known/oauth-protected-resource`, `/oauth/register`, `/oauth/authorize` (GET consent page + POST decision), `/oauth/token` (auth_code + refresh_token grants), `/oauth/revoke`, `/login` (session cookie issuance from device JWT).
- Bearer auth layer now accepts both OAuth tokens (scopes from `scope` claim) and legacy device JWTs (fixed scope set). The transitional accepts-both behaviour ends in Phase C5.
- `clients/jot-cli`, `clients/jot-tui`, `clients/jot-mcp-stdio` all migrated to OAuth: `jot login` opens browser, completes Auth Code + PKCE, persists tokens; auto-refresh on every call.

Implements Phase C4 of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Test plan
- [ ] `cargo test --workspace` green.
- [ ] Manual: `jot login` opens browser, consent page renders, callback exchanges code, tokens persist.
- [ ] Manual: `jot list` works after token expiry (auto-refresh).
- [ ] Manual: `jot-mcp` over stdio survives a forced 5s expiry.
- [ ] `curl /.well-known/oauth-authorization-server` returns valid metadata.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```
