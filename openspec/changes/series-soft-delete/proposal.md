# Proposal: series-soft-delete

Issue: #125 · Follow-ups de #117 (PR #123) · Plan: `plans/PLAN-044.md`

## Goal

Dos cambios pequeños del mismo área (series):

1. **Borrado suave de series (Opción A)**: `DELETE /api/admin/series/:id`
   pasa de hard DELETE (con `ON DELETE CASCADE` que destruía todos los
   episodios de la serie y sus URLs a 404 sin redirect) a marcar la serie
   `status='archived'`. La UI cambia «Borrar» → «Archivar» con Popconfirm.
2. **`inbox` en `is_reserved_slug`**: la spec `public_handlers` ya exige
   `inbox` en la lista de slugs reservados (existe `POST /inbox` de
   ActivityPub), pero el código no lo filtra. Fix alineado a la spec
   existente — **sin delta de spec** para ese punto.

## Scope

### Backend

- `src/content/series_repo.rs`: nueva función `archive(pool, id) -> AppResult<Series>`
  (`UPDATE series SET status='archived', updated_at=...`); se elimina
  `delete()` (hard DELETE) para que no quede código muerto ni camino
  accidental destructivo.
- `src/api/series.rs`: `delete_series` (mismo endpoint/ruta
  `DELETE /api/admin/series/:id`) llama a `archive` y responde
  `{"ok":true,"status":"archived"}`. Idempotente: archivar ya archivada →
  200. Serie inexistente → 404 (comprobación de existencia ya existe en el
  repo).
- `src/public/handlers.rs`: añadir `"inbox"` al `matches!` de
  `is_reserved_slug`.

### Frontend (admin-ui)

- `api/series.ts` / `hooks/useSeries.ts`: `useDeleteSeries` →
  `useArchiveSeries` (mismo endpoint; el mensaje/toast pasa a
  «Serie archivada»).
- `SeriesList.tsx` y `SeriesDetail.tsx`: botón «Borrar» → **«Archivar»** con
  Popconfirm («¿Archivar esta serie? Podrás restaurarla cambiándole el
  estado desde el filtro.»). En SeriesDetail, tras archivar se navega a
  `/admin/series` (comportamiento actual).

### Tests

- `tests/series_repo.rs`: `archive` cambia status y conserva episodios;
  archivar dos veces es idempotente.
- `tests/admin_api.rs`: `DELETE /api/admin/series/:id` devuelve 200 con
  `status:"archived"`, la fila sigue existiendo (GET detalle → 200) y sus
  episodios sobreviven; 404 si no existe.
- `tests/public_*` (donde vivan los tests de reserved slugs): una serie con
  slug `inbox` NO se resuelve por el handler genérico.
- `admin-ui`: SeriesList/SeriesDetail tests actualizados a «Archivar».

## Non-goals

- Purga dura (borrado definitivo) — follow-up futuro con redirects 301
  automáticos si se quisiera.
- Redirects automáticos al archivar (las URLs pasan a 404 controlado, que
  ya es el comportamiento para series no publicadas).
- Restauración desde la UI más allá del filtro de estado (PUT ya permite
  cambiar status).
- La vista global EpisodesList (#120 follow-up) y demás pendientes.

## Decisiones de diseño

- **Mismo endpoint DELETE, semántica nueva**: evitar una ruta nueva y
  mantener el contrato HTTP REST (DELETE idempotente en la práctica:
  archivar dos veces → 200). Alternativa descartada: PATCH
  `/api/admin/series/:id/status` — más RESTful pero doble superficie.
- **`archive` reemplaza a `delete` en el repo**: clippy con `-D warnings`
  penaliza código muerto; mantener el hard DELETE invites a su uso.
- **Episodios huérfanos no**: con soft delete no aparecen; los episodios
  con `series_id IS NULL` (migration 20261224) son otro feature (#113).

## Riesgos

- Tests existentes que asieran hard DELETE (SeriesList/SeriesDetail
  vitest + posibles tests admin_api) → actualizar en RED.
- `is_reserved_slug`: añadir `inbox` no rompe tests existentes
  (`reserved_paths_are_not_captured_by_generic_series_route` etc.) porque
  solo amplía la lista.

## BDD scenarios (resumen)

Backend:
- Given una serie publicada con 3 episodios, When `DELETE /api/admin/series/:id`,
  Then 200 `{"ok":true,"status":"archived"}`; la serie sigue en GET detalle
  con `status:"archived"`; los 3 episodios siguen listados.
- Given una serie ya archivada, When DELETE de nuevo, Then 200 (idempotente).
- Given slug `inbox` tomado por una serie, When `GET /inbox/`, Then no se
  resuelve por el handler genérico de serie.

UI:
- Given SeriesList con una serie, Then el botón de la fila es «Archivar»
  con Popconfirm; al confirmar se llama a DELETE y la fila pasa a estado
  Archivada tras refrescar.
- Given SeriesDetail, Then acción «Archivar» con Popconfirm; al confirmar
  navega a `/admin/series`.