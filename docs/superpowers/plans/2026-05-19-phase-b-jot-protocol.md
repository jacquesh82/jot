# Phase B — Extract `shared/jot-protocol` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Extract every cross-the-wire data type currently defined inside
`server/api/src/routes/*.rs` into a new crate `shared/jot-protocol`. Add
`utoipa::ToSchema` to everything, ship a `gen-openapi` binary that produces
`openapi.json` (versioned in repo), and wire TS/Dart type-generation
scripts for `clients/web` and `clients/android`.

**Architecture:** `jot-protocol` is a leaf crate (no axum/sqlx/dio deps,
only `serde`/`chrono`/`uuid`/`utoipa`/`schemars`/`thiserror`). One module
per API domain (`notes`, `boards`, `blocks`, `link`, `identity`,
`shares`, …). `server/api` re-imports these types so axum handlers stay
working. Clients consume generated types — no hand-written DTOs in TS or
Dart code from now on.

**Tech Stack:** Rust (`utoipa`, `schemars`), `openapi-typescript` (TS gen),
`openapi-generator-cli` with Dart generator (Dart gen).

**Pre-requisites:**
- Phase A merged: layout is `shared/`, `server/`, `clients/`.
- Working tree clean, branch `chore/jot-protocol` cut from `main`.

**Inventory baseline (from current code on `feat/backlinks`):** ~22 route
files, ~70 `pub struct` declarations. The plan groups extraction by
related domains to limit PR size.

---

### Task 1: Scaffold `shared/jot-protocol` crate

**Files:**
- Create: `shared/jot-protocol/Cargo.toml`
- Create: `shared/jot-protocol/src/lib.rs`
- Create: `shared/jot-protocol/src/error.rs`
- Create: `shared/jot-protocol/src/version.rs`
- Modify: `Cargo.toml` (root, workspace members)

- [ ] **Step 1: Create the directory and manifest**

```bash
mkdir -p shared/jot-protocol/src
```

`shared/jot-protocol/Cargo.toml`:

```toml
[package]
name = "jot-protocol"
version.workspace = true
edition.workspace = true

[lib]
name = "jot_protocol"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4", "serde"] }
utoipa = "4"
schemars = "0.8"
thiserror = "1"

[[bin]]
name = "gen-openapi"
path = "src/bin/gen_openapi.rs"
```

- [ ] **Step 2: Create `src/lib.rs` with the module skeleton**

```rust
//! `jot-protocol` — wire-format data types shared between the jot
//! server (HTTP and MCP) and every client (CLI, TUI, web, Android,
//! MCP stdio).
//!
//! This crate must have no runtime dependencies on `axum`, `sqlx`,
//! `tokio`, or any framework. Only pure data + serde derives.

pub mod error;
pub mod version;

// Domain modules — populated by later tasks.
pub mod auth;
pub mod blocks;
pub mod boards;
pub mod board_keys;
pub mod board_shares;
pub mod devices;
pub mod embeddings;
pub mod health;
pub mod identity;
pub mod invites;
pub mod journal;
pub mod link;
pub mod notes;
pub mod pages;
pub mod register;
pub mod shares;
pub mod suggestions;
pub mod tags;

pub use error::{ApiErrorCode, ApiErrorResponse};
pub use version::PROTOCOL_VERSION;
```

- [ ] **Step 3: Create `src/version.rs`**

```rust
/// Wire-protocol version. Bump MAJOR on breaking changes, MINOR on
/// additive changes. Servers include this in error responses so clients
/// can detect drift.
pub const PROTOCOL_VERSION: &str = "1.0";
```

- [ ] **Step 4: Create `src/error.rs`**

```rust
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Stable error codes returned by the jot API. Clients should switch on
/// the `code` field; the `message` is for humans and may change.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApiErrorCode {
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    ValidationFailed,
    RateLimited,
    Internal,
}

impl ApiErrorCode {
    pub fn http_status(self) -> u16 {
        match self {
            ApiErrorCode::Unauthorized => 401,
            ApiErrorCode::Forbidden => 403,
            ApiErrorCode::NotFound => 404,
            ApiErrorCode::Conflict => 409,
            ApiErrorCode::ValidationFailed => 422,
            ApiErrorCode::RateLimited => 429,
            ApiErrorCode::Internal => 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApiErrorResponse {
    pub code: ApiErrorCode,
    pub message: String,
    /// Wire protocol version of the server that produced this error.
    pub protocol_version: String,
    /// Optional machine-readable details (validation errors, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}
```

- [ ] **Step 5: Create empty domain modules so `lib.rs` compiles**

For each module declared in `lib.rs` (auth, blocks, boards, board_keys,
board_shares, devices, embeddings, health, identity, invites, journal,
link, notes, pages, register, shares, suggestions, tags), create the file
with a header comment:

```bash
for m in auth blocks boards board_keys board_shares devices embeddings health identity invites journal link notes pages register shares suggestions tags; do
  printf '//! `%s` domain wire types.\n' "$m" > shared/jot-protocol/src/$m.rs
done
```

- [ ] **Step 6: Stub `src/bin/gen_openapi.rs`** (filled in Task 9)

```bash
mkdir -p shared/jot-protocol/src/bin
```

`shared/jot-protocol/src/bin/gen_openapi.rs`:

```rust
fn main() {
    eprintln!("gen-openapi: not implemented yet — populated in Task 9.");
    std::process::exit(1);
}
```

- [ ] **Step 7: Add the crate to the workspace**

In root `Cargo.toml`, add `"shared/jot-protocol",` to the `members` list:

```toml
members = [
    "shared/jot-core",
    "shared/jot-protocol",
    "server/detect",
    "server/storage",
    "server/api",
    "clients/jot-cli",
    "clients/mobile-ffi",
]
```

- [ ] **Step 8: Verify the crate builds**

Run: `cargo build -p jot-protocol`
Expected: succeeds. Run: `cargo test -p jot-protocol` — expected: no tests, passes.

- [ ] **Step 9: Commit**

```bash
git add shared/jot-protocol Cargo.toml
git commit -m "feat(protocol): scaffold shared/jot-protocol crate"
```

---

### Task 2: Audit which structs are wire types vs internal

**Files:** none (read-only audit)

- [ ] **Step 1: Generate the inventory**

```bash
grep -nE "^pub (struct|enum) " server/api/src/routes/*.rs > /tmp/dto-inventory.txt
wc -l /tmp/dto-inventory.txt
```

Expected: ~70 lines.

- [ ] **Step 2: Classify each entry**

For every struct/enum in `/tmp/dto-inventory.txt`, decide:

- **WIRE** — appears in a request body, response body, or query string.
  Has `Serialize`/`Deserialize` and is used by an axum handler signature.
  → moves to `jot-protocol`.
- **INTERNAL** — sqlx `FromRow`, internal computation, never crosses the
  HTTP boundary. → stays in `server/api`.

Heuristic to spot internal types: `grep -A2 "pub struct Name"` and look
for `#[derive(...FromRow...)]` or absence of `Serialize`.

Write the classification to `/tmp/dto-classification.txt` in the form:

```
server/api/src/routes/notes.rs:NotesQuery WIRE
server/api/src/routes/notes.rs:CreateNoteBody WIRE
server/api/src/routes/notes.rs:NoteMetadata WIRE
server/api/src/routes/notes.rs:PatchNoteBody WIRE
…
server/api/src/routes/pages.rs:TitleRow INTERNAL
…
```

- [ ] **Step 3: Sanity-check by counting**

```bash
awk '{print $2}' /tmp/dto-classification.txt | sort | uniq -c
```

Expected: WIRE count > INTERNAL count (most route DTOs are wire-bound).

- [ ] **Step 4: No commit** — this is reference material for the next tasks.

---

### Task 3: Migrate domain group 1 — `notes`, `boards`, `blocks`

**Files:**
- Create: `shared/jot-protocol/src/notes.rs` (replace stub)
- Create: `shared/jot-protocol/src/boards.rs` (replace stub)
- Create: `shared/jot-protocol/src/blocks.rs` (replace stub)
- Modify: `server/api/src/routes/notes.rs`
- Modify: `server/api/src/routes/boards.rs`
- Modify: `server/api/src/routes/blocks.rs`
- Modify: `server/api/Cargo.toml` (add `jot-protocol` dep)

- [ ] **Step 1: Add `jot-protocol` to `server/api/Cargo.toml`**

Under `[dependencies]`:

```toml
jot-protocol = { path = "../../shared/jot-protocol" }
```

- [ ] **Step 2: Move every WIRE struct/enum from `notes.rs`**

For each struct classified WIRE in `server/api/src/routes/notes.rs`
(per `/tmp/dto-classification.txt`):

1. Copy the full definition (including `#[derive(...)]` and any
   `#[serde(...)]` attrs) into `shared/jot-protocol/src/notes.rs`.
2. Add `#[derive(utoipa::ToSchema)]` to the derive list.
3. Remove any axum-specific attribute (e.g. `#[axum_macros::...]`) — none
   should be present on pure data, but check.
4. Delete the original from `server/api/src/routes/notes.rs`.
5. At the top of `server/api/src/routes/notes.rs`, add:
   `use jot_protocol::notes::*;`
6. Fix any remaining references inside the file if the struct was used
   with a fully-qualified name.

Repeat for `boards.rs` and `blocks.rs`.

- [ ] **Step 3: Build after each file**

Run after `notes.rs` migration:

```bash
cargo build -p api
```

Expected: succeeds. If it fails, the import or a missed reference is the
issue — fix before moving on. Repeat after `boards.rs` and `blocks.rs`.

- [ ] **Step 4: Run the full test suite**

Run: `cargo test --workspace`
Expected: same pass/fail counts as Phase A baseline.

- [ ] **Step 5: Commit**

```bash
git add server/api shared/jot-protocol
git commit -m "feat(protocol): migrate notes, boards, blocks DTOs"
```

---

### Task 4: Migrate domain group 2 — `link`, `identity`, `devices`, `auth`, `register`

**Files:**
- Modify: `shared/jot-protocol/src/{link,identity,devices,auth,register}.rs`
- Modify: `server/api/src/routes/{link,identity,devices,auth,register}.rs`

- [ ] **Step 1: Apply the same migration recipe as Task 3, file by file**

For each of the 5 files, in order:

1. Copy WIRE structs/enums to `shared/jot-protocol/src/<domain>.rs`.
2. Add `#[derive(utoipa::ToSchema)]`.
3. Delete originals from `server/api/src/routes/<domain>.rs`.
4. Add `use jot_protocol::<domain>::*;` at the top.
5. `cargo build -p api` — must succeed before moving to the next file.

- [ ] **Step 2: Run full test suite**

Run: `cargo test --workspace`
Expected: matches baseline.

- [ ] **Step 3: Commit**

```bash
git add server/api shared/jot-protocol
git commit -m "feat(protocol): migrate link, identity, devices, auth, register DTOs"
```

---

### Task 5: Migrate domain group 3 — `shares`, `board_shares`, `board_keys`, `invites`

**Files:**
- Modify: `shared/jot-protocol/src/{shares,board_shares,board_keys,invites}.rs`
- Modify: `server/api/src/routes/{shares,board_shares,board_keys,invites}.rs`

- [ ] **Step 1: Apply the migration recipe, file by file**

Same procedure as Task 3. Build after each file.

- [ ] **Step 2: Run full test suite + commit**

```bash
cargo test --workspace
git add server/api shared/jot-protocol
git commit -m "feat(protocol): migrate shares, board_shares, board_keys, invites DTOs"
```

---

### Task 6: Migrate domain group 4 — `journal`, `pages`, `tags`, `suggestions`, `embeddings`

**Files:**
- Modify: `shared/jot-protocol/src/{journal,pages,tags,suggestions,embeddings}.rs`
- Modify: `server/api/src/routes/{journal,pages,tags,suggestions,embeddings}.rs`

- [ ] **Step 1: Apply the migration recipe, file by file**

Same procedure as Task 3. Build after each file.

- [ ] **Step 2: Run full test suite + commit**

```bash
cargo test --workspace
git add server/api shared/jot-protocol
git commit -m "feat(protocol): migrate journal, pages, tags, suggestions, embeddings DTOs"
```

---

### Task 7: Migrate domain group 5 — `health` and any remainder

**Files:**
- Modify: `shared/jot-protocol/src/health.rs`
- Modify: `server/api/src/routes/health.rs`
- Modify: any remaining route file with WIRE types still in place

- [ ] **Step 1: Apply the migration to `health.rs`**

Same procedure as Task 3.

- [ ] **Step 2: Scan for any leftover wire types in `server/api`**

```bash
grep -nE "^#\[derive\(.*Serialize" server/api/src/routes/*.rs | grep -v "^/.*\.rs:.*use jot_protocol"
```

Expected: only matches that are still legitimately server-only (recheck
against `/tmp/dto-classification.txt`). If anything looks like a WIRE type
that was missed, move it to the appropriate module now.

- [ ] **Step 3: Run full test suite + commit**

```bash
cargo test --workspace
git add server/api shared/jot-protocol
git commit -m "feat(protocol): migrate health DTOs and finalize extraction"
```

---

### Task 8: Wire `ApiErrorResponse` into `server/api` error handling

**Files:**
- Modify: `server/api/src/error.rs` (or wherever `IntoResponse for ApiError` lives)

- [ ] **Step 1: Locate the current error type**

```bash
grep -rn "impl IntoResponse" server/api/src/
```

Expected: one or more files implementing `IntoResponse` for the local
error type.

- [ ] **Step 2: Map local error variants to `ApiErrorCode`**

In the `IntoResponse` impl, instead of returning ad-hoc JSON, build an
`ApiErrorResponse`:

```rust
use jot_protocol::{ApiErrorCode, ApiErrorResponse, PROTOCOL_VERSION};

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let code = match &self {
            ApiError::Unauthorized => ApiErrorCode::Unauthorized,
            ApiError::Forbidden    => ApiErrorCode::Forbidden,
            ApiError::NotFound     => ApiErrorCode::NotFound,
            ApiError::Conflict(_)  => ApiErrorCode::Conflict,
            ApiError::Validation(_) => ApiErrorCode::ValidationFailed,
            _ => ApiErrorCode::Internal,
        };
        let body = ApiErrorResponse {
            code: code.clone(),
            message: self.to_string(),
            protocol_version: PROTOCOL_VERSION.to_string(),
            details: None,
        };
        let status = StatusCode::from_u16(code.http_status()).unwrap();
        (status, Json(body)).into_response()
    }
}
```

Adapt variants to whatever currently exists in `server/api`. The exact
variant names will need to be matched against the current source.

- [ ] **Step 3: Update any test that asserts the error body shape**

Run: `cargo test -p api`
If tests fail because they expect the old error JSON shape, update them
to assert the new `ApiErrorResponse` shape.

- [ ] **Step 4: Commit**

```bash
git add server/api
git commit -m "feat(protocol): emit ApiErrorResponse from server/api"
```

---

### Task 9: Implement the `gen-openapi` binary

**Files:**
- Modify: `shared/jot-protocol/src/bin/gen_openapi.rs`
- Modify: `shared/jot-protocol/src/lib.rs` (add OpenApi derive struct)
- Create: `openapi.json` (committed artifact)

- [ ] **Step 1: Add the OpenApi composite derive to `lib.rs`**

At the bottom of `shared/jot-protocol/src/lib.rs`:

```rust
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "jot", version = env!("CARGO_PKG_VERSION")),
    components(schemas(
        error::ApiErrorCode,
        error::ApiErrorResponse,
        notes::NotesQuery,
        notes::CreateNoteBody,
        notes::PatchNoteBody,
        notes::NoteMetadata,
        notes::PatchSchemaVersionBody,
        notes::PatchTitleBody,
        boards::CreateBoardBody,
        boards::PatchBoardBody,
        boards::ReorderItem,
        boards::BoardResponse,
        blocks::BlockDto,
        blocks::CreateBlockBody,
        blocks::PatchBlockBody,
        blocks::MoveBlockBody,
        blocks::PutLinksBody,
        blocks::LinkInput,
        blocks::VersionDto,
        link::InitLinkResponse,
        link::LinkInfoResponse,
        link::LinkStatusResponse,
        link::ConfirmLinkBody,
        // …add every WIRE struct from every domain module here
    ))
)]
pub struct ApiDoc;
```

(The exhaustive list is dictated by `/tmp/dto-classification.txt` —
list every WIRE struct from every domain module.)

- [ ] **Step 2: Implement `gen_openapi.rs`**

```rust
use jot_protocol::ApiDoc;
use utoipa::OpenApi;

fn main() {
    let json = ApiDoc::openapi().to_pretty_json()
        .expect("serialize openapi");
    println!("{}", json);
}
```

- [ ] **Step 3: Build and generate `openapi.json`**

```bash
cargo build -p jot-protocol --bin gen-openapi
cargo run -p jot-protocol --bin gen-openapi > openapi.json
```

Expected: `openapi.json` populated with one schema entry per WIRE type.

- [ ] **Step 4: Validate the JSON shape**

```bash
jq '.components.schemas | keys | length' openapi.json
```

Expected: count matches the number of WIRE types in
`/tmp/dto-classification.txt` (plus 2 for `ApiErrorCode` and
`ApiErrorResponse`).

- [ ] **Step 5: Commit**

```bash
git add shared/jot-protocol openapi.json
git commit -m "feat(protocol): gen-openapi binary + checked-in openapi.json"
```

---

### Task 10: TypeScript type generation for `clients/web`

**Files:**
- Create: `clients/web/scripts/gen-types.sh`
- Create: `clients/web/src/api/types.gen.ts` (generated artifact)
- Modify: `clients/web/package.json` (devDep + npm script)
- Modify: `clients/web/.gitignore` if needed

- [ ] **Step 1: Add `openapi-typescript` as a dev dependency**

```bash
cd clients/web
npm install --save-dev openapi-typescript@^7
cd -
```

- [ ] **Step 2: Create the generation script**

`clients/web/scripts/gen-types.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
SPEC="$ROOT/openapi.json"
OUT="$ROOT/clients/web/src/api/types.gen.ts"

cd "$ROOT"
cargo run -q -p jot-protocol --bin gen-openapi > "$SPEC"

cd "$ROOT/clients/web"
npx openapi-typescript "$SPEC" -o "$OUT"
echo "wrote $OUT"
```

```bash
chmod +x clients/web/scripts/gen-types.sh
```

- [ ] **Step 3: Add an npm script alias**

In `clients/web/package.json`, under `scripts`:

```json
"gen:types": "bash scripts/gen-types.sh"
```

- [ ] **Step 4: Run the generation**

```bash
cd clients/web
npm run gen:types
cd -
```

Expected: `clients/web/src/api/types.gen.ts` populated.

- [ ] **Step 5: Migrate one consumer file to use generated types**

Pick one file under `clients/web/src/` that currently has a hand-written
DTO matching an `openapi.json` entry (likely `clients/web/src/api.ts`).
Replace one DTO import with the generated type. Verify `npm run build`
still passes.

This is a proof-of-concept; the full migration of `clients/web` to
generated types is a follow-up task, intentionally out of this PR's
scope.

- [ ] **Step 6: Commit**

```bash
git add clients/web/scripts clients/web/src/api/types.gen.ts clients/web/package.json clients/web/package-lock.json
git commit -m "feat(web): openapi → types.gen.ts generation"
```

---

### Task 11: Dart type generation for `clients/android`

**Files:**
- Create: `clients/android/scripts/gen_types.sh`
- Create: `clients/android/lib/api/types.gen.dart` (generated artifact)
- Modify: `clients/android/.gitignore` if needed

- [ ] **Step 1: Choose the generator**

Use `openapi-generator-cli` with the `dart` template (vendored via npx
to avoid a global install).

- [ ] **Step 2: Create the generation script**

`clients/android/scripts/gen_types.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
SPEC="$ROOT/openapi.json"
OUT_DIR="$ROOT/clients/android/lib/api/generated"

cd "$ROOT"
cargo run -q -p jot-protocol --bin gen-openapi > "$SPEC"

mkdir -p "$OUT_DIR"
npx @openapitools/openapi-generator-cli generate \
  -i "$SPEC" \
  -g dart \
  -o "$OUT_DIR" \
  --skip-validate-spec

echo "wrote $OUT_DIR"
```

```bash
chmod +x clients/android/scripts/gen_types.sh
```

- [ ] **Step 3: Run the generation**

```bash
bash clients/android/scripts/gen_types.sh
```

Expected: `clients/android/lib/api/generated/` populated with Dart
classes.

- [ ] **Step 4: Verify Flutter still builds**

```bash
cd clients/android
flutter pub get
flutter build apk --debug
cd -
```

Expected: APK builds (generated code is parallel, no consumer migration
yet — same proof-of-concept caveat as web).

- [ ] **Step 5: Commit**

```bash
git add clients/android/scripts clients/android/lib/api/generated
git commit -m "feat(android): openapi → Dart generated types"
```

---

### Task 12: Update CI to run `gen-openapi` and verify check-in

**Files:**
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Add a CI step that fails if `openapi.json` is stale**

In `.github/workflows/ci.yml`, after the existing `cargo test` step:

```yaml
      - name: Verify openapi.json is up to date
        run: |
          cargo run -q -p jot-protocol --bin gen-openapi > /tmp/openapi.fresh.json
          diff openapi.json /tmp/openapi.fresh.json
```

- [ ] **Step 2: Validate YAML syntax**

```bash
python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"
```

Expected: no error.

- [ ] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: verify openapi.json check-in is fresh"
```

---

### Task 13: Open the PR

**Files:** none

- [ ] **Step 1: Push branch**

```bash
git push -u origin chore/jot-protocol
```

- [ ] **Step 2: Open the PR**

```bash
gh pr create --title "feat(protocol): extract shared/jot-protocol + OpenAPI (Phase B)" --body "$(cat <<'EOF'
## Summary
- New `shared/jot-protocol` crate: every wire-format DTO previously inlined under `server/api/src/routes/*.rs`, plus `ApiErrorCode`, `ApiErrorResponse`, and `PROTOCOL_VERSION`.
- `utoipa::ToSchema` on every wire type.
- `cargo run -p jot-protocol --bin gen-openapi > openapi.json` produces a complete OpenAPI document, checked into the repo.
- `server/api` re-imports the types and emits `ApiErrorResponse` from its `IntoResponse` impl.
- `clients/web` and `clients/android` now have type-generation scripts and a proof-of-concept generated artifact each.
- CI fails if `openapi.json` drifts from what `gen-openapi` produces.

Implements Phase B of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Out of scope
- Full migration of every client consumer to generated types — only one proof-of-concept import in each of `clients/web` and `clients/android`. Migration of remaining consumers is tracked as a follow-up.
- The `server/api` → `clients/jot-cli` cross-boundary dependency still exists (the `jot` binary embeds the server). That gets resolved in Phase C2/C3.

## Test plan
- [ ] `cargo build --workspace --all-targets` green.
- [ ] `cargo test --workspace --no-fail-fast` matches Phase A baseline.
- [ ] `cargo run -p jot-protocol --bin gen-openapi | diff openapi.json -` empty.
- [ ] `bash clients/web/scripts/gen-types.sh` succeeds.
- [ ] `bash clients/android/scripts/gen_types.sh` succeeds.
- [ ] `bash scripts/build-spa.sh` succeeds.
- [ ] `cd clients/android && flutter build apk --debug` succeeds.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```

- [ ] **Step 3: Watch CI green, merge, delete branch**

Standard finalization. If `Verify openapi.json is up to date` step fails,
that means a struct was added/changed without re-running gen-openapi —
re-run locally, recommit, push.
