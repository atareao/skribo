# PLAN-044 — Borrado suave de series + inbox reservado (issue #125)

Issue: #125 · Change openspec: `series-soft-delete` · Rama: `feature/series-soft-delete`

## Resumen

Follow-ups de #117:

1. `DELETE /api/admin/series/:id` pasa a **soft delete** (`status='archived'`):
   hoy es hard DELETE con cascade que destruía todos los episodios de la
   serie y dejaba sus URLs en 404 sin redirect. UI: «Borrar» → «Archivar».
2. `inbox` se añade a `is_reserved_slug` (`src/public/handlers.rs`): la spec
   `public_handlers` ya lo exige (ruta dedicada `POST /inbox` de
   ActivityPub); fix alineado a spec existente, sin delta.

## Criterios de aceptación

- [ ] DELETE archiva (200 `{"ok":true,"status":"archived"}`), idempotente,
      404 si no existe; episodios sobreviven.
- [ ] `archive()` en repo reemplaza a `delete()` (sin código muerto).
- [ ] Serie con slug `inbox` no se resuelve por el handler genérico.
- [ ] UI SeriesList/SeriesDetail: botón «Archivar» + Popconfirm; tests
      vitest actualizados.
- [ ] Gates completos en verde (clippy/fmt/test, tsc/eslint/vitest).

## Ficheros implicados

- `src/content/series_repo.rs`, `src/api/series.rs`, `src/public/handlers.rs`
- `admin-ui/src/hooks/useSeries.ts`, `admin-ui/src/api/series.ts`,
  `admin-ui/src/pages/SeriesList.tsx`, `admin-ui/src/pages/SeriesDetail.tsx`
  (+ sus tests)
- `tests/series_repo.rs`, `tests/admin_api.rs`, test de reserved slugs

## Riesgos

- Tests vitest existentes asieren el botón «Borrar» → actualizar en RED.
- Ampliar `is_reserved_slug` es aditivo: no rompe tests existentes.