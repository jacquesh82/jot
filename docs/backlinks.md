# Backlinks & Knowledge Graph — Developer Guide

Logseq-style link graph layered on the block schema. Architecture in
[`docs/superpowers/specs/2026-05-12-backlinks-design.md`](superpowers/specs/2026-05-12-backlinks-design.md).

## Link syntax

Parsed by [`crates/core/src/blocks/links.rs`](../crates/core/src/blocks/links.rs)
(Rust) and mirrored by [`spa/src/blocks/links.ts`](../spa/src/blocks/links.ts)
(TS). Every save runs the parser and persists rows via
`PUT /blocks/:id/links` (idempotent replace).

| Syntax           | `link_kind`            | `target_kind` | `target_id`            | Example                     |
|------------------|------------------------|---------------|------------------------|-----------------------------|
| `[[Page]]`       | `page_ref`             | `note`        | resolved `note.id`     | `See [[Roadmap]]`           |
| `[[Page]]` *(no match)* | `page_ref_unresolved` | `note`   | `lowercase(title)`     | `See [[Future Idea]]`       |
| `((uuid))`       | `block_ref`            | `block`       | `block.id`             | `See ((550e…0000))`         |
| `!((uuid))`      | `block_embed`          | `block`       | `block.id`             | `!((550e…0001))`            |
| `#tag`           | `tag`                  | `tag`         | tag name (lowercase)   | `Mark as #urgent`           |

## Resolution model

`[[Title]]` is **identity-global**: it resolves to any note titled "Title"
across all boards owned by the calling identity. Titles are E2E-encrypted, so
**the server cannot resolve them** — resolution lives client-side.

- **Client-side title index** —
  [`spa/src/blocks/titleIndex.ts`](../spa/src/blocks/titleIndex.ts) keeps a
  `Map<lowercase_title, note_id>` built at session start by fetching `/notes`
  and decrypting each `title_b64`. WebSocket `note_*` events and local title
  patches keep it live. Optionally cached in `localStorage` for fast startup.
- **Conflict rule** — if two notes share a title, **most-recently-updated wins**,
  with the other ids returned in `conflicts` for an "⚠ Ambiguous" hover hint.
- **Unresolved → resolved** — a `[[Future Idea]]` with no match is persisted as
  `page_ref_unresolved`. When a note with that title is later created, the
  server runs `POST /links/reconcile-title` (also exposed to clients) which
  bulk-updates all matching rows to `page_ref` with the new `note.id`.

## Auto-extraction pipeline

Every block save (create or content patch) — in both SPA and CLI — runs:

1. Parse plaintext → `Vec<ExtractedLink>` (Rust) / `ExtractedLink[]` (TS).
2. Resolve `[[Title]]` against the title index: match → `page_ref`, miss →
   `page_ref_unresolved`.
3. `PUT /blocks/:id/links` with the full set. The endpoint is idempotent —
   the server replaces all rows for that source block.

The graph populates silently; no manual API call needed.

## Pages board lifecycle

The first `POST /pages` for an identity lazily creates a board with
`board_kind = 'pages'`. Subsequent calls return the existing one — uniqueness
is enforced server-side. Pages board is pinned to the top of the sidebar with
a 📄 icon. Clicking an unresolved `[[Page]]` triggers `POST /pages { title }`
which creates the board (if needed), creates the note, runs the reconcile,
and navigates to the new note.

## Embedding pipeline

Opt-in, per-identity. Stored in `identities.embeddings_enabled` (default `0`).

**Privacy warning** surfaced in Settings: enabling it sends block **plaintexts**
to the server for embedding, breaking E2E for the suggestion pipeline only
(block bodies, titles, and metadata remain encrypted at rest).

When **off**: SPA skips `/embeddings/upsert` calls; `/suggestions/related`
returns `{ enabled: false, results: [] }`.

When **on**, for every text block ≥30 chars:

1. Client computes `sha256(plaintext)`.
2. Client calls `POST /embeddings/upsert { block_id, plaintext }`.
3. Server skips if `text_hash` matches; else calls `ruvector.embed()` and
   upserts `block_embeddings`.

Ruvector adapter ([`crates/api/src/ruvector.rs`](../crates/api/src/ruvector.rs))
wraps the local index. When no real ruvector binary is installed, a **Stub
fallback** returns deterministic zero-vectors so tests and dev environments
still pass — production deployments enable the real adapter via env.

Endpoints:

- `POST /embeddings/upsert` — single-block upsert (204).
- `GET /embeddings/status` — `{ enabled, indexed, total }` for progress UI.
- `PUT /embeddings/enabled` — `{ enabled: bool }` toggles the identity flag.
- `POST /embeddings/reindex` — kicks off a background job that embeds every
  block of the identity without an entry. Emits `embedding_indexed` WS events.
- `GET /suggestions/related?note_id=…&top_k=5` (or `?tag=…`) — k-NN over the
  identity's embeddings, returns `[{ block_id, source_note_id, score,
  snippet_b64 }]`.

## API surface

| Endpoint                              | Spec                                                    |
|---------------------------------------|---------------------------------------------------------|
| `GET  /resolve/page?title=<t>`        | `{ matches: [{ note_id, board_id }], conflicts_count }` (server-side fallback when client lacks the index). |
| `POST /pages`                         | Body `{ title }`. Auto-creates Pages board + note. Returns `{ note_id, board_id, created }`. |
| `POST /links/reconcile-title`         | Body `{ title, note_id }`. Bulk-flip `page_ref_unresolved` → `page_ref`. |
| `POST /embeddings/upsert`             | Body `{ block_id, plaintext }`. 204.                    |
| `GET  /embeddings/status`             | `{ enabled, indexed, total }`.                          |
| `PUT  /embeddings/enabled`            | Body `{ enabled }`. Toggles per-identity opt-in.        |
| `POST /embeddings/reindex`            | 202 Accepted, background job.                           |
| `GET  /suggestions/related`           | `?note_id=` or `?tag=`, optional `top_k`.               |

New WS events: `page_resolved`, `embedding_indexed`.

## SPA keyboard shortcuts

Implemented in
[`spa/src/components/LinkAutocomplete.tsx`](../spa/src/components/LinkAutocomplete.tsx)
+ [`spa/src/blocks/BlockEditor.tsx`](../spa/src/blocks/BlockEditor.tsx).

| Trigger    | Action                                                          |
|------------|-----------------------------------------------------------------|
| `[[`       | Opens page autocomplete (titleIndex source).                    |
| `#`        | Opens tag autocomplete (`GET /tags` cache source).              |
| `↑` / `↓`  | Navigate suggestions.                                           |
| `Enter`    | Pick the highlighted entry (or "➕ Create …" row).               |
| `Esc`      | Dismiss the dropdown without inserting.                         |
| Click link | Navigate to the note / block / tag page. Unresolved `[[Page]]` clicks trigger `POST /pages`. |

## CLI

Implemented in [`crates/cli/src/commands/page.rs`](../crates/cli/src/commands/page.rs)
and [`crates/cli/src/commands/suggestions.rs`](../crates/cli/src/commands/suggestions.rs).

| Command                          | Action                                                |
|----------------------------------|-------------------------------------------------------|
| `jot page resolve <title>`       | Calls `/resolve/page` — prints matches & conflicts.   |
| `jot page create <title>`        | Calls `POST /pages` — creates (or returns) the note.  |
| `jot suggestions --note <id>`    | Calls `/suggestions/related` — prints top-k related.  |

## See also

- [`docs/blocks.md`](./blocks.md) — block schema this graph is built on.
- [`docs/superpowers/specs/2026-05-12-backlinks-design.md`](superpowers/specs/2026-05-12-backlinks-design.md) — full architecture.
