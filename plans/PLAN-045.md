# PLAN-045 — Vista de series: filtro por título + datos de episodios

Change openspec: `series-list-view` · Rama: `feature/series-list-view` · Issue: por asignar

## Resumen

Mejoras de la vista de series del admin (`/admin/series`, `SeriesList`):

1. Quitar la descripción del encabezado («Gestiona las series de contenido
   (artículos, podcast, vídeo).»).
2. Filtro por título (caja de texto, param `q`) **alineado con los combos** de
   tipo/estado. El backend nunca implementó la «búsqueda» que ya preveía la
   spec `admin_ui`.
3. Botón «Nueva serie» trasladado del `extra` del encabezado a la fila de
   filtros (alineado con los combos).
4. La tabla muestra el **número de episodios** (`episodes_count`) y la **fecha
   del último episodio** (`last_episode_at`) de cada serie. Hoy la columna
   «Episodios» existe pero siempre muestra «—» porque el backend no lo devuelve.

## Decisiones de diseño (confirmadas por el usuario)

- `episodes_count` = **total** de episodios de la serie (todos los estados).
- `last_episode_at` = `MAX(COALESCE(published_at, created_at))` sobre los
  episodios de la serie; `null` si no tiene ninguno.
- Filtro título = query param `q`, `title LIKE '%q%'` (case-insensitive ASCII),
  sumable (AND) a `type`/`status`; `q` vacío/ausente se ignora.

## Criterios de aceptación

- [ ] `GET /api/admin/series?q=…` filtra por título (parcial,
      case-insensitive) y combina con `type`/`status`; `q` vacío = sin filtro.
- [ ] El listado devuelve `episodes_count` y `last_episode_at` por item
      (`0`/`null` en series sin episodios). El detalle `GET /:id` NO los incluye.
- [ ] Los 3 llamadores de `series_repo::list` (sitemap, list, reorder) siguen
      compilando y con el mismo comportamiento.
- [ ] `SeriesList`: encabezado sin descripción; input de título + combos +
      botón «Nueva serie» en la misma fila; columnas «Episodios» (dato real) y
      «Último episodio» (fecha es-ES dd/mm/aaaa, «—» si null).
- [ ] Gates completos en verde (clippy/fmt/`cargo test`, `tsc -b`/eslint/
      `vitest`/`npm run build`).

## Ficheros implicados

- Backend: `src/content/series_repo.rs` (`list` + `q` + stats),
  `src/api/series.rs` (`ListParams.q`), `src/models/series.rs` (campos
  agregados), `src/public/sitemap.rs` (llamador).
- Frontend: `admin-ui/src/pages/SeriesList.tsx` (+ test),
  `admin-ui/src/types/content.ts`, `admin-ui/src/api/series.ts`,
  `admin-ui/src/hooks/useSeries.ts`.
- Tests: `tests/series_repo.rs`, `tests/admin_api.rs`,
  `admin-ui/src/pages/SeriesList.test.tsx`.

## Riesgos

- Cambiar la firma de `series_repo::list` toca 3 llamadores → actualizarlos
  todos (pasan `q = None` salvo el admin).
- Los campos agregados no deben colarse en el detalle `GET /:id` (usar
  `Option` + `skip_serializing_if` o proyección específica del listado).
- Las subconsultas correlacionadas por fila penalizan listados grandes; el
  volumen es bajo (paginado) y existe `idx_episodes_series_status_pub`.
- `SeriesList.test.tsx` asiere el botón «Nueva serie» en el encabezado →
  actualizar en RED.