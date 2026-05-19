# Phase C1 — `server/mcp-core` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create the `server/mcp-core` crate: a transport-agnostic library
that implements the full MCP server surface for jot (~20 tools + 3
resources), backed by a `JotOps` trait that lets us swap the data layer
(real `server/storage` in production, mocks in tests). No transport
(stdio/HTTP) yet — that happens in C2 and C3.

**Architecture:** `mcp-core` is a pure library: no network I/O, no
direct sqlx. It defines an `McpServer<O: JotOps>` struct that implements
`rmcp::ServerHandler`. Scopes are enforced inside each tool handler via
an `AuthContext` passed by the transport. Tool input/output types live
in `shared/jot-protocol::mcp` so `clients/jot-mcp-stdio` (Phase C3) can
re-use the same schemas while bridging over HTTP.

**Tech Stack:** Rust, `rmcp` (official MCP SDK), `async-trait`, `serde`,
`thiserror`. Tests via `tokio::test` + a fake `JotOps` implementation.

**Pre-requisites:**
- Phase A merged (layout: `shared/`, `server/`, `clients/`).
- Phase B merged (`shared/jot-protocol` exists with DTOs and OpenAPI).
- Branch `feat/mcp-core` cut from `main`.

**Out of scope (deferred to C2/C3):**
- HTTP transport (`/mcp` axum endpoint).
- stdio transport (`jot-mcp` binary).
- OAuth — `AuthContext` is built from a Bearer JWT for now; OAuth lands in C4.

---

### Task 1: Scaffold `server/mcp-core` crate

**Files:**
- Create: `server/mcp-core/Cargo.toml`
- Create: `server/mcp-core/src/lib.rs`
- Create: `server/mcp-core/src/auth.rs`
- Create: `server/mcp-core/src/error.rs`
- Modify: `Cargo.toml` (root workspace members)

- [ ] **Step 1: Pick the rmcp crate version**

Look up the latest stable `rmcp` on crates.io:

```bash
cargo search rmcp | head -5
```

Pin the latest minor version in the manifest below (the version literal
in this plan reflects what's current at write time; substitute if newer).

- [ ] **Step 2: Create the crate skeleton**

```bash
mkdir -p server/mcp-core/src
```

`server/mcp-core/Cargo.toml`:

```toml
[package]
name = "mcp-core"
version.workspace = true
edition.workspace = true

[lib]
name = "mcp_core"

[dependencies]
jot-core = { path = "../../shared/jot-core" }
jot-protocol = { path = "../../shared/jot-protocol" }
storage = { path = "../storage" }
rmcp = "0.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["sync", "macros"] }
async-trait = "0.1"
thiserror = "1"
chrono = "0.4"
uuid = { version = "1", features = ["v4"] }
tracing = "0.1"

[dev-dependencies]
tokio = { version = "1", features = ["full"] }
```

- [ ] **Step 3: `src/lib.rs` skeleton**

```rust
//! `mcp-core` — transport-agnostic MCP server implementation for jot.
//!
//! Consumers (HTTP endpoint in `jot-server`, stdio bridge in
//! `jot-mcp-stdio`) wrap a `McpServer<O>` with the transport of their
//! choice. Tools and resources live under [`tools`] and [`resources`].

pub mod auth;
pub mod error;
pub mod ops;
pub mod resources;
pub mod scopes;
pub mod server;
pub mod tools;

pub use auth::AuthContext;
pub use error::McpError;
pub use ops::JotOps;
pub use server::McpServer;
```

- [ ] **Step 4: `src/error.rs`**

```rust
use thiserror::Error;

#[derive(Debug, Error)]
pub enum McpError {
    #[error("unauthorized: {0}")]
    Unauthorized(&'static str),
    #[error("missing scope: {0}")]
    MissingScope(&'static str),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error(transparent)]
    Backend(#[from] anyhow::Error),
}
```

Add `anyhow = "1"` to `Cargo.toml` dependencies.

- [ ] **Step 5: `src/auth.rs`**

```rust
use std::collections::BTreeSet;

/// Identity + scopes attached to a single MCP session. Populated by the
/// transport (HTTP extracts from Authorization header, stdio from a
/// keyring-loaded token).
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub identity_id: uuid::Uuid,
    pub device_id: uuid::Uuid,
    pub scopes: BTreeSet<String>,
}

impl AuthContext {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.contains(scope)
            || self.scopes.contains("*")
            || (scope.ends_with(":read") && self.scopes.contains("mcp:*"))
            || (scope.ends_with(":write") && self.scopes.contains("mcp:*"))
    }
}
```

- [ ] **Step 6: Register the crate in the root workspace**

In root `Cargo.toml`, add `"server/mcp-core",` to `members` (preserve
ordering: server crates together).

- [ ] **Step 7: Verify**

Run: `cargo build -p mcp-core`
Expected: succeeds (empty modules — `tools`, `ops`, `resources`,
`scopes`, `server` are missing, will fail).

Add empty placeholder modules so the lib compiles:

```bash
for m in ops resources scopes server tools; do
  printf '//! `%s` — populated in later tasks.\n' "$m" > server/mcp-core/src/$m.rs
done
```

Run: `cargo build -p mcp-core`
Expected: succeeds.

- [ ] **Step 8: Commit**

```bash
git add server/mcp-core Cargo.toml
git commit -m "feat(mcp-core): scaffold crate with AuthContext and error type"
```

---

### Task 2: Define the `JotOps` trait

**Files:**
- Modify: `server/mcp-core/src/ops.rs`

The trait is the single point of indirection between mcp-core and
storage. Tests inject a fake; production injects a real `StorageOps`
struct that wraps `server/storage`.

- [ ] **Step 1: Write the trait surface**

`server/mcp-core/src/ops.rs`:

```rust
use crate::auth::AuthContext;
use crate::error::McpError;
use async_trait::async_trait;
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, PatchBlockBody, MoveBlockBody},
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    journal::JournalNoteResponse,
    link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    shares::DekResponse,
    suggestions::SuggestionHit,
};
use uuid::Uuid;

#[async_trait]
pub trait JotOps: Send + Sync + 'static {
    // ── Notes ────────────────────────────────────────────────────────
    async fn list_notes(&self, ctx: &AuthContext, q: NotesQuery)
        -> Result<Vec<NoteMetadata>, McpError>;
    async fn get_note(&self, ctx: &AuthContext, id: Uuid)
        -> Result<NoteMetadata, McpError>;
    async fn create_note(&self, ctx: &AuthContext, body: CreateNoteBody)
        -> Result<NoteMetadata, McpError>;
    async fn patch_note(&self, ctx: &AuthContext, id: Uuid, body: PatchNoteBody)
        -> Result<NoteMetadata, McpError>;
    async fn delete_note(&self, ctx: &AuthContext, id: Uuid)
        -> Result<(), McpError>;
    async fn search(&self, ctx: &AuthContext, query: String, limit: usize)
        -> Result<Vec<SuggestionHit>, McpError>;

    // ── Blocks ───────────────────────────────────────────────────────
    async fn list_blocks(&self, ctx: &AuthContext, note_id: Uuid)
        -> Result<Vec<BlockDto>, McpError>;
    async fn create_block(&self, ctx: &AuthContext, note_id: Uuid, body: CreateBlockBody)
        -> Result<BlockDto, McpError>;
    async fn patch_block(&self, ctx: &AuthContext, id: Uuid, body: PatchBlockBody)
        -> Result<BlockDto, McpError>;
    async fn move_block(&self, ctx: &AuthContext, id: Uuid, body: MoveBlockBody)
        -> Result<BlockDto, McpError>;
    async fn delete_block(&self, ctx: &AuthContext, id: Uuid)
        -> Result<(), McpError>;

    // ── Boards ───────────────────────────────────────────────────────
    async fn list_boards(&self, ctx: &AuthContext)
        -> Result<Vec<BoardResponse>, McpError>;
    async fn get_board(&self, ctx: &AuthContext, id: Uuid)
        -> Result<BoardResponse, McpError>;
    async fn create_board(&self, ctx: &AuthContext, body: CreateBoardBody)
        -> Result<BoardResponse, McpError>;
    async fn patch_board(&self, ctx: &AuthContext, id: Uuid, body: PatchBoardBody)
        -> Result<BoardResponse, McpError>;
    async fn delete_board(&self, ctx: &AuthContext, id: Uuid)
        -> Result<(), McpError>;

    // ── Journal ──────────────────────────────────────────────────────
    async fn open_today_journal(&self, ctx: &AuthContext)
        -> Result<JournalNoteResponse, McpError>;
    async fn list_journal(&self, ctx: &AuthContext, since: chrono::DateTime<chrono::Utc>)
        -> Result<Vec<JournalNoteResponse>, McpError>;

    // ── Audio (blob storage) ────────────────────────────────────────
    async fn download_blob(&self, ctx: &AuthContext, note_id: Uuid)
        -> Result<Vec<u8>, McpError>;
    async fn upload_blob(&self, ctx: &AuthContext, note_id: Uuid, bytes: Vec<u8>)
        -> Result<(), McpError>;

    // ── Linking ──────────────────────────────────────────────────────
    async fn link_init(&self, ctx: &AuthContext)
        -> Result<InitLinkResponse, McpError>;
    async fn link_status(&self, ctx: &AuthContext, code: String)
        -> Result<LinkStatusResponse, McpError>;
    async fn link_info(&self, ctx: &AuthContext, code: String)
        -> Result<LinkInfoResponse, McpError>;

    // ── Shares ───────────────────────────────────────────────────────
    async fn get_dek(&self, ctx: &AuthContext, note_id: Uuid)
        -> Result<DekResponse, McpError>;
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo build -p mcp-core`
Expected: succeeds. If a DTO is missing in `jot-protocol`, that's a Phase B
gap — go back and add it before continuing.

- [ ] **Step 3: Commit**

```bash
git add server/mcp-core/src/ops.rs
git commit -m "feat(mcp-core): define JotOps trait surface"
```

---

### Task 3: Define scope constants

**Files:**
- Modify: `server/mcp-core/src/scopes.rs`

- [ ] **Step 1: Enumerate scopes**

```rust
//! OAuth-style scope names. Keep these in sync with the AS metadata
//! served by `jot-server` (Phase C4).

pub const NOTES_READ:    &str = "notes:read";
pub const NOTES_WRITE:   &str = "notes:write";
pub const BOARDS_READ:   &str = "boards:read";
pub const BOARDS_WRITE:  &str = "boards:write";
pub const TASKS_READ:    &str = "tasks:read";
pub const TASKS_WRITE:   &str = "tasks:write";
pub const JOURNAL_READ:  &str = "journal:read";
pub const JOURNAL_WRITE: &str = "journal:write";
pub const AUDIO_READ:    &str = "audio:read";
pub const AUDIO_WRITE:   &str = "audio:write";
pub const LINK_MANAGE:   &str = "link:manage";
pub const IDENTITY_MANAGE: &str = "identity:manage";

pub const MCP_ALL: &str = "mcp:*";
pub const ADMIN:   &str = "*";
```

- [ ] **Step 2: Verify and commit**

```bash
cargo build -p mcp-core
git add server/mcp-core/src/scopes.rs
git commit -m "feat(mcp-core): define scope constants"
```

---

### Task 4: Define MCP tool input/output types in `jot-protocol`

**Files:**
- Create: `shared/jot-protocol/src/mcp.rs`
- Modify: `shared/jot-protocol/src/lib.rs`

Tool wire types are part of the contract — `mcp-stdio` (Phase C3) needs
the same types to bridge over HTTP. They live in `jot-protocol`.

- [ ] **Step 1: Add `pub mod mcp;` to `lib.rs`**

In `shared/jot-protocol/src/lib.rs`, add the module declaration alongside
the domain modules.

- [ ] **Step 2: Create `shared/jot-protocol/src/mcp.rs`**

```rust
//! MCP tool argument and result types. These are the JSON-Schema shape
//! presented to LLMs.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SearchArgs {
    pub query: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize { 20 }

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GetNoteArgs { pub id: Uuid }

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeleteNoteArgs { pub id: Uuid }

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AppendBlockArgs {
    pub note_id: Uuid,
    pub markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MoveToBoardArgs {
    pub note_id: Uuid,
    pub board_id: Uuid,
}

// …add one struct per MCP tool that takes complex args.
// Tools whose args are exactly a DTO from another module can reuse it
// directly (e.g. `CreateNoteArgs = jot_protocol::notes::CreateNoteBody`).
```

- [ ] **Step 3: Verify the full workspace builds**

Run: `cargo build --workspace`
Expected: succeeds.

- [ ] **Step 4: Re-run `gen-openapi` and update `openapi.json`**

```bash
cargo run -p jot-protocol --bin gen-openapi > openapi.json
```

Then add the new MCP arg types to `ApiDoc::components::schemas` in
`shared/jot-protocol/src/lib.rs` so they appear in the spec.

Re-run and verify:

```bash
cargo run -p jot-protocol --bin gen-openapi > openapi.json
jq '.components.schemas | keys' openapi.json | grep -c SearchArgs
```

Expected: 1.

- [ ] **Step 5: Commit**

```bash
git add shared/jot-protocol openapi.json
git commit -m "feat(protocol): add MCP tool arg/result types"
```

---

### Task 5: Implement tools — notes group

**Files:**
- Modify: `server/mcp-core/src/tools.rs`
- Create: `server/mcp-core/src/tools/notes.rs`

- [ ] **Step 1: Convert `tools.rs` to a module declaration**

Replace its content with:

```rust
//! MCP tool handlers, organised by domain.

pub mod notes;
pub mod blocks;
pub mod boards;
pub mod journal;
pub mod audio;
pub mod link;
```

Create empty `blocks.rs`, `boards.rs`, `journal.rs`, `audio.rs`, `link.rs`
files now (filled in Tasks 6–10).

```bash
mkdir -p server/mcp-core/src/tools
for m in blocks boards journal audio link; do
  printf '//! `%s` tools — populated later.\n' "$m" > server/mcp-core/src/tools/$m.rs
done
```

Note: the module file `tools.rs` must move to `tools/mod.rs` or stay as
`tools.rs` with `#[path]` attributes on submodules. Use the directory
form:

```bash
mv server/mcp-core/src/tools.rs server/mcp-core/src/tools/mod.rs
```

- [ ] **Step 2: Implement notes tools**

`server/mcp-core/src/tools/notes.rs`:

```rust
use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::{
    mcp::{DeleteNoteArgs, GetNoteArgs, SearchArgs},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    suggestions::SuggestionHit,
};
use uuid::Uuid;

pub async fn search<O: JotOps>(
    ops: &O, ctx: &AuthContext, args: SearchArgs,
) -> Result<Vec<SuggestionHit>, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.search(ctx, args.query, args.limit).await
}

pub async fn list_notes<O: JotOps>(
    ops: &O, ctx: &AuthContext, q: NotesQuery,
) -> Result<Vec<NoteMetadata>, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.list_notes(ctx, q).await
}

pub async fn get_note<O: JotOps>(
    ops: &O, ctx: &AuthContext, args: GetNoteArgs,
) -> Result<NoteMetadata, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.get_note(ctx, args.id).await
}

pub async fn create_note<O: JotOps>(
    ops: &O, ctx: &AuthContext, body: CreateNoteBody,
) -> Result<NoteMetadata, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.create_note(ctx, body).await
}

pub async fn patch_note<O: JotOps>(
    ops: &O, ctx: &AuthContext, id: Uuid, body: PatchNoteBody,
) -> Result<NoteMetadata, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.patch_note(ctx, id, body).await
}

pub async fn delete_note<O: JotOps>(
    ops: &O, ctx: &AuthContext, args: DeleteNoteArgs,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.delete_note(ctx, args.id).await
}
```

- [ ] **Step 3: Write unit tests for scope enforcement**

Append at the bottom of `server/mcp-core/src/tools/notes.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FakeOps, fake_ctx};

    #[tokio::test]
    async fn search_requires_notes_read() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = search(&ops, &ctx, SearchArgs { query: "x".into(), limit: 10 })
            .await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("notes:read")));
    }

    #[tokio::test]
    async fn search_passes_with_scope() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["notes:read"]);
        let hits = search(&ops, &ctx, SearchArgs { query: "x".into(), limit: 10 })
            .await.unwrap();
        assert!(hits.is_empty());
    }

    #[tokio::test]
    async fn create_note_requires_notes_write() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["notes:read"]);
        let err = create_note(&ops, &ctx, CreateNoteBody::default())
            .await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("notes:write")));
    }
}
```

The `test_support` module is created in Task 11.

- [ ] **Step 4: Build, run tests, commit**

```bash
cargo build -p mcp-core
# Tests will fail to compile until Task 11 creates test_support — that's OK.
git add server/mcp-core
git commit -m "feat(mcp-core): notes tool handlers with scope checks"
```

---

### Task 6: Implement tools — blocks group

**Files:**
- Modify: `server/mcp-core/src/tools/blocks.rs`

- [ ] **Step 1: Implement handlers**

Mirror the pattern from Task 5 for the 5 blocks ops:

```rust
use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    mcp::AppendBlockArgs,
};
use uuid::Uuid;

pub async fn list_blocks<O: JotOps>(
    ops: &O, ctx: &AuthContext, note_id: Uuid,
) -> Result<Vec<BlockDto>, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.list_blocks(ctx, note_id).await
}

pub async fn append_block<O: JotOps>(
    ops: &O, ctx: &AuthContext, args: AppendBlockArgs,
) -> Result<BlockDto, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    let body = CreateBlockBody {
        // Map AppendBlockArgs.markdown into whatever the actual
        // CreateBlockBody shape is (likely `kind: "markdown"`,
        // `content: …`). Inspect jot-protocol::blocks for the
        // canonical field names before writing this.
        ..Default::default()
    };
    ops.create_block(ctx, args.note_id, body).await
}

pub async fn patch_block<O: JotOps>(
    ops: &O, ctx: &AuthContext, id: Uuid, body: PatchBlockBody,
) -> Result<BlockDto, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.patch_block(ctx, id, body).await
}

pub async fn move_block<O: JotOps>(
    ops: &O, ctx: &AuthContext, id: Uuid, body: MoveBlockBody,
) -> Result<BlockDto, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.move_block(ctx, id, body).await
}

pub async fn delete_block<O: JotOps>(
    ops: &O, ctx: &AuthContext, id: Uuid,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.delete_block(ctx, id).await
}
```

Note: `CreateBlockBody::default()` requires the type to `impl Default`.
If it doesn't today, add `#[derive(Default)]` in `jot-protocol::blocks`
during this task.

- [ ] **Step 2: Add tests**

Add a single representative scope-enforcement test per write tool, same
pattern as Task 5 Step 3.

- [ ] **Step 3: Commit**

```bash
cargo build -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): blocks tool handlers"
```

---

### Task 7: Implement tools — boards group

**Files:**
- Modify: `server/mcp-core/src/tools/boards.rs`

- [ ] **Step 1: Implement handlers (5 tools)**

Same pattern as Task 5 for `list_boards`, `get_board`, `create_board`,
`patch_board`, `delete_board`. Scope: `BOARDS_READ` / `BOARDS_WRITE`.

- [ ] **Step 2: Add one representative test per scope and commit**

```bash
cargo build -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): boards tool handlers"
```

---

### Task 8: Implement tools — journal group

**Files:**
- Modify: `server/mcp-core/src/tools/journal.rs`

- [ ] **Step 1: Implement `open_today_journal` and `list_journal`**

Scope: `JOURNAL_READ` / `JOURNAL_WRITE` for `open_today_journal` (it
creates today's note if absent).

```rust
use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::journal::JournalNoteResponse;

pub async fn open_today<O: JotOps>(
    ops: &O, ctx: &AuthContext,
) -> Result<JournalNoteResponse, McpError> {
    if !ctx.has_scope(scopes::JOURNAL_WRITE) {
        return Err(McpError::MissingScope(scopes::JOURNAL_WRITE));
    }
    ops.open_today_journal(ctx).await
}

pub async fn list_recent<O: JotOps>(
    ops: &O, ctx: &AuthContext, since: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<JournalNoteResponse>, McpError> {
    if !ctx.has_scope(scopes::JOURNAL_READ) {
        return Err(McpError::MissingScope(scopes::JOURNAL_READ));
    }
    ops.list_journal(ctx, since).await
}
```

- [ ] **Step 2: Commit**

```bash
cargo build -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): journal tool handlers"
```

---

### Task 9: Implement tools — audio group

**Files:**
- Modify: `server/mcp-core/src/tools/audio.rs`

- [ ] **Step 1: Implement `download_audio` and `upload_audio`**

Scope: `AUDIO_READ` / `AUDIO_WRITE`. Audio bytes are still encrypted
client-side; MCP just passes opaque bytes (Base64-wrapped on the wire by
the MCP transport layer).

```rust
use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use uuid::Uuid;

pub async fn download<O: JotOps>(
    ops: &O, ctx: &AuthContext, note_id: Uuid,
) -> Result<Vec<u8>, McpError> {
    if !ctx.has_scope(scopes::AUDIO_READ) {
        return Err(McpError::MissingScope(scopes::AUDIO_READ));
    }
    ops.download_blob(ctx, note_id).await
}

pub async fn upload<O: JotOps>(
    ops: &O, ctx: &AuthContext, note_id: Uuid, bytes: Vec<u8>,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::AUDIO_WRITE) {
        return Err(McpError::MissingScope(scopes::AUDIO_WRITE));
    }
    ops.upload_blob(ctx, note_id, bytes).await
}
```

- [ ] **Step 2: Commit**

```bash
cargo build -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): audio tool handlers"
```

---

### Task 10: Implement tools — link group

**Files:**
- Modify: `server/mcp-core/src/tools/link.rs`

- [ ] **Step 1: Implement `link_init`, `link_status`, `link_info`**

Scope: `LINK_MANAGE`. Same template as previous tasks.

- [ ] **Step 2: Commit**

```bash
cargo build -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): link tool handlers"
```

---

### Task 11: Build the `test_support` module

**Files:**
- Create: `server/mcp-core/src/test_support.rs`
- Modify: `server/mcp-core/src/lib.rs`

- [ ] **Step 1: Add a gated module to `lib.rs`**

```rust
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
```

Add to `Cargo.toml`:

```toml
[features]
test-support = []
```

- [ ] **Step 2: Implement `FakeOps`**

`server/mcp-core/src/test_support.rs`:

```rust
use crate::{auth::AuthContext, error::McpError, ops::JotOps};
use async_trait::async_trait;
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    journal::JournalNoteResponse,
    link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    shares::DekResponse,
    suggestions::SuggestionHit,
};
use std::collections::BTreeSet;
use uuid::Uuid;

pub fn fake_ctx(scopes: &[&str]) -> AuthContext {
    AuthContext {
        identity_id: Uuid::new_v4(),
        device_id: Uuid::new_v4(),
        scopes: scopes.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
    }
}

#[derive(Default)]
pub struct FakeOps;

#[async_trait]
impl JotOps for FakeOps {
    async fn list_notes(&self, _: &AuthContext, _: NotesQuery)
        -> Result<Vec<NoteMetadata>, McpError> { Ok(vec![]) }
    async fn get_note(&self, _: &AuthContext, _: Uuid)
        -> Result<NoteMetadata, McpError> { Err(McpError::NotFound("note".into())) }
    async fn create_note(&self, _: &AuthContext, _: CreateNoteBody)
        -> Result<NoteMetadata, McpError> { Ok(NoteMetadata::default()) }
    async fn patch_note(&self, _: &AuthContext, _: Uuid, _: PatchNoteBody)
        -> Result<NoteMetadata, McpError> { Ok(NoteMetadata::default()) }
    async fn delete_note(&self, _: &AuthContext, _: Uuid)
        -> Result<(), McpError> { Ok(()) }
    async fn search(&self, _: &AuthContext, _: String, _: usize)
        -> Result<Vec<SuggestionHit>, McpError> { Ok(vec![]) }

    async fn list_blocks(&self, _: &AuthContext, _: Uuid)
        -> Result<Vec<BlockDto>, McpError> { Ok(vec![]) }
    async fn create_block(&self, _: &AuthContext, _: Uuid, _: CreateBlockBody)
        -> Result<BlockDto, McpError> { Ok(BlockDto::default()) }
    async fn patch_block(&self, _: &AuthContext, _: Uuid, _: PatchBlockBody)
        -> Result<BlockDto, McpError> { Ok(BlockDto::default()) }
    async fn move_block(&self, _: &AuthContext, _: Uuid, _: MoveBlockBody)
        -> Result<BlockDto, McpError> { Ok(BlockDto::default()) }
    async fn delete_block(&self, _: &AuthContext, _: Uuid)
        -> Result<(), McpError> { Ok(()) }

    async fn list_boards(&self, _: &AuthContext)
        -> Result<Vec<BoardResponse>, McpError> { Ok(vec![]) }
    async fn get_board(&self, _: &AuthContext, _: Uuid)
        -> Result<BoardResponse, McpError> { Err(McpError::NotFound("board".into())) }
    async fn create_board(&self, _: &AuthContext, _: CreateBoardBody)
        -> Result<BoardResponse, McpError> { Ok(BoardResponse::default()) }
    async fn patch_board(&self, _: &AuthContext, _: Uuid, _: PatchBoardBody)
        -> Result<BoardResponse, McpError> { Ok(BoardResponse::default()) }
    async fn delete_board(&self, _: &AuthContext, _: Uuid)
        -> Result<(), McpError> { Ok(()) }

    async fn open_today_journal(&self, _: &AuthContext)
        -> Result<JournalNoteResponse, McpError> { Ok(JournalNoteResponse::default()) }
    async fn list_journal(&self, _: &AuthContext, _: chrono::DateTime<chrono::Utc>)
        -> Result<Vec<JournalNoteResponse>, McpError> { Ok(vec![]) }

    async fn download_blob(&self, _: &AuthContext, _: Uuid)
        -> Result<Vec<u8>, McpError> { Ok(vec![]) }
    async fn upload_blob(&self, _: &AuthContext, _: Uuid, _: Vec<u8>)
        -> Result<(), McpError> { Ok(()) }

    async fn link_init(&self, _: &AuthContext)
        -> Result<InitLinkResponse, McpError> { Ok(InitLinkResponse::default()) }
    async fn link_status(&self, _: &AuthContext, _: String)
        -> Result<LinkStatusResponse, McpError> { Ok(LinkStatusResponse::default()) }
    async fn link_info(&self, _: &AuthContext, _: String)
        -> Result<LinkInfoResponse, McpError> { Ok(LinkInfoResponse::default()) }

    async fn get_dek(&self, _: &AuthContext, _: Uuid)
        -> Result<DekResponse, McpError> { Ok(DekResponse::default()) }
}
```

If any of the DTOs don't have `Default`, add `#[derive(Default)]` in
`jot-protocol` — small follow-on edit.

- [ ] **Step 3: Run all tests**

Run: `cargo test -p mcp-core`
Expected: all scope-enforcement tests pass.

- [ ] **Step 4: Commit**

```bash
git add server/mcp-core shared/jot-protocol
git commit -m "test(mcp-core): FakeOps + scope-enforcement tests pass"
```

---

### Task 12: Implement `McpServer` and register tools with rmcp

**Files:**
- Modify: `server/mcp-core/src/server.rs`

- [ ] **Step 1: Wire `rmcp::ServerHandler`**

This is the integration point with the `rmcp` crate. The exact API
surface evolves with the SDK — consult the `rmcp` docs.rs page for the
version pinned in Task 1 before writing this.

Skeleton:

```rust
use crate::{auth::AuthContext, ops::JotOps, tools};
use rmcp::{model::*, service::*, ServerHandler};
use std::sync::Arc;

pub struct McpServer<O: JotOps> {
    pub ops: Arc<O>,
    /// AuthContext supplier — transport sets this per request via a
    /// task-local or extension.
    pub auth: Arc<dyn Fn() -> AuthContext + Send + Sync>,
}

#[async_trait::async_trait]
impl<O: JotOps> ServerHandler for McpServer<O> {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::LATEST,
            capabilities: ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
            server_info: Implementation {
                name: "jot".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
            instructions: Some(
                "jot — personal end-to-end-encrypted notes. Use tools to \
                 read, search, and edit notes, boards, blocks, journal entries, \
                 and audio attachments.".into()
            ),
        }
    }

    async fn list_tools(&self, _: PaginatedRequestParam, _: RequestContext<RoleServer>)
        -> Result<ListToolsResult, ErrorData>
    {
        // Build one ToolDefinition per tool with name, description, JSON
        // schema. Concrete shape depends on rmcp version — see Step 2.
        todo!("populate from tool registry")
    }

    async fn call_tool(&self, params: CallToolRequestParam, _: RequestContext<RoleServer>)
        -> Result<CallToolResult, ErrorData>
    {
        let ctx = (self.auth)();
        let result = match params.name.as_str() {
            "jot.search"       => self.dispatch_search(&ctx, params.arguments).await,
            "jot.list_notes"   => self.dispatch_list_notes(&ctx, params.arguments).await,
            "jot.get_note"     => self.dispatch_get_note(&ctx, params.arguments).await,
            "jot.create_note"  => self.dispatch_create_note(&ctx, params.arguments).await,
            // … one arm per tool
            _ => return Err(ErrorData::method_not_found::<CallToolRequestMethod>()),
        };
        // Wrap result in CallToolResult per rmcp conventions.
        todo!("wrap result")
    }
}
```

- [ ] **Step 2: Implement dispatchers**

For each tool, write a private `dispatch_*` method on `McpServer<O>` that:
1. Deserializes `arguments: Value` into the tool's arg type.
2. Calls the corresponding handler from `tools::<group>`.
3. Serializes the result back into MCP content blocks.

Reference one of the existing rmcp examples
(`https://github.com/modelcontextprotocol/rust-sdk/tree/main/examples`)
for the exact serialization helpers. The plan can't be more specific
without freezing on a particular rmcp version.

- [ ] **Step 3: Implement `list_tools`**

Return a `Vec<Tool>` with one entry per supported tool, each carrying:
- `name`: dotted name (`jot.search`, `jot.create_note`, …).
- `description`: 1–2 sentences fit for an LLM.
- `input_schema`: JSON Schema generated from the arg type via
  `schemars::schema_for!()` (already a `jot-protocol` dep).

- [ ] **Step 4: Add a smoke integration test**

`server/mcp-core/tests/server_smoke.rs`:

```rust
use mcp_core::{test_support::{fake_ctx, FakeOps}, McpServer};
use std::sync::Arc;

#[tokio::test]
async fn lists_expected_tool_count() {
    let server = McpServer {
        ops: Arc::new(FakeOps::default()),
        auth: Arc::new(|| fake_ctx(&["mcp:*"])),
    };
    let info = server.get_info();
    assert_eq!(info.server_info.name, "jot");
}
```

(A richer test that actually calls every tool can land later — this just
proves the wiring compiles.)

- [ ] **Step 5: Commit**

```bash
cargo build -p mcp-core
cargo test -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): McpServer impl with tool registry and dispatch"
```

---

### Task 13: Implement resources

**Files:**
- Modify: `server/mcp-core/src/resources.rs`

- [ ] **Step 1: Implement 3 resources**

`jot://note/{id}`, `jot://board/{id}`, `jot://search?q={query}`.

```rust
use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use rmcp::model::*;
use uuid::Uuid;

pub fn list<O: JotOps>(_ops: &O, _ctx: &AuthContext) -> Vec<Resource> {
    // Static catalog: just the URI templates; the LLM is expected to
    // substitute `{id}` or `{query}` itself.
    vec![
        Resource {
            uri: "jot://note/{id}".into(),
            name: "note".into(),
            description: Some("A jot note rendered as markdown".into()),
            mime_type: Some("text/markdown".into()),
            annotations: None,
        },
        Resource {
            uri: "jot://board/{id}".into(),
            name: "board".into(),
            description: Some("A jot board with its note index".into()),
            mime_type: Some("application/json".into()),
            annotations: None,
        },
        Resource {
            uri: "jot://search?q={query}".into(),
            name: "search".into(),
            description: Some("Search jot notes".into()),
            mime_type: Some("application/json".into()),
            annotations: None,
        },
    ]
}

pub async fn read<O: JotOps>(
    ops: &O, ctx: &AuthContext, uri: &str,
) -> Result<ResourceContents, McpError> {
    // Parse the URI scheme + path, dispatch to ops, return contents.
    // Implementation depends on rmcp's `ResourceContents` shape.
    todo!("parse uri + dispatch")
}
```

- [ ] **Step 2: Wire `list_resources` / `read_resource` in `McpServer`**

Add the methods in `server.rs` ServerHandler impl, calling
`resources::list` and `resources::read`.

- [ ] **Step 3: Commit**

```bash
cargo build -p mcp-core
cargo test -p mcp-core
git add server/mcp-core
git commit -m "feat(mcp-core): resource catalog (note/board/search)"
```

---

### Task 14: Open the PR

**Files:** none

- [ ] **Step 1: Push and open**

```bash
git push -u origin feat/mcp-core
gh pr create --title "feat(mcp-core): MCP server library (Phase C1)" --body "$(cat <<'EOF'
## Summary
- New `server/mcp-core` crate: transport-agnostic MCP server for jot.
- `JotOps` trait abstracts storage; `FakeOps` ships under `feature = "test-support"` for downstream tests.
- ~20 tools across notes, blocks, boards, journal, audio, link groups.
- 3 resources: `jot://note/{id}`, `jot://board/{id}`, `jot://search?q={…}`.
- Scope enforcement on every tool; unit tests cover the scope matrix.

Implements Phase C1 of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Out of scope
- HTTP `/mcp` endpoint (Phase C2).
- stdio bridge binary (Phase C3).
- OAuth — `AuthContext` is constructed by the caller (transport) from any source for now (JWT, hand-built in tests).

## Test plan
- [ ] `cargo test -p mcp-core` green.
- [ ] `cargo build --workspace` green.
- [ ] `cargo clippy --workspace -- -D warnings` clean.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```
