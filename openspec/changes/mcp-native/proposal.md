# Proposal: MCP Nativo (HTTP + stdio)

## Why
Skribo declara MCP en `AGENTS.md` y ya tiene `McpSettings` (`enabled`, `transport`,
`http_path`, `bearer_token`) y el subcomando `mcp-stdio`, pero `src/mcp.rs` es un stub y
`mcp-stdio` no hace nada. Exponer MCP permite que agentes gestionen el contenido del CMS con
la misma semántica que el panel admin, sin abrir superficie nueva: cada tool delega en la
misma capa de servicio (`content::*`).

## What Changes
- Servidor MCP basado en **`rmcp`** (mismo crate y patrón que `apimail`), tras la **feature
  Cargo `mcp`** opt-in: sin la feature no se compilan `rmcp`/`schemars`, `/mcp` responde 404 y
  `mcp-stdio` avisa de que no está compilado.
- **Tools de contenido** (lectura + escritura): `list_posts`, `get_post`, `search_posts`,
  `create_post`, `update_post`, `delete_post`. Delegan en `content::list_posts`/
  `get_admin_post`/`search_posts`/`create_post`/`update_post`/`delete_post` y, en escritura,
  invalidan el sitemap como el admin.
- **Dos transportes mutuamente excluyentes**:
  - **HTTP**: montado en `mcp.http_path` (default `/mcp`), con `Authorization: Bearer
    {mcp.bearer_token}` (comparación en tiempo constante; token vacío → fail-closed).
  - **stdio**: `skribo mcp-stdio` (JSON-RPC por stdin/stdout).
- Gating en runtime por settings en vivo (`ArcSwap`): `mcp.enabled` (master),
  `mcp.transport` (`http`|`stdio`), `mcp.http_path`, `mcp.bearer_token` (secreto). `/mcp`
  responde 404 si MCP está deshabilitado o el transporte activo no es `http`.

## Impact
- `src/mcp.rs` (implementación real), `src/main.rs` (`mcp-stdio`), `src/web.rs` (montaje del
  endpoint HTTP), `Cargo.toml` (feature `mcp` + deps `rmcp`/`schemars` opcionales).
- Sin cambios de contrato público ni del panel admin.
- No-goals: tools de settings/media; transportes SSE legados.
