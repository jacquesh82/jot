# Phase C3 — `jot-mcp-stdio` HTTP-bridge binary Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the `jot-mcp` binary: a local process launched by Claude
Desktop / Claude Code over stdio. It exposes the full MCP surface (same
tools and resources as `server/mcp-core`) by **bridging over HTTP** to a
remote `jot-server`. No direct storage access — this is a
lightweight installable binary that travels with the CLI.

**Architecture:** `clients/jot-mcp-stdio` implements `JotOps` against a
`reqwest` HTTP client targeting `${JOT_SERVER_URL}/api/v1/*`, then wraps
that with the *same* `mcp_core::McpServer` used by `jot-server`. Stdio
transport via `rmcp::transport::stdio`. Auth via a Bearer token read
from the OS keyring (written by the CLI during `jot login` or by a
dedicated `jot mcp login`).

**Tech Stack:** Rust, `rmcp` (stdio transport), `reqwest`, `keyring`
(OS-native secret storage), `clap`, `mcp-core`, `jot-protocol`.

**Pre-requisites:**
- Phase A merged.
- Phase B merged (`jot-protocol` types and `openapi.json` exist).
- Phase C1 merged (`mcp-core::JotOps` + `McpServer` exist).
- Phase C2 merged (`jot-server` exposes `/api/v1/*` and the device JWT
  auth works end-to-end).
- Branch `feat/jot-mcp-stdio` cut from `main`.

**Out of scope:**
- OAuth (C4) — Phase C3 reuses the existing device JWT and falls back
  to a token in the keyring under the key `jot:default`.

---

### Task 1: Scaffold `clients/jot-mcp-stdio` crate

**Files:**
- Create: `clients/jot-mcp-stdio/Cargo.toml`
- Create: `clients/jot-mcp-stdio/src/main.rs`
- Create: `clients/jot-mcp-stdio/src/http_ops.rs`
- Create: `clients/jot-mcp-stdio/src/config.rs`
- Modify: `Cargo.toml` (root members)

- [ ] **Step 1: Create directory and manifest**

```bash
mkdir -p clients/jot-mcp-stdio/src
```

`clients/jot-mcp-stdio/Cargo.toml`:

```toml
[package]
name = "jot-mcp-stdio"
version.workspace = true
edition.workspace = true

[[bin]]
name = "jot-mcp"
path = "src/main.rs"

[dependencies]
mcp-core     = { path = "../../server/mcp-core" }
jot-protocol = { path = "../../shared/jot-protocol" }
jot-core     = { path = "../../shared/jot-core" }
rmcp         = "0.1"
tokio        = { version = "1", features = ["full"] }
reqwest      = { version = "0.12", features = ["json", "rustls-tls"], default-features = false }
serde        = { version = "1", features = ["derive"] }
serde_json   = "1"
async-trait  = "0.1"
anyhow       = "1"
thiserror    = "1"
keyring      = "3"
clap         = { version = "4", features = ["derive"] }
tracing      = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
uuid         = { version = "1", features = ["v4"] }
chrono       = "0.4"
url          = "2"
```

Pin the same `rmcp` version that Phase C1 pinned — check
`server/mcp-core/Cargo.toml`.

- [ ] **Step 2: Add to root workspace `members`**

```toml
"clients/jot-mcp-stdio",
```

- [ ] **Step 3: Stub `main.rs`**

```rust
//! `jot-mcp` — stdio MCP bridge to a remote jot-server.

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(name = "jot-mcp", version)]
struct Cli {
    /// jot-server URL. Falls back to $JOT_SERVER_URL, then
    /// to ~/.config/jot/config.toml's `server_url`.
    #[arg(long)]
    server: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr) // stdio is the MCP channel
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cli = Cli::parse();
    bridge::run(cli.server).await
}

mod bridge;
mod config;
mod http_ops;
```

- [ ] **Step 4: Verify build (stubs)**

Create empty `bridge.rs`, `config.rs`, `http_ops.rs` so compilation
succeeds:

```bash
for m in bridge config http_ops; do
  printf '//! `%s` — populated next.\n' "$m" > clients/jot-mcp-stdio/src/$m.rs
done
```

Run: `cargo build -p jot-mcp-stdio`
Expected: fails because `main.rs` references items not yet defined.
Add minimal stubs to `bridge.rs`:

```rust
use anyhow::Result;

pub async fn run(_server: Option<String>) -> Result<()> {
    anyhow::bail!("bridge::run not implemented yet (Task 4)");
}
```

Run again: `cargo build -p jot-mcp-stdio`
Expected: succeeds.

- [ ] **Step 5: Commit**

```bash
git add clients/jot-mcp-stdio Cargo.toml
git commit -m "feat(jot-mcp-stdio): scaffold crate"
```

---

### Task 2: Implement configuration loading

**Files:**
- Modify: `clients/jot-mcp-stdio/src/config.rs`

- [ ] **Step 1: Write `Config` loader**

```rust
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server_url: String,
    /// Override of the keyring entry name. Default: "jot".
    #[serde(default = "default_keyring_service")]
    pub keyring_service: String,
    /// Override of the keyring account name. Default: "default".
    #[serde(default = "default_keyring_account")]
    pub keyring_account: String,
}

fn default_keyring_service() -> String { "jot".into() }
fn default_keyring_account() -> String { "default".into() }

impl Config {
    pub fn load(cli_server: Option<String>) -> Result<Self> {
        // Priority: CLI flag → $JOT_SERVER_URL → config file.
        let path = config_path();
        let mut cfg: Config = if path.exists() {
            let raw = std::fs::read_to_string(&path)
                .with_context(|| format!("read {}", path.display()))?;
            toml::from_str(&raw)
                .with_context(|| format!("parse {}", path.display()))?
        } else {
            Config {
                server_url: String::new(),
                keyring_service: default_keyring_service(),
                keyring_account: default_keyring_account(),
            }
        };

        if let Some(url) = cli_server {
            cfg.server_url = url;
        } else if let Ok(url) = std::env::var("JOT_SERVER_URL") {
            cfg.server_url = url;
        }

        if cfg.server_url.is_empty() {
            anyhow::bail!(
                "no jot-server URL: pass --server, set JOT_SERVER_URL, \
                 or add `server_url = \"…\"` to {}",
                path.display()
            );
        }
        Ok(cfg)
    }

    pub fn load_token(&self) -> Result<String> {
        let entry = keyring::Entry::new(&self.keyring_service, &self.keyring_account)
            .context("open keyring entry")?;
        entry.get_password()
            .context("no token in keyring: run `jot login` first")
    }
}

fn config_path() -> PathBuf {
    dirs::config_dir()
        .map(|d| d.join("jot").join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("jot.toml"))
}
```

Add `dirs = "5"` and `toml = "0.8"` to `Cargo.toml`.

- [ ] **Step 2: Verify build + commit**

```bash
cargo build -p jot-mcp-stdio
git add clients/jot-mcp-stdio
git commit -m "feat(jot-mcp-stdio): config loader + keyring token retrieval"
```

---

### Task 3: Implement `HttpOps` (the `JotOps` HTTP bridge)

**Files:**
- Modify: `clients/jot-mcp-stdio/src/http_ops.rs`

`HttpOps` is one HTTP call per `JotOps` method. ~24 methods. The plan
shows the template for 3 methods; replicate for the rest.

- [ ] **Step 1: Build the client struct**

```rust
use anyhow::Result;
use async_trait::async_trait;
use mcp_core::{AuthContext, JotOps, McpError};
use reqwest::{Client, header};
use uuid::Uuid;
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    journal::JournalNoteResponse,
    link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    shares::DekResponse,
    suggestions::SuggestionHit,
};

pub struct HttpOps {
    base: String,
    client: Client,
    token: String,
}

impl HttpOps {
    pub fn new(base: String, token: String) -> Result<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("Bearer {token}"))?,
        );
        let client = Client::builder()
            .default_headers(headers)
            .build()?;
        Ok(Self { base, client, token })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{}", self.base.trim_end_matches('/'), path)
    }

    async fn map<T: serde::de::DeserializeOwned>(
        resp: reqwest::Response,
    ) -> Result<T, McpError> {
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(match status.as_u16() {
                401 => McpError::Unauthorized("token rejected by jot-server"),
                404 => McpError::NotFound(body),
                422 => McpError::InvalidArgument(body),
                _   => McpError::Backend(anyhow::anyhow!("{status}: {body}")),
            });
        }
        resp.json::<T>().await
            .map_err(|e| McpError::Backend(e.into()))
    }
}
```

- [ ] **Step 2: Implement `JotOps` — show 3 representative methods**

Append to `http_ops.rs`:

```rust
#[async_trait]
impl JotOps for HttpOps {
    async fn list_notes(&self, _: &AuthContext, q: NotesQuery)
        -> Result<Vec<NoteMetadata>, McpError>
    {
        let resp = self.client.get(self.url("/notes"))
            .query(&q)
            .send().await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map(resp).await
    }

    async fn get_note(&self, _: &AuthContext, id: Uuid)
        -> Result<NoteMetadata, McpError>
    {
        let resp = self.client.get(self.url(&format!("/notes/{id}")))
            .send().await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map(resp).await
    }

    async fn create_note(&self, _: &AuthContext, body: CreateNoteBody)
        -> Result<NoteMetadata, McpError>
    {
        let resp = self.client.post(self.url("/notes"))
            .json(&body).send().await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map(resp).await
    }

    // …implement the remaining ~21 methods following the same template.
    // For binary endpoints (download_blob / upload_blob), use
    // `.bytes()` and `.body(Vec<u8>)` instead of `.json()`.
}
```

- [ ] **Step 3: Implement every remaining method**

The full list is in `server/mcp-core/src/ops.rs` (the trait definition).
Methods that map 1-to-1 to existing HTTP routes:

| `JotOps` method        | HTTP route                                          |
|------------------------|-----------------------------------------------------|
| `list_notes`           | `GET    /notes?…`                                   |
| `get_note`             | `GET    /notes/{id}`                                |
| `create_note`          | `POST   /notes`                                     |
| `patch_note`           | `PATCH  /notes/{id}`                                |
| `delete_note`          | `DELETE /notes/{id}`                                |
| `search`               | `GET    /suggestions/related?query=…&limit=…`       |
| `list_blocks`          | `GET    /notes/{note_id}/blocks`                    |
| `create_block`         | `POST   /notes/{note_id}/blocks`                    |
| `patch_block`          | `PATCH  /blocks/{id}`                               |
| `move_block`           | `POST   /blocks/{id}/move`                          |
| `delete_block`         | `DELETE /blocks/{id}`                               |
| `list_boards`          | `GET    /boards`                                    |
| `get_board`            | `GET    /boards/{id}`                               |
| `create_board`         | `POST   /boards`                                    |
| `patch_board`          | `PATCH  /boards/{id}`                               |
| `delete_board`         | `DELETE /boards/{id}`                               |
| `open_today_journal`   | `POST   /journal/open-today`                        |
| `list_journal`         | `GET    /journal?since=…`                           |
| `download_blob`        | `GET    /notes/{note_id}/blob`                      |
| `upload_blob`          | `PUT    /notes/{note_id}/blob`                      |
| `link_init`            | `POST   /link/init`                                 |
| `link_status`          | `GET    /link/by-code/{code}/status`                |
| `link_info`            | `GET    /link/by-code/{code}`                       |
| `get_dek`              | `GET    /notes/{note_id}/dek`                       |

If any of these route paths don't match the actual current routes in
`server/api`, the table is the source of truth for what `HttpOps`
expects — adjust either the table or the routes so they agree before
the PR lands.

- [ ] **Step 4: Verify build + commit**

```bash
cargo build -p jot-mcp-stdio
git add clients/jot-mcp-stdio
git commit -m "feat(jot-mcp-stdio): HttpOps bridge (HTTP → JotOps)"
```

---

### Task 4: Wire stdio transport + `McpServer`

**Files:**
- Modify: `clients/jot-mcp-stdio/src/bridge.rs`

- [ ] **Step 1: Implement `bridge::run`**

```rust
use anyhow::Result;
use mcp_core::{AuthContext, McpServer};
use std::sync::Arc;
use uuid::Uuid;
use std::collections::BTreeSet;

pub async fn run(cli_server: Option<String>) -> Result<()> {
    let cfg = crate::config::Config::load(cli_server)?;
    let token = cfg.load_token()?;
    let ops = Arc::new(crate::http_ops::HttpOps::new(cfg.server_url.clone(), token.clone())?);

    // For C3, the device JWT carries identity/device IDs as claims —
    // decode them to populate AuthContext. Scopes match jot-server's
    // C2 hard-coded "all non-admin" set.
    let auth = parse_auth(&token)?;
    let server = McpServer {
        ops,
        auth: Arc::new(move || auth.clone()),
    };

    // Stdio transport from rmcp. Exact API per the version pinned in C1.
    rmcp::transport::stdio::serve(server).await?;
    Ok(())
}

fn parse_auth(token: &str) -> Result<AuthContext> {
    use jsonwebtoken::{decode, DecodingKey, Validation, Algorithm};
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Claims {
        identity_id: Uuid,
        device_id: Uuid,
    }
    // jot device JWTs are signed Ed25519, but `jot-mcp` does not
    // verify them — that's jot-server's job. We only decode the
    // payload to extract IDs for AuthContext.
    let mut v = Validation::new(Algorithm::EdDSA);
    v.insecure_disable_signature_validation();
    v.validate_exp = false;
    let token_data = decode::<Claims>(token, &DecodingKey::from_secret(&[]), &v)?;

    let scopes: BTreeSet<String> = [
        "notes:read", "notes:write",
        "boards:read", "boards:write",
        "tasks:read",  "tasks:write",
        "journal:read","journal:write",
        "audio:read",  "audio:write",
        "link:manage",
    ].into_iter().map(String::from).collect();

    Ok(AuthContext {
        identity_id: token_data.claims.identity_id,
        device_id: token_data.claims.device_id,
        scopes,
    })
}
```

Add `jsonwebtoken = { version = "10", features = ["rust_crypto"] }` to
`Cargo.toml`.

- [ ] **Step 2: Verify build**

Run: `cargo build -p jot-mcp-stdio`
Expected: succeeds.

- [ ] **Step 3: Manual end-to-end smoke test**

Pre-conditions: `jot-server` is running locally on `:3001`, a device JWT
is stored in the keyring at `jot:default` (use `jot login` or set
manually for the smoke test).

```bash
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{}}}' \
  | cargo run -q -p jot-mcp-stdio -- --server http://127.0.0.1:3001
```

Expected: a JSON line on stdout with `serverInfo.name = "jot"`.

- [ ] **Step 4: Commit**

```bash
git add clients/jot-mcp-stdio
git commit -m "feat(jot-mcp-stdio): stdio transport + McpServer wiring"
```

---

### Task 5: Add `jot mcp install` subcommand to the CLI

**Files:**
- Create: `clients/jot-cli/src/commands/mcp.rs`
- Modify: `clients/jot-cli/src/commands/mod.rs`
- Modify: `clients/jot-cli/src/main.rs`

This is a UX nicety: one command that detects the user's MCP-capable
client (Claude Desktop, Claude Code) and writes the right config entry.

- [ ] **Step 1: Implement the subcommand**

```rust
//! `jot mcp install` — register `jot-mcp` with the local MCP host.

use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

pub fn run(target: Target, server: Option<String>) -> Result<()> {
    let exe = which::which("jot-mcp")
        .context("jot-mcp binary not found in $PATH")?;
    let server_url = server.unwrap_or_else(|| "http://127.0.0.1:3000".into());
    let entry = json!({
        "command": exe.to_string_lossy(),
        "args": ["--server", server_url],
    });
    let config_path = config_path_for(target)?;
    let mut cfg: Value = if config_path.exists() {
        serde_json::from_str(&fs::read_to_string(&config_path)?)?
    } else {
        json!({})
    };
    cfg["mcpServers"]["jot"] = entry;
    fs::create_dir_all(config_path.parent().unwrap())?;
    fs::write(&config_path, serde_json::to_string_pretty(&cfg)?)?;
    println!("Installed jot MCP server in {}", config_path.display());
    Ok(())
}

#[derive(clap::ValueEnum, Clone, Copy)]
pub enum Target { ClaudeDesktop, ClaudeCode }

fn config_path_for(target: Target) -> Result<PathBuf> {
    let home = dirs::home_dir().context("no home dir")?;
    Ok(match target {
        Target::ClaudeDesktop => {
            #[cfg(target_os = "macos")]
            { home.join("Library/Application Support/Claude/claude_desktop_config.json") }
            #[cfg(target_os = "linux")]
            { home.join(".config/Claude/claude_desktop_config.json") }
            #[cfg(target_os = "windows")]
            { home.join("AppData/Roaming/Claude/claude_desktop_config.json") }
        },
        Target::ClaudeCode => home.join(".config/claude-code/mcp.json"),
    })
}
```

Add `which = "6"` to `clients/jot-cli/Cargo.toml`.

- [ ] **Step 2: Hook into the CLI dispatcher**

In `clients/jot-cli/src/commands/mod.rs`: `pub mod mcp;`

In `clients/jot-cli/src/main.rs`, add to the `Cmd` enum:

```rust
/// Manage MCP integration.
Mcp(McpCmd),
```

```rust
#[derive(clap::Args)]
struct McpCmd {
    #[command(subcommand)]
    cmd: McpAction,
}

#[derive(clap::Subcommand)]
enum McpAction {
    /// Install jot as an MCP server in the given host.
    Install {
        #[arg(value_enum)] target: commands::mcp::Target,
        #[arg(long)] server: Option<String>,
    },
}
```

Dispatch:

```rust
Cmd::Mcp(args) => match args.cmd {
    McpAction::Install { target, server }
        => commands::mcp::run(target, server),
},
```

- [ ] **Step 3: Verify**

```bash
cargo build -p jot-cli
cargo run -p jot-cli -- mcp install --help
```

Expected: clap prints help showing `--target` and `--server`.

- [ ] **Step 4: Commit**

```bash
git add clients/jot-cli
git commit -m "feat(jot-cli): `jot mcp install` subcommand"
```

---

### Task 6: Ship `jot-mcp` in release artifacts

**Files:**
- Modify: `scripts/build-linux-x86_64.sh`, `scripts/build-linux-aarch64.sh`,
  `scripts/build-macos-*.sh`, `scripts/build-windows-x86_64.sh`,
  `scripts/build-all.sh`

- [ ] **Step 1: Add `jot-mcp` to every release-build script**

In each, alongside the existing `cargo build -p jot-cli` and
`cargo build -p jot-server`:

```bash
cargo build -p jot-mcp-stdio --release --target "$TARGET"
cp target/$TARGET/release/jot-mcp dist/jot-mcp-${TARGET}
```

(Adjust to match each script's existing pattern.)

- [ ] **Step 2: Verify locally**

```bash
bash scripts/build-linux-x86_64.sh
ls -lh dist/jot-mcp*
```

Expected: `jot-mcp` binary present.

- [ ] **Step 3: Commit**

```bash
git add scripts
git commit -m "build: include jot-mcp in release artifacts"
```

---

### Task 7: Open the PR

**Files:** none

- [ ] **Step 1: Push and open**

```bash
git push -u origin feat/jot-mcp-stdio
gh pr create --title "feat(jot-mcp-stdio): stdio MCP bridge to jot-server (Phase C3)" --body "$(cat <<'EOF'
## Summary
- New binary `jot-mcp` (crate `clients/jot-mcp-stdio`) — stdio MCP server launched by Claude Desktop / Claude Code.
- Bridges every MCP tool to `jot-server` over HTTP using `reqwest`. Reuses `mcp-core::McpServer` and `JotOps` — zero duplication of tool wiring.
- Auth via Bearer token stored in OS keyring (`keyring` crate). Falls back to `JOT_SERVER_URL` env var or `~/.config/jot/config.toml`.
- New `jot mcp install --target claude-desktop|claude-code` subcommand patches the host's MCP config to launch `jot-mcp` automatically.
- Release scripts now produce `jot-mcp` alongside `jot` and `jot-server`.

Implements Phase C3 of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Out of scope
- OAuth (Phase C4). The bridge currently uses the device JWT and a hard-coded scope set matching `jot-server`'s C2 default.

## Test plan
- [ ] `cargo build --workspace --all-targets` green.
- [ ] `cargo test --workspace` matches baseline.
- [ ] Manual: send `initialize` over stdio, assert response names "jot".
- [ ] Manual: from Claude Desktop, list jot tools, call `jot.list_boards`, verify a known board returns.
- [ ] `jot mcp install --target claude-desktop` writes a valid config and restarts pick up the server.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```
