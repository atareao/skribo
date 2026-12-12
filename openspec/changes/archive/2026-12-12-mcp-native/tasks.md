# Tasks Checklist (TDD)

## mcp-native (backend)
- [x] Añadir la feature Cargo `mcp` + deps opcionales `rmcp` (server/macros/schemars/transport-io/transport-streamable-http-server, default-features=false) y `schemars`.
- [x] Verificar que el build por defecto sigue sin compilar rmcp/schemars y que `--features mcp` compila.
- [x] Implementar `src/mcp.rs`: struct servidor con `#[tool_router]`/`#[tool_handler]`, `ServerHandler`, e `Implementation`/`ServerCapabilities`.
- [x] Tool `list_posts` → `content::list_posts` (misma semántica que `GET /api/admin/posts`).
- [x] Tool `get_post` → `content::get_admin_post`.
- [x] Tool `search_posts` → `content::search_posts` (con `q` requerido).
- [x] Tool `create_post` → `content::create_post` + `sitemap::invalidate`.
- [x] Tool `update_post` → `content::update_post` + `sitemap::invalidate`.
- [x] Tool `delete_post` → `content::delete_post` + `sitemap::invalidate`.
- [x] Errores de dominio → tool error (`isError: true`) con código estable; sin panics.
- [x] Transporte **stdio**: `serve_stdio` con JSON-RPC por stdin/stdout; diagnósticos solo a stderr.
- [x] Transporte **HTTP**: `StreamableHttpService` + `LocalSessionManager`, montado en `web.rs` en `mcp.http_path`, con auth Bearer (`mcp.bearer_token`, comparación en tiempo constante, fail-closed).
- [x] Gating runtime: `mcp.enabled`/`mcp.transport`/`mcp.http_path` leídos en vivo (`ArcSwap`); `/mcp` → 404 si deshabilitado o transporte≠http.
- [x] `skribo mcp-stdio` en `main.rs`: servir si feature+transporte; error claro si no.
- [x] Tests deterministas sin red real: tools contra BD de test; stdio round-trip (`initialize`/`tools/list`); HTTP bearer válido/inválido/ausente → 401; MCP deshabilitado → 404.
- [x] `cargo test` (con y sin `--features mcp`), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` en verde.

## docs
- [x] `docs/mcp-native.md` (qué es, transportes, tools, activación, build con/sin feature).
- [x] Actualizar `docs/dynamic-config.md` (categoría `mcp` ya documentada; enlazar el nuevo doc).
