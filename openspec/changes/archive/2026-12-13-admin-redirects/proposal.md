# Proposal: Gestión de redirecciones en el panel admin

## Why
La tabla `redirects` y su lookup en el fallback público (`src/public/redirects.rs`) ya existen y funcionan (emitidos 301/302/307/308 antes del 404; safety checks; import WP los crea). **Pero no hay UI ni API admin** para gestionarlas manualmente. El usuario no puede ver, crear, editar ni borrar redirecciones.

## What Changes
- **Modelo Rust** (`src/content/models.rs`): `Redirect` + `NewRedirect` (campos `id`, `from_path`, `to_path`, `status_code`, `created_at`, `updated_at`).
- **Repositorio** (`src/content/db.rs`): CRUD completo (`list`, `get`, `create`, `update`, `delete`).
- **API admin** (`src/api/redirects.rs`): `GET /api/admin/redirects` (paginado), `POST`, `PUT /{id}`, `DELETE /{id}` con validaciones idénticas al lookup público (`is_safe_redirect_target`, `is_self_loop`, status_code ∈ {301,302,307,308}).
- **UI admin** (`admin-ui/src/pages/Redirects.tsx` + ruta en router): página `/admin/redirects` con tabla paginada, formulario crear/editar (modal o página), botón eliminar con confirmación. Validación cliente + feedback errores backend.
- **Tests**: unit (validaciones), integración (API + safety), frontend (tabla, form, validaciones).

## Capabilities

### Modified Capabilities
- `url-invariants`: la gestión manual de `redirects` pasa a ser operable desde el panel, coherente con la lógica de lookup existente.
- `admin-shell`: nueva página `/admin/redirects` en el menú lateral.

### Added Capabilities
- `admin-redirects`: CRUD completo de redirecciones en el panel.

## Impact
- `src/content/models.rs`, `src/content/db.rs`, `src/api/redirects.rs` (nuevo), `src/api.rs`, `src/web.rs`, `admin-ui/src/pages/Redirects.tsx`, `admin-ui/src/App.tsx` (ruta), `admin-ui/src/components/AdminLayout.tsx` (menú).
- Tests: `tests/redirects_test.rs` (nuevo), `admin-ui/src/pages/Redirects.test.tsx`.
- Docs: `docs/redirects.md` (nuevo).
