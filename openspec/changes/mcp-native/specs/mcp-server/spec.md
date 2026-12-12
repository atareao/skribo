# mcp-server Specification

## Purpose

Exponer un servidor MCP nativo (HTTP y stdio) que permita a agentes gestionar el contenido de
Skribo reutilizando la misma capa de servicio que el panel admin.

## ADDED Requirements

### Requirement: Opt-in Compilation

El servidor MCP SHALL compilarse solo tras la feature Cargo `mcp`. Sin ella, el binario SHALL
NO compilar `rmcp`/`schemars`, la ruta MCP SHALL responder `404` y `skribo mcp-stdio` SHALL
terminar con un mensaje claro de que MCP no está compilado.

#### Scenario: Build por defecto sin MCP
- **GIVEN** un binario compilado sin la feature `mcp`
- **WHEN** se solicita `GET /mcp`
- **THEN** responde `404` y `skribo mcp-stdio` avisa de que MCP no está compilado.

#### Scenario: Build con MCP
- **GIVEN** un binario compilado con `--features mcp`
- **WHEN** MCP está habilitado y el transporte es `http`
- **THEN** el endpoint MCP queda disponible en `mcp.http_path`.

### Requirement: Runtime Activation (fail-closed)

La activación SHALL regirse por las settings en vivo: `mcp.enabled` (master),
`mcp.transport` (`http`|`stdio`), `mcp.http_path` y `mcp.bearer_token` (secreto). El endpoint
HTTP SHALL responder `404` si `mcp.enabled` es falso o el transporte activo no es `http`, y
SHALL rechazar peticiones sin un `Authorization: Bearer` válido.

#### Scenario: MCP deshabilitado
- **GIVEN** `mcp.enabled = false`
- **WHEN** se solicita el endpoint MCP
- **THEN** responde `404`.

#### Scenario: Bearer inválido o ausente
- **GIVEN** `mcp.enabled = true`, transporte `http` y `mcp.bearer_token` con valor
- **WHEN** se solicita el endpoint sin cabecera `Authorization` o con un token distinto
- **THEN** responde `401`.

#### Scenario: Token vacío (fail-closed)
- **GIVEN** `mcp.enabled = true` y `mcp.bearer_token` vacío
- **WHEN** se solicita el endpoint con cualquier cabecera
- **THEN** responde `401` (nunca sirve sin credencial).

### Requirement: Content Tools

El servidor MCP SHALL exponer tools de contenido que deleguen en la misma capa de servicio que
las rutas admin, devolviendo errores de tool (`isError: true`) con códigos estables y sin
filtrar credenciales:

- Lectura: `list_posts` (`post_type?`, `status?`, `limit?`, `offset?`), `get_post` (`id`),
  `search_posts` (`q`, `post_type?`, `status?`, `limit?`, `offset?`).
- Escritura: `create_post` (campos de `NewPost`), `update_post` (`id` + campos de `NewPost`),
  `delete_post` (`id`).

Las tools de escritura SHALL invalidar el sitemap como la ruta admin equivalente.

#### Scenario: Listar posts
- **GIVEN** posts existentes en la BD
- **WHEN** se invoca `list_posts`
- **THEN** devuelve `{items, total, limit, offset}` con la misma semántica que `GET /api/admin/posts`.

#### Scenario: Crear un post
- **GIVEN** un payload válido de `NewPost`
- **WHEN** se invoca `create_post`
- **THEN** el post se persiste (con `content_html` precompilado) y el sitemap se invalida.

#### Scenario: Error de dominio como tool error
- **GIVEN** un `post_type` o `status` inválido
- **WHEN** se invoca la tool correspondiente
- **THEN** devuelve un error de tool (`isError: true`) con un código estable, sin panic.

### Requirement: stdio Transport

`skribo mcp-stdio` SHALL servir MCP por JSON-RPC sobre stdin/stdout cuando la feature `mcp`
esté compilada y el transporte activo sea `stdio`, sin emitir diagnósticos por stdout.

#### Scenario: Handshake por stdio
- **GIVEN** el binario con `--features mcp` y transporte `stdio`
- **WHEN** se lanza `skribo mcp-stdio` y se envía `initialize` + `tools/list` por stdin
- **THEN** responde por stdout con las tools expuestas y sin ruido no-JSON.
