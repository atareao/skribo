# PLAN-027 — Sistema de temas CSS versionados para el blog

- **Issue:** #81 (https://github.com/atareao/skribo/issues/81)
- **OpenSpec change:** `openspec/changes/css-themes/`
- **Estado:** implementado (pendiente de PR)
- **Fecha:** 2026-12-14

## Objetivo

Permitir gestionar el CSS del blog público desde `/admin`, con cacheo HTTP correcto y versionado para cache-busting, sin ficheros de configuración ni ediciones directas de `static/css/main.css`.

## Modelo de datos

Tabla `css_versions`, una fila por tema:

- `id` INTEGER PK AUTOINCREMENT
- `name` TEXT NOT NULL UNIQUE (global, dark, light, custom, …)
- `css_content` TEXT NOT NULL DEFAULT ''
- `is_active` INTEGER NOT NULL DEFAULT 0 (exactamente uno activo)
- `is_default` INTEGER NOT NULL DEFAULT 0
- `version` INTEGER NOT NULL DEFAULT 1 (contador para cache-busting / ETag)
- `description` TEXT
- `created_at`, `updated_at` TEXT DEFAULT (datetime('now'))
- Índice: `idx_css_versions_active(is_active)`

Migración `migrations/0008_css_versions.sql` con seed idempotente (`INSERT OR IGNORE`): `global` (activo, por defecto, con el CSS actual de `static/css/main.css`), `dark`/`light`/`custom` inactivos.

## Contrato API

Público (sin auth):

- `GET /api/css/active` → `text/css`, `Cache-Control: public, max-age=31536000, immutable`, `ETag` (`css-{name}-v{version}`), `Last-Modified`; `304` con `If-None-Match`. Sin tema activo → CSS embebido de fallback.
- `GET /api/css/{name}` → `text/css` o `404 {"error":"Versión CSS no encontrada"}`.

Admin (protegido por `auth_middleware`):

- `GET /api/admin/css` → lista JSON (orden `is_active DESC, name`).
- `POST /api/admin/css` → 201; 409 si `name` existe.
- `PUT /api/admin/css/{name}` → 200 `{name, version}`; incrementa `version`.
- `POST /api/admin/css/{name}/activate` → 200 `{name, is_active:true}`.
- `DELETE /api/admin/css/{name}` → soft-deactivate; 200 `{message, name}`.

## Integración plantilla pública

`templates/base.html`: `<link rel="stylesheet" href="/api/css/active?v={version}">` (URL versionada para que `immutable` no impida ver los cambios).

## Tareas

- [x] Corregir `migrations/0008_css_versions.sql` (esquema + seed `INSERT OR IGNORE`) y normalizar la BD de dev.
- [x] TDD backend: tests de integración de los escenarios de `specs/2_api_css_endpoints.md`.
- [x] Implementar repositorio y handlers (público + admin).
- [x] Integrar `/api/css/active` en `templates/base.html` con versión en el contexto de render y fallback embebido.
- [x] Gates backend: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] UI admin `/admin/css-themes` (listar/crear/editar/activar/desactivar/preview) + entrada de navegación.
- [x] Gates frontend: `npx tsc --noEmit`, `npm run lint`, `npm run build`, `npx vitest run`.
- [x] Doc `docs/css-themes.md`.
- [x] Commit/PR a `development` (gitmoji) y archivar el change OpenSpec.

## Riesgos

- Cache `immutable` con URL fija impediría ver cambios → obligatorio versionar la URL.
- `static/css/main.css` se mantiene como fuente del fallback embebido; no se elimina.
