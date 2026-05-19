# CONTEXT — jot

## Current Task
Phase A du repo-split (server/clients/shared) — déplacements de fichiers
purs, aucune logique modifiée. Suivants : Phase B (jot-protocol), C1–C5
(mcp-core, jot-server, jot-mcp-stdio, OAuth, déprécation device JWT).

## Key Decisions
- Layout finalisé : `shared/jot-core`, `server/{api,storage,detect}`,
  `clients/{jot-cli,mobile-ffi,web,android,website}`. Workspace virtuel
  racine unique.
- Serveur MCP planifié : `server/mcp-core` (lib transport-agnostique) +
  endpoint `/mcp` Streamable HTTP dans `jot-server` (Phase C2) +
  binaire `jot-mcp` stdio bridge (Phase C3).
- Auth migrera vers OAuth 2.1 + PKCE + DCR (Phase C4), JWT device
  legacy supporté en parallèle puis retiré (Phase C5).

## Next Steps
- Ouvrir la PR `chore/repo-split` et la merger après CI verte.
- Démarrer Phase B (`shared/jot-protocol` + OpenAPI).
- Plans détaillés sous `docs/superpowers/plans/2026-05-19-phase-*.md`.
