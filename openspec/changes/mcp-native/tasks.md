# Tasks Checklist (TDD)

## mcp-native (backend)
- [ ] Añadir la feature Cargo `mcp` + deps opcionales `rmcp` (server/macros/schemars/transport-io/transport-streamable-http-server, default-features=false) y `schemars`.
- [ ] Verificar que el build por defecto sigue sin compilar rmcp/schemars y que `--features mcp` compila.
- [ ] Implementar `src/mcp.rs`: struct servidor con `#[tool_router]`/`#[tool_handler]`, `ServerHandler`, e `Implementation`/`ServerCapabilities`.
- [ ] Tool `list_posts` → `content::list_posts` (misma semántica que `GET /api/admin/posts`).
- [ ] Tool `get_post` → `content::get_admin_post`.
- [ ] Tool `search_posts` → `content::search_posts` (con `q` requerido).
- [ ] Tool `create_post` → `content::create_post` + `sitemap::invalidate`.
- [ ] Tool `update_post` → `content::update_post` + `sitemap::invalidate`.
- [ ] Tool `delete_post` → `content::delete_post` + `sitemap::invalidate`.
- [ ] Errores de dominio → tool error (`isError: true`) con código estable; sin panics.
- [ ] Transporte **stdio**: `serve_stdio` con JSON-RPC por stdin/stdout; diagnósticos solo a stderr.
- [ ] Transporte **HTTP**: `StreamableHttpService` + `LocalSessionManager`, montado en `web.rs` en `mcp.http_path`, con auth Bearer (`mcp.bearer_token`, comparación en tiempo constante, fail-closed).
- [ ] Gating runtime: `mcp.enabled`/`mcp.transport`/`mcp.http_path` leídos en vivo (`ArcSwap`); `/mcp` → 404 si deshabilitado o transporte≠http.
- [ ] `skribo mcp-stdio` en `main.rs`: servir si feature+transporte; error claro si no.
- [ ] Tests deterministas sin red real: tools contra BD de test; stdio round-trip (`initialize`/`tools/list`); HTTP bearer válido/inválido/ausente → 401; MCP deshabilitado → 404.
- [ ] `cargo test` (con y sin `--features mcp`), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` en verde.

## docs
- [ ] `docs/mcp-native.md` (qué es, transportes, tools, activación, build con/sin feature).
- [ ] Actualizar `docs/dynamic-config.md` (categoría `mcp` ya documentada; enlazar el nuevo doc).
