# Proposal: Redirects — contador hits + paginación SQL

## Why

Deuda registrada (issue #90, HANDOFF § Deudas / `docs/admin-api-ui.md` §7). Verificación previa 2026-12-22 revela un matiz importante: **`hits` no existe en ningún sitio** — no hay columna en la tabla `redirects` (migrations/0001_init.sql), no hay lógica de incremento, y `RedirectEntry` (src/content/redirect_repo.rs:12) no lo expone. El issue asumía que el contador ya existía; en realidad hay que construirlo de cero. Además:

- `GET /api/admin/redirects` pagina **en memoria**: `list_redirects` carga la tabla completa (`redirect_repo::list`) y rebanada con `items[start..end]` (src/api/redirects.rs:31-40). El repo no soporta limit/offset.
- La relajación de validación de `from_path`/`to_path` para redirecciones con `pattern` (placeholders `{...}` permitidos; el skeleton se valida con `is_safe_redirect_target`, src/content/redirect_repo.rs:85-135) es una **decisión deliberada no documentada**.

## What Changes

- Migración sqlx nueva: `redirects.hits INTEGER NOT NULL DEFAULT 0` (up/down, convención `<timestamp>_redirects_hits`).
- Incremento en resolución pública: cuando el middleware/handler sirve una redirección (exacta o de patrón), `hits += 1` vía `write_pool`. Las lecturas admin NO incrementan.
- `RedirectEntry`, SELECT base y funciones del repo exponen `hits` (solo lectura). `NewRedirectEntry` NO lo acepta; `update` no lo toca.
- Paginación SQL real en el repo: `list_paginated(pool, limit, offset) -> (items, total)` con `LIMIT/OFFSET` + `COUNT(*)`, imitando la convención de `list_posts` (que ya devuelve `(items, total)`). El handler mantiene la compat legacy (limit<=0 → 20, >100 → 100, offset<0 → 0) y la forma de respuesta `{items, total, limit, offset}` intacta.
- TS del panel: `hits: number` en la interfaz `Redirect` (admin-ui/src/types/redirects.ts) y columna hits de solo lectura en RedirectsList.
- Documentación: `docs/redirects-hits-pagination.md` incluye sección sobre la relajación deliberada de `from_path` con pattern.

## Impact

- Affected specs: `admin_api` (MODIFIED "Gestión de Redirecciones"), `redirects_middleware` (ADDED "Contaje de hits en resolución").
- Affected code: `migrations/` (nuevo par up/down), `src/content/redirect_repo.rs`, `src/api/redirects.rs`, `src/public/redirects.rs`, `admin-ui/src/types/redirects.ts`, `admin-ui/src/pages/Redirects.tsx`, `tests/`.
- Sin nuevos entornos, flags ni ficheros de configuración. Lecturas por `read_pool`; mutaciones solo por `write_pool`.

## Notas de traza

- Issue #90 (punto de entrada obligatorio, asignada al usuario). Plan: `plans/PLAN-032.md`.
- Rama: `feature/redirects-hits-pagination` (desde `development` @ 5236afe).
- Decisión de diseño — incremento de hits: UPDATE síncrono vía `write_pool` en cada resolución servida (determinista y testeable en TDD; write_pool tiene max 1 conexión y el UPDATE es por primary key, despreciable en un CMS monousuario). Alternativa rechazada: fire-and-forget con `tokio::spawn` (no determinista para tests). Si se midiera contención en el futuro, mover a batching es follow-up fuera de alcance.
- Decisión de diseño — paginación: el endpoint admin sigue sin filtrar por `series_id` (hoy el handler pasa `None`); `list_paginated` conserva ese comportamiento para no ampliar alcance.
