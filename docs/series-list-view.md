# Vista de series: filtro por título y stats de episodios

PR: #135 (merge `2a9fa8c`) · Change openspec: `openspec/changes/archive/2026-12-28-series-list-view` · Plan: `plans/PLAN-045-ARCHIVED.md`

Sin issue asociado (queda por asignar).

## Qué es

Cambios en la vista de series del admin (`/admin` → Series):

1. **Filtro por título**: caja de búsqueda (`q`) alineada con los combos de
   tipo/estado. Filtra `title LIKE '%q%'` (parcial, case-insensitive para
   ASCII) y se combina (AND) con `type`/`status`.
2. **Botón «Nueva serie» alineado**: sale del `PageHeader` y pasa a la misma
   fila de filtros.
3. **Columnas de stats**: la tabla muestra «Episodios» (recuento total) y
   «Último episodio» (fecha del episodio más reciente).
4. **Sin descripción**: se retira «Gestiona las series de contenido
   (artículos, podcast, vídeo).».

## Ficheros implicados

Backend:
- `src/content/series_repo.rs` — `list()` gana el parámetro `q` (4.º, tras
  `status`, antes de `limit`) + `title LIKE ?`; el SELECT proyecta dos
  subconsultas correlacionadas: `episodes_count` (COUNT) y `last_episode_at`
  (`MAX(COALESCE(published_at, created_at))`). `map_series_row` los puebla
  con `try_get(...).ok()` (degrada a `None` si la columna no existe).
- `src/models/series.rs` — `Series` gana `episodes_count: Option<i64>` y
  `last_episode_at: Option<String>`, ambos con
  `#[serde(skip_serializing_if = "Option::is_none", default)]`.
- `src/api/series.rs` — `ListParams.q`; `list_series` lo pasa al repo;
  `reorder_series` actualiza la llamada a `list`.
- `src/public/sitemap.rs`, `src/json_ld.rs`, `src/public/seo.rs` —
  adaptaciones a la nueva firma de `list` / a los campos nuevos.

Frontend:
- `admin-ui/src/types/content.ts` — `Series` gana `episodes_count?` y
  `last_episode_at?`.
- `admin-ui/src/api/series.ts`, `admin-ui/src/hooks/useSeries.ts` —
  `listSeries`/`useSeries` aceptan `q` (se omite si viene vacío).
- `admin-ui/src/pages/SeriesList.tsx` — `Input.Search` «Filtrar por título»
  (no controlada, dispara con Enter/botón) + botón «Nueva serie» en la fila
  de filtros; columnas «Episodios» y «Último episodio» (helper
  `formatEpisodeDate`, es-ES `dd/mm/aaaa`, `—` si vacío); fuera la
  descripción del `PageHeader`.

Tests:
- `tests/admin_api.rs` (`admin_api_series_list_title_filter`,
  `admin_api_series_list_episode_stats`), `tests/series_repo.rs` (call sites
  de `list_series` con la nueva firma) y los vitest de
  `SeriesList.test.tsx` (descripción ausente, `q=` en la URL, columnas).

## Cómo funciona

- **`q`**: substringo del título. `series_repo::list` lo recorta y, si no
  está vacío, añade `title LIKE ?` con `%q%`. SQLite es case-insensitive
  para ASCII, así que `q=ALPHA` matchea «Alpha» y «Alpha Beta». Ausente o en
  blanco → sin filtro de título. Se combina (AND) con `type`/`status`.
- **Agregados solo en el listado**: el `SELECT` de `list` proyecta
  `episodes_count` y `last_episode_at` vía subconsultas correlacionadas
  sobre `episodes`. El detalle `GET /api/admin/series/:id` NO los incluye:
  `map_series_row` usa `try_get(...).ok().flatten()`, que degrada a `None`
  cuando la columna no existe en el SELECT, y `skip_serializing_if` los omite
  al serializar — así el detalle no los devuelve sin tocar otras queries.
- **`last_episode_at`**: `MAX(COALESCE(published_at, created_at))` — usa la
  fecha de publicación si existe, si no la de creación. `null` si la serie no
  tiene episodios.
- **Búsqueda frontend**: `Input.Search` no controlada (mismo patrón que el
  buscador de episodios de `SeriesDetail`); `onSearch` dispara con
  Enter/botón (no por tecla) y fija `q` en el hook → react-query refetchea
  con la nueva query key.

## Decisiones

- **`episodes_count` = total** de episodios (todos los estados), no solo
  publicados.
- **Campos agregados solo en el listado**: `Option` + `skip_serializing_if`
  sobre el struct `Series` en lugar de un struct `SeriesListItem` con
  `#[serde(flatten)]` (más invasivo: habría que cambiar la firma de `list` y
  sus tres llamantes).
- **`q` como 4.º parámetro de `list()`** (tras `status`, antes de `limit`):
  obligó a actualizar los 3 llamantes en `src/` y los call sites de
  `tests/series_repo.rs` (desplazamiento posicional de argumentos).
- **Búsqueda no controlada con `onSearch`**: evita una petición por tecla y
  es consistente con el buscador de episodios de `SeriesDetail`.
- **Sin test frágil de «alineación»** en jsdom (los wrappers internos de
  AntD `.ant-select` / `.ant-input-search` lo hacen poco fiable); la
  alineación se logra por el flex row y los tests se centran en
  comportamiento (descripción ausente, `q=` en la URL, columnas).

## Follow-ups

- Issue asociado (queda por asignar).
- (Opcional) si el listado crece mucho, valorar filtro combinado +
  paginación ya existente sobre `q`.