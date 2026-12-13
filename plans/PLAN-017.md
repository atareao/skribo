# PLAN-017 — Gestión de redirecciones (CRUD en panel)

- **Issue:** #57 (https://github.com/atareao/skribo/issues/57)
- **Change OpenSpec:** `openspec/changes/admin-redirects/` (deltas sobre `content-posts`, `admin-shell`, `url-invariants`)
- **Rama:** `feature/admin-redirects`
- **Estado:** OpenSpec redactado — pendiente de aprobación para TDD
- **Docs:** `docs/redirects.md` (nuevo)

## Objetivo
Exponer CRUD completo de redirecciones en el panel `/admin` (página `/admin/redirects`), coherente con la tabla `redirects` y el lookup público ya existente (`src/public/redirects.rs`).

## Estado actual (diagnóstico)
- Tabla `redirects` existe (`migrations/0001_init.sql:174`): `id`, `from_path` (UNIQUE), `to_path`, `status_code` (301/302/307/308), timestamps.
- Lookup público en `src/public/redirects.rs`: `lookup_redirect` (prueba path tal cual, con/sin barra), `is_safe_redirect_target` (same-site, no CR/LF, no authority injection), `is_self_loop` (normalizado), `status_from_code` (301/302/307/308).
- Fallback `public_fallback` consulta redirects antes de 404; safety checks + self-loop → 404 si falla.
- Import WP (`src/import/persist.rs`) crea redirects 301 automáticos.
- **FALTA**: modelos Rust, repositorio CRUD, API admin, UI en panel.

## Alcance
- **Modelo** (`src/content/models.rs`): `Redirect`, `NewRedirect` (serde, validación campos opcionales).
- **Repositorio** (`src/content/db.rs`): `list_redirects`, `get_redirect`, `create_redirect`, `update_redirect`, `delete_redirect`.
- **API admin** (`src/api/redirects.rs` nuevo + registro en `src/api.rs`/`src/web.rs`): `GET /api/admin/redirects` (paginado, filtros opcionales), `POST`, `GET /{id}`, `PUT /{id}`, `DELETE /{id}`. Validaciones backend: `is_safe_redirect_target`, `is_self_loop`, `status_code` ∈ {301,302,307,308}, `from_path` UNIQUE.
- **UI admin** (`admin-ui/src/pages/Redirects.tsx`): tabla paginada (antd `Table`+`Pagination`), columnas from→to/status/creado; botón "Nueva"; formulario crear/editar (modal o página) con `FormField` (from_path, to_path, Select status_code); validación cliente (path absoluto, same-site); feedback errores backend (400 path inseguro, self-loop, duplicado); Modal confirmación eliminar.
- **Rutas**: `admin-ui/src/App.tsx` → `/admin/redirects` (lazy); `AdminLayout.tsx` menú item "Redirecciones" (icono `SwapOutlined`).
- **Tests**: `tests/redirects_test.rs` (validaciones, API integración), `admin-ui/src/pages/Redirects.test.tsx` (tabla, form, validaciones, eliminar).

## No-goals
- Regex/wildcard en paths (solo exacto, como hoy).
- Import/export masivo.
- Redirecciones condicionadas (por user-agent, geo, etc.).

## Metodología
Issue (#57) → change OpenSpec → spec (aprobada) → TDD RED→GREEN→REFACTOR → auditoría (`@rust-reviewer` + `@react-reviewer`) → `openspec archive` → PR a `development`.

## Tareas
1. RED: tests Rust (validaciones, API integración) y frontend (tabla, form, validaciones, eliminar). Rojos.
2. GREEN: modelo, repo, API, UI, rutas, menú. Gates verdes.
3. REFACTOR: validaciones compartidas (`src/validation.rs` o reutilizar `public::redirects`), consistencia UI con `Posts.tsx`/`Media.tsx`.
4. Cierre: auditorías, `docs/redirects.md`, `openspec archive`.

## Criterios de aceptación
- `GET /api/admin/redirects` lista paginada; `POST` crea con validación; `PUT` actualiza; `DELETE` borra.
- Validaciones backend rechazan paths inseguros (external, self-loop, malformados) con 400 descriptivo.
- UI permite crear/editar/borrar; feedback de errores; tabla paginada.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run`, `npx tsc --noEmit`, `npm run lint`, `npm run build` verdes.