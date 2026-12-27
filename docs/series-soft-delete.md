# Borrado suave de series + slug reservado inbox — #125

Issue: #125 · PR: #126 (merge `62eaab3`) · Change openspec: `openspec/changes/archive/2026-12-27-series-soft-delete` · Plan: `plans/PLAN-044-ARCHIVED.md`

Follow-ups de #117 (ver `docs/admin-series-posts-fix.md`).

## Qué es

1. **Borrado suave de series**: `DELETE /api/admin/series/:id` pasa de hard
   DELETE a marcar la serie `status='archived'`. La UI cambia «Borrar» por
   «Archivar» con Popconfirm.
2. **`inbox` en `is_reserved_slug`**: la spec `public_handlers` ya exigía
   `inbox` en la lista de slugs reservados (existe la ruta dedicada
   `POST /inbox` de ActivityPub), pero el código no lo filtraba.

## Ficheros implicados

Backend:
- `src/content/series_repo.rs` — `archive(pool, id) -> AppResult<Series>`
  (`UPDATE series SET status='archived', updated_at=...`); `delete()`
  eliminada.
- `src/content/mod.rs`, `src/content/repos.rs` — re-export
  `archive as archive_series` en lugar de `delete as delete_series`.
- `src/api/series.rs` — `delete_series` (misma ruta `DELETE`) llama a
  `archive` y responde `{"ok":true,"status":"archived"}`.
- `src/public/handlers.rs` — `"inbox"` añadido al `matches!` de
  `is_reserved_slug`.

Frontend:
- `admin-ui/src/hooks/useSeries.ts` — `useDeleteSeries` → `useArchiveSeries`
  (mismo endpoint).
- `admin-ui/src/pages/SeriesList.tsx`, `admin-ui/src/pages/SeriesDetail.tsx` —
  botón «Archivar» con Popconfirm («¿Archivar esta serie? Podrás
  restaurarla cambiándole el estado desde el filtro.»); sin `danger`.

Tests:
- `tests/series_repo.rs` (`series_repo_archive`), `tests/admin_api.rs`
  (`admin_api_series_delete_archives`), `tests/public_series_episode.rs`
  (`reserved_slug_inbox_is_not_resolved_as_series`) y los vitest de
  SeriesList/SeriesDetail.

## Cómo funciona

- **Soft delete**: el endpoint conserva la ruta y el verbo `DELETE`, pero la
  semántica es archivar. Idempotente (archivar dos veces → 200); 404 si la
  serie no existe (`AppError::NotFound` → «Recurso no encontrado: …»).
- **Episodios**: sobreviven. Antes el `ON DELETE CASCADE` de
  `episodes.series_id` destruía todos los episodios de la serie (la serie
  importada `podcast` tiene 861) y sus URLs pasaban a 404 sin redirect.
- **Público**: una serie archivada no está `published`, así que su landing
  devuelve 404 (comportamiento ya existente) y queda fuera de sitemap y
  feeds, que filtran por `published`.
- **Restauración**: basta con editar el estado desde el detalle de la serie
  (`PUT /api/admin/series/:id`); no hay UI específica de "restaurar".
- **`inbox`**: `GET /inbox/` devuelve **405** porque la ruta dedicada
  `POST /inbox` intercepta el path antes del handler genérico; el test
  comprueba que nunca es 200 con contenido de la serie.

## Decisiones

- **Mismo endpoint `DELETE`, semántica nueva**: evita duplicar superficie
  con un `PATCH /status`; en la práctica `DELETE` queda idempotente.
- **`archive` reemplaza a `delete` en el repo**: `clippy -D warnings`
  penaliza código muerto y mantener el hard DELETE invitaba a usarlo.
- **Sin purga dura ni redirects automáticos** en este change (ver
  follow-ups).

## Follow-ups

- Purga definitiva de series (borrado real) con redirects 301 automáticos,
  si se llegara a necesitar.
- Acción «Restaurar» explícita en la UI para series archivadas.
- `docs/admin-episodes-pagination.md`: paginación de servidor en la vista
  global EpisodesList y acción de borrar por fila (pendientes de #120).