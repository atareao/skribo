# MCP nativo (`/mcp` + `skribo mcp-stdio`)

## Qué es

Servidor **Model Context Protocol** nativo de Skribo, embebido en el mismo binario, para que
agentes gestionen el contenido del CMS con la misma semántica que el panel admin. Se apoya en
`rmcp` (mismo crate/patrón que `apimail`) y vive tras una **feature Cargo `mcp` opt-in**.

## Ficheros implicados

- `src/mcp.rs` — servidor `SkriboMcp` (`#[tool_router]`/`#[tool_handler]`, `ServerHandler`),
  las 6 tools, `serve_stdio` (transporte stdio) y `streamable_http_service` (transporte HTTP).
- `src/main.rs` — subcomando `skribo mcp-stdio`.
- `src/web.rs` — `mount_mcp_http_router` + `mcp_guard` (montaje y gating del endpoint HTTP).
- `src/public/redirects.rs` — exención de la normalización de barra final para el path MCP.
- `src/config/settings.rs` — `McpSettings` (`enabled`, `transport`, `http_path`, `bearer_token`).
- `Cargo.toml` — `[features] mcp = ["dep:rmcp", "dep:schemars"]` + deps opcionales.

## Cómo funciona

### Tools (lectura + escritura de contenido)

Cada tool delega en la **misma capa de servicio** que su ruta admin (`crate::content::*`), así
que hereda reglas y errores; las de escritura invalidan el sitemap igual que el admin.

| Tool | Args | Delegación |
|---|---|---|
| `list_posts` | `post_type?`, `status?`, `limit?`, `offset?` | `content::list_posts` |
| `get_post` | `id` | `content::get_admin_post` |
| `search_posts` | `q` (req.), `post_type?`, `status?`, `limit?`, `offset?` | `content::search_posts` |
| `create_post` | campos de `NewPost` | `content::create_post` + `sitemap::invalidate` |
| `update_post` | `id` + campos de `NewPost` | `content::update_post` + `sitemap::invalidate` |
| `delete_post` | `id` | `content::delete_post` + `sitemap::invalidate` |

Los errores de dominio se devuelven como **tool errors** (`isError: true`) con códigos estables
(`validation:`, `not_found:`, `conflict:`, `unauthorized:`, `forbidden:`, `internal_error`),
sin panic y sin filtrar credenciales.

### Transportes (mutuamente excluyentes)

- **HTTP** — Streamable HTTP montado en `mcp.http_path` (default `/mcp`) sobre el mismo
  listener; requiere `Authorization: Bearer <mcp.bearer_token>` (comparación en tiempo
  constante). Sesiones en memoria (`LocalSessionManager`).
- **stdio** — `skribo mcp-stdio` sirve JSON-RPC por stdin/stdout (diagnósticos solo a stderr).

### Gating (fail-closed)

| Condición | Resultado |
|---|---|
| Feature `mcp` no compilada | `/mcp` → 404; `mcp-stdio` avisa «no compilado» y sale con fallo |
| `mcp.enabled = false` | HTTP → 404; `serve_stdio` → `Disabled` |
| `mcp.transport != http` (HTTP) / `!= stdio` (stdio) | 404 / `WrongTransport` |
| Bearer ausente, distinto o `mcp.bearer_token` vacío | 401 (`WWW-Authenticate: Bearer`) |

## Variables / configuración

Settings en la tabla `settings` (recarga en caliente vía `ArcSwap`):

| Clave | Tipo | Notas |
|---|---|---|
| `mcp.enabled` | bool | master switch |
| `mcp.transport` | texto | `http` \| `stdio` |
| `mcp.http_path` | texto | path del endpoint HTTP (default `/mcp`) |
| `mcp.bearer_token` | secreto | token Bearer del endpoint HTTP |

`enabled`, `transport` y `bearer_token` se leen **en vivo** por request. **`http_path` se fija
en el arranque**: cambiarlo en caliente exige reinicio. No hay env `SKRIBO_*` nueva.

## Cómo habilitar / desplegar

```bash
# Build con MCP (sin la feature, el binario no cambia: /mcp → 404)
cargo build --release --features mcp
# stdio
./target/release/skribo mcp-stdio
```

En contenedor (binario inmutable) hay que compilar la imagen con `--features mcp`; un build por
defecto no trae MCP.

## Decisiones

- **`rmcp`** (mismo crate que `apimail`) tras feature opt-in; sin la feature no se compilan
  `rmcp`/`schemars` ni se monta ruta MCP alguna.
- **Delegación** en `content::*` (una sola capa de verdad; nada más permisivo que el admin).
- **Fail-closed** en el gating y en el Bearer (token vacío → 401).

## Follow-ups (no bloqueantes)

- **Comparación en tiempo constante con fuga de longitud**: `mcp_token_matches` (y `emails_match`)
  retornan antes si difieren longitudes; eliminar con un digest/HMAC de longitud fija.
- **`http_path` solo en arranque**: si se quiere hot-reload del path, remontar el router.
- **Tools de settings/media**: fuera del alcance de esta iteración.
- **Transportes SSE legados**: no soportados.
