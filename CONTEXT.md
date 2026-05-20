# CONTEXT — jot

## Current Task
Repo-split + MCP + OAuth chantier **terminé**. Toutes les phases A → C5
mergées. Branche `chore/wire-stubs` câble les méthodes JotOps restantes
(list_journal, move_block, get_board) ; `search` reste stubbé proprement
en attendant une décision protocole sur l'endpoint `/search`.

## Key Decisions
- Layout final : `shared/{jot-core,jot-protocol}` ; `server/{api,storage,
  detect,mcp-core,auth,jot-server}` ; `clients/{jot-cli,jot-mcp-stdio,
  mobile-ffi,web,android,website}`. Workspace racine virtuel unique.
- Serveur MCP en place : endpoint `/mcp` (Streamable HTTP) dans
  `jot-server` + binaire `jot-mcp` stdio (lancé par Claude Desktop/Code).
- Auth OAuth 2.1 + PKCE + DCR fonctionnelle. Dual Bearer (OAuth + legacy
  device JWT) côté serveur ; déprécation legacy gated par
  `--legacy-device-tokens` (default off).
- Clients tous migrés : CLI/TUI/web/Android sur OAuth Auth Code + PKCE
  avec auto-refresh ; jot-mcp-stdio partage les tokens.

## Next Steps
- Live-test du flow `jot login` browser end-to-end (SPA + Android).
- Câbler `search` MCP via ruvector quand la décision proto est prise.
- Après une release de monitoring : supprimer le path device JWT legacy
  et bumper `PROTOCOL_VERSION` à `2.0`.
