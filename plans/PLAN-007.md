# PLAN-007 — MCP nativo (Fase 5)

**Issue:** #22 · **OpenSpec change:** `mcp-native` · **Rama:** `feature/mcp-native`

## Objetivo
Implementar el servidor MCP nativo de Skribo (HTTP `/mcp` con Bearer + `skribo mcp-stdio`),
tras una feature Cargo opt-in, exponiendo tools de contenido que reutilizan la capa
`content::*` del panel admin.

## Alcance
- `src/mcp.rs`: servidor `rmcp` con 6 tools (`list_posts`, `get_post`, `search_posts`,
  `create_post`, `update_post`, `delete_post`).
- Transportes mutuamente excluyentes: HTTP (Streamable HTTP, montado en `web.rs`) y stdio
  (`main.rs`).
- Gating runtime fail-closed por `mcp.*` (settings en vivo).

## Fuera de alcance
- Tools de settings o media; transportes SSE legados.

## Tareas
Ver `openspec/changes/mcp-native/tasks.md`.

## Criterios de aceptación
- Build por defecto sin MCP (404 en `/mcp`); build `--features mcp` funcional.
- `/mcp` exige Bearer válido (401 si falta/incorrecto/vacío); 404 si deshabilitado o transporte≠http.
- Tools delegan en `content::*`; escritura invalida sitemap; errores de dominio como tool errors.
- `skribo mcp-stdio` sirve JSON-RPC limpio por stdout.
- `cargo test` (con y sin feature), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` verdes.
- Auditoría `@rust-reviewer` APROBADA.
