# CONTEXT — jot

## Current Task
Phase C2 done: `server/jot-server` binary — HTTP routes + `/mcp` Streamable HTTP endpoint.

## Key Decisions
- `jot serve` removed from CLI; replaced by `jot-server serve` (separate binary).
- MCP endpoint at `/mcp` backed by `mcp_core::McpServer` + `StorageOps` impl of `JotOps`.
- Routes kept at bare paths (no `/api/v1` prefix) to avoid breaking SPA + mobile clients.
- Auth for `/mcp`: thread-local `AuthContext` with hard-coded all-non-admin scopes until OAuth (C4).

## Next Steps
- Phase C3: `jot-mcp` stdio bridge binary (for LLM IDE integrations).
- Phase C4: replace hard-coded MCP scopes with OAuth-derived claims.
- Fill in stubbed JotOps methods: `search` (ruvector), `list_journal`, `move_block`.
