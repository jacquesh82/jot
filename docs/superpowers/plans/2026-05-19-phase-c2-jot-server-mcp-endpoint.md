# Phase C2 — `jot-server` binary + `/mcp` endpoint Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Promote the embedded axum server from `clients/jot-cli` into a
new top-level binary crate `server/jot-server`. Add a Streamable HTTP
MCP endpoint at `/mcp` that delegates to `server/mcp-core`. Move the
existing HTTP routes under `/api/v1/*`. Remove the cross-boundary
dependency `clients/jot-cli → server/api`.

**Architecture:** `server/jot-server` is a thin binary that wires axum
+ tokio + routes from `server/api` + an MCP router from `server/mcp-core`
behind a single `axum::Router`. Authentication for both the HTTP and
MCP surfaces uses the existing device-JWT mechanism (OAuth lands in C4
and replaces the JWT auth extractor in one shot).

**Tech Stack:** Rust, axum 0.7, tokio, `rmcp` axum integration helpers
or hand-rolled Streamable HTTP, `server/mcp-core`.

**Pre-requisites:**
- Phase A merged.
- Phase B merged.
- Phase C1 merged.
- Branch `feat/jot-server` cut from `main`.

**Out of scope:**
- OAuth (Phase C4).
- `jot-mcp` stdio binary (Phase C3).

---

### Task 1: Audit `clients/jot-cli/src/commands/serve.rs`

**Files:** none (read-only)

- [ ] **Step 1: Inspect the current `serve` subcommand**

Read `clients/jot-cli/src/commands/serve.rs` and any helpers it imports
from `server/api`. Note:
- How the axum router is constructed.
- How configuration (port, registration mode, DB path) is loaded.
- Where the SPA-embedded `rust-embed` static assets are mounted.
- Any signal-handling or graceful-shutdown code.

This becomes the seed for `server/jot-server/src/main.rs`. Capture the
list of touchpoints in a working note (`/tmp/serve-audit.txt`) before
moving on.

- [ ] **Step 2: Inspect `server/api/src/lib.rs`**

Identify the public function (likely `pub fn router(state: AppState) ->
Router`) that builds the route tree. This is what `jot-server` will call.

If `server/api` exposes only handlers but no top-level router builder,
plan a Task 2 sub-step to add one.

---

### Task 2: Scaffold `server/jot-server` crate

**Files:**
- Create: `server/jot-server/Cargo.toml`
- Create: `server/jot-server/src/main.rs`
- Modify: `Cargo.toml` (root members)

- [ ] **Step 1: Create the crate**

```bash
mkdir -p server/jot-server/src
```

`server/jot-server/Cargo.toml`:

```toml
[package]
name = "jot-server"
version.workspace = true
edition.workspace = true

[[bin]]
name = "jot-server"
path = "src/main.rs"

[dependencies]
api          = { path = "../api" }
storage      = { path = "../storage" }
mcp-core     = { path = "../mcp-core" }
jot-core     = { path = "../../shared/jot-core" }
jot-protocol = { path = "../../shared/jot-protocol" }
axum         = { version = "0.7", features = ["macros"] }
tokio        = { version = "1", features = ["full"] }
tower        = "0.4"
tower-http   = { version = "0.5", features = ["cors", "trace"] }
tracing      = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
clap         = { version = "4", features = ["derive"] }
anyhow       = "1"
serde        = { version = "1", features = ["derive"] }
serde_json   = "1"
```

- [ ] **Step 2: Add to workspace `members`**

In root `Cargo.toml`:

```toml
members = [
    "shared/jot-core",
    "shared/jot-protocol",
    "server/detect",
    "server/storage",
    "server/api",
    "server/mcp-core",
    "server/jot-server",
    "clients/jot-cli",
    "clients/mobile-ffi",
]
```

- [ ] **Step 3: Write `main.rs` stub**

```rust
//! `jot-server` — the jot HTTP and MCP server.

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(name = "jot-server", version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Parser)]
enum Cmd {
    /// Run the HTTP + MCP server.
    Serve(ServeArgs),
    /// Dump the OpenAPI spec to stdout.
    Openapi,
}

#[derive(clap::Args)]
struct ServeArgs {
    #[arg(long, default_value = "0.0.0.0:3000")]
    bind: String,
    #[arg(long)]
    db: Option<String>,
    #[arg(long)]
    open_registration: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Serve(args) => serve(args).await,
        Cmd::Openapi => openapi(),
    }
}

async fn serve(_args: ServeArgs) -> Result<()> {
    anyhow::bail!("serve: not implemented yet (Task 3)");
}

fn openapi() -> Result<()> {
    use utoipa::OpenApi;
    let json = jot_protocol::ApiDoc::openapi().to_pretty_json()?;
    println!("{json}");
    Ok(())
}
```

- [ ] **Step 4: Verify build**

Run: `cargo build -p jot-server`
Expected: succeeds. The `openapi` subcommand replaces the standalone
`gen-openapi` binary from Phase B once C2 ships; for now both exist.

- [ ] **Step 5: Commit**

```bash
git add server/jot-server Cargo.toml
git commit -m "feat(jot-server): scaffold binary crate"
```

---

### Task 3: Implement `serve` — port the existing axum bootstrap

**Files:**
- Modify: `server/jot-server/src/main.rs`
- Possibly modify: `server/api/src/lib.rs` (expose a `router(state)` fn)

- [ ] **Step 1: Ensure `server/api` exposes a router constructor**

If not already public, add to `server/api/src/lib.rs`:

```rust
pub fn router(state: api::AppState) -> axum::Router {
    // Move the existing route registration code here from
    // wherever serve.rs currently constructs it.
    …
}
```

Adjust the exact signature to whatever `AppState` looks like in current
code.

- [ ] **Step 2: Port the bootstrap from `clients/jot-cli/src/commands/serve.rs`**

Replace `serve` in `server/jot-server/src/main.rs`:

```rust
async fn serve(args: ServeArgs) -> Result<()> {
    let db_path = args.db.unwrap_or_else(default_db_path);
    let pool = storage::open_pool(&db_path).await?;
    storage::migrate(&pool).await?;

    let state = api::AppState::new(pool, api::Config {
        open_registration: args.open_registration,
        // …mirror whatever clients/jot-cli/.../serve.rs currently sets
    });

    let app = axum::Router::new()
        .nest("/api/v1", api::router(state.clone()))
        // SPA static files + websocket route handling stay here too —
        // copy from clients/jot-cli/src/commands/serve.rs
        ;

    let listener = tokio::net::TcpListener::bind(&args.bind).await?;
    tracing::info!(addr = %args.bind, "jot-server listening");
    axum::serve(listener, app).await?;
    Ok(())
}

fn default_db_path() -> String {
    // Same default as clients/jot-cli used.
    "jot.db".into()
}
```

- [ ] **Step 3: Verify it starts**

Run:

```bash
cargo run -p jot-server -- serve --bind 127.0.0.1:3001 --db /tmp/jot-c2.db &
SERVER_PID=$!
sleep 2
curl -sf http://127.0.0.1:3001/api/v1/health
kill $SERVER_PID
```

Expected: `200 OK` from the health endpoint.

- [ ] **Step 4: Commit**

```bash
git add server/jot-server server/api
git commit -m "feat(jot-server): port axum bootstrap from cli/serve"
```

---

### Task 4: Add the `/mcp` Streamable HTTP endpoint

**Files:**
- Create: `server/jot-server/src/mcp.rs`
- Modify: `server/jot-server/src/main.rs`

- [ ] **Step 1: Wire the rmcp Streamable HTTP transport**

Consult the `rmcp` crate's axum integration docs for the helper that
turns a `ServerHandler` into an `axum::Router` mounted at a path. The
exact API depends on rmcp version pinned in C1.

`server/jot-server/src/mcp.rs`:

```rust
use anyhow::Result;
use mcp_core::{AuthContext, JotOps, McpServer};
use std::sync::Arc;

/// Build the MCP sub-router. Returns an axum Router to be nested under
/// `/mcp` by the caller.
pub fn router<O: JotOps + 'static>(ops: Arc<O>) -> axum::Router {
    // The AuthContext supplier reads from a request extension that the
    // auth middleware inserts. See `auth_middleware` below.
    let server = McpServer {
        ops,
        auth: Arc::new(|| {
            // Per-request retrieval from task-local storage; rmcp's
            // axum bridge typically exposes this via RequestContext.
            // Concrete code depends on the SDK.
            todo!("read AuthContext from task-local or request ext")
        }),
    };

    // rmcp's helper: e.g. `rmcp::transport::streamable_http::axum_router(server)`
    // — name and signature vary; check the version pinned in Phase C1.
    rmcp::transport::streamable_http::axum_router(server)
}
```

- [ ] **Step 2: Implement `JotOps` for the production storage**

Create `server/jot-server/src/ops.rs`:

```rust
use anyhow::Result;
use async_trait::async_trait;
use mcp_core::{AuthContext, JotOps, McpError};
use std::sync::Arc;
use uuid::Uuid;
// …import every DTO type referenced by JotOps

pub struct StorageOps {
    pub pool: sqlx::SqlitePool,
}

#[async_trait]
impl JotOps for StorageOps {
    // For each method: call the corresponding storage::* function and
    // map errors via .map_err(|e| McpError::Backend(e.into())).
    async fn list_notes(&self, ctx: &AuthContext, q: NotesQuery)
        -> Result<Vec<NoteMetadata>, McpError>
    {
        storage::notes::list(&self.pool, ctx.identity_id, q)
            .await
            .map_err(|e| McpError::Backend(e.into()))
    }
    // … same template for every other JotOps method
}
```

If the matching `storage::*` function doesn't exist, factor the logic
out of the corresponding `server/api/src/routes/*.rs` handler so both
HTTP routes and MCP share the same backend code path.

- [ ] **Step 3: Mount `/mcp` in `serve()`**

In `server/jot-server/src/main.rs::serve`:

```rust
let ops = Arc::new(crate::ops::StorageOps { pool: pool.clone() });
let mcp_router = crate::mcp::router(ops);

let app = axum::Router::new()
    .nest("/api/v1", api::router(state.clone()))
    .nest("/mcp", mcp_router)
    // SPA, ws, etc.
    .layer(crate::auth::layer(state.clone()));
```

- [ ] **Step 4: Implement an auth layer**

Create `server/jot-server/src/auth.rs`. It extracts the Bearer JWT from
the `Authorization` header (reuse the existing JWT logic from
`server/api/src/...`), validates it, and inserts an `AuthContext` into
the request extensions for downstream handlers (including the MCP
endpoint).

For now, scopes for device JWTs are derived from a hard-coded "all
non-admin" set (`notes:*`, `boards:*`, `tasks:*`, `journal:*`,
`audio:*`, `link:manage`). OAuth in C4 will populate proper scopes
from the token claims.

- [ ] **Step 5: Smoke-test MCP**

Run the server, then with a known JWT:

```bash
TOKEN=$(jot whoami --json | jq -r .token)  # or however the CLI exposes it
curl -sf -X POST http://127.0.0.1:3001/mcp \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{}}}'
```

Expected: a JSON-RPC response with `serverInfo.name = "jot"`.

- [ ] **Step 6: Commit**

```bash
git add server/jot-server
git commit -m "feat(jot-server): wire /mcp Streamable HTTP endpoint"
```

---

### Task 5: Migrate scripts and CI to use `jot-server`

**Files:**
- Modify: `scripts/jot-server.sh`
- Modify: `.github/workflows/ci.yml`
- Modify: `scripts/build-*.sh` (binary artifacts)

- [ ] **Step 1: Update `scripts/jot-server.sh`**

Replace the body so it runs `cargo run -p jot-server -- serve` (or the
compiled binary in `dist/`) instead of `cargo run -p cli -- serve`.

- [ ] **Step 2: Update release build scripts**

In `scripts/build-linux-x86_64.sh`, `build-linux-aarch64.sh`,
`build-macos-*.sh`, `build-windows-x86_64.sh`, `build-all.sh`:

- Build both `-p jot-cli` (the `jot` binary) **and** `-p jot-server` (the
  `jot-server` binary).
- Copy both to `dist/`.

- [ ] **Step 3: Update CI smoke test if present**

If `ci.yml` runs a server smoke test, change it to invoke `jot-server`.

- [ ] **Step 4: Verify**

```bash
bash scripts/build-linux-x86_64.sh   # or appropriate for your host
ls -lh dist/
```

Expected: both `jot` and `jot-server` binaries present.

- [ ] **Step 5: Commit**

```bash
git add scripts .github/workflows
git commit -m "build: produce jot-server binary alongside jot"
```

---

### Task 6: Remove `serve` from `clients/jot-cli` and drop the `api` dependency

**Files:**
- Delete: `clients/jot-cli/src/commands/serve.rs`
- Modify: `clients/jot-cli/src/commands/mod.rs`
- Modify: `clients/jot-cli/src/main.rs`
- Modify: `clients/jot-cli/Cargo.toml`

- [ ] **Step 1: Remove the `Serve` subcommand**

In `clients/jot-cli/src/main.rs`, remove the `Serve { … }` variant from
the `Cmd` enum and the matching arm in the dispatcher.

In `clients/jot-cli/src/commands/mod.rs`, remove `pub mod serve;`.

Delete the file:

```bash
git rm clients/jot-cli/src/commands/serve.rs
```

- [ ] **Step 2: Add a friendly hint when users type `jot serve`**

Catch unknown subcommands via clap's default behaviour — it already
prints a helpful error. Verify the error mentions `jot-server` as the
replacement. If not, customize:

In `main.rs`, before `Cli::parse()`:

```rust
if std::env::args().nth(1).as_deref() == Some("serve") {
    eprintln!("`jot serve` was removed. Use `jot-server serve` instead.");
    std::process::exit(2);
}
```

- [ ] **Step 3: Drop the `api` dep**

In `clients/jot-cli/Cargo.toml`, remove:

```toml
api = { path = "../../server/api" }
```

- [ ] **Step 4: Verify there are no remaining `use api::` imports**

```bash
grep -rn '^use api::' clients/jot-cli/src/
```

Expected: no output. If anything remains, refactor it to use either
`reqwest` against the live server or `jot-protocol` types directly.

- [ ] **Step 5: Verify the workspace still builds and tests pass**

```bash
cargo build --workspace --all-targets
cargo test --workspace --no-fail-fast
```

- [ ] **Step 6: Commit**

```bash
git add clients/jot-cli
git commit -m "refactor(jot-cli): drop embedded server; users run jot-server"
```

---

### Task 7: Update docs

**Files:**
- Modify: `README.md`
- Modify: `CLAUDE.md`
- Modify: `CONTEXT.md`

- [ ] **Step 1: Update install / quickstart**

In `README.md`, wherever `jot serve` appears, replace with `jot-server
serve`. Add a note explaining the split: `jot` is the client CLI,
`jot-server` is the daemon.

- [ ] **Step 2: Update CLAUDE.md**

Replace any references in `CLAUDE.md` (mobile/dev workflow sections)
that assume `jot serve`.

- [ ] **Step 3: Update CONTEXT.md**

Note the new binary in the project state.

- [ ] **Step 4: Commit**

```bash
git add README.md CLAUDE.md CONTEXT.md
git commit -m "docs: replace `jot serve` with `jot-server serve`"
```

---

### Task 8: Open the PR

**Files:** none

- [ ] **Step 1: Push and open**

```bash
git push -u origin feat/jot-server
gh pr create --title "feat(jot-server): extract binary + /mcp endpoint (Phase C2)" --body "$(cat <<'EOF'
## Summary
- New `server/jot-server` binary crate. Routes mount under `/api/v1/*`, MCP under `/mcp` (Streamable HTTP).
- `clients/jot-cli` no longer embeds the axum server. `jot serve` is removed; users run `jot-server serve` instead. This resolves the Phase A cross-boundary dependency.
- `jot-server openapi` replaces `cargo run -p jot-protocol --bin gen-openapi`. Both work; the standalone binary is kept for now and dropped in a follow-up cleanup.
- Production `StorageOps` implements `mcp_core::JotOps` against `server/storage`.
- Bearer-JWT auth layer extracts an `AuthContext` for both HTTP and MCP handlers. Scopes are hard-coded to "all non-admin" until OAuth lands in C4.

Implements Phase C2 of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Out of scope
- OAuth (Phase C4).
- stdio MCP bridge (`jot-mcp` binary, Phase C3).
- Full retirement of the standalone `gen-openapi` binary (follow-up).

## Test plan
- [ ] `cargo build --workspace --all-targets` green.
- [ ] `cargo test --workspace` matches baseline.
- [ ] `cargo run -p jot-server -- serve` boots, `/api/v1/health` returns 200.
- [ ] `curl /mcp` with `initialize` returns a JSON-RPC response naming "jot".
- [ ] Release scripts produce both `jot` and `jot-server` binaries in `dist/`.
- [ ] Mobile + SPA still build (no surface change for them in this PR).

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```
