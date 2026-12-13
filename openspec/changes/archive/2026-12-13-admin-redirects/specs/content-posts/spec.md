# Spec Delta

## ADDED Requirements

### Requirement: Modelo de redirección
El sistema SHALL definir structs `Redirect` y `NewRedirect` con campos: `id` (UUID v7), `from_path` (TEXT NOT NULL UNIQUE), `to_path` (TEXT NOT NULL), `status_code` (INTEGER NOT NULL DEFAULT 301 CHECK IN (301,302,307,308)), `created_at`, `updated_at`. `from_path` y `to_path` SHALL validarse como paths absolutos same-site (reglas de `is_safe_redirect_target`), y `from_path` SHALL ser único.

#### Scenario: Creación de redirect válido
- **GIVEN** un payload con `from_path="/viejo/"`, `to_path="/nuevo/"`, `status_code=301`
- **WHEN** se llama a `POST /api/admin/redirects`
- **THEN** se crea el redirect con `id` UUID v7 y timestamps

#### Scenario: Rechazo de path inseguro
- **GIVEN** un payload con `to_path="https://evil.com"` o `to_path="//evil.com"`
- **WHEN** se valida en la API
- **THEN** se responde 400 con error descriptivo

#### Scenario: Rechazo de self-loop
- **GIVEN** `from_path="/a/"` y `to_path="/a"`
- **WHEN** se valida
- **THEN** se responde 400 (mismo path normalizado)

### Requirement: Repositorio de redirecciones
`src/content/db.rs` SHALL exponer: `list_redirects(limit, offset) -> (Vec<Redirect>, total)`, `get_redirect(id) -> Option<Redirect>`, `create_redirect(NewRedirect) -> Redirect`, `update_redirect(id, NewRedirect) -> Option<Redirect>`, `delete_redirect(id) -> bool`.

#### Scenario: Listado paginado
- **GIVEN** 25 redirects en BD
- **WHEN** `list_redirects(10, 0)`
- **THEN** devuelve 10 items y total=25
