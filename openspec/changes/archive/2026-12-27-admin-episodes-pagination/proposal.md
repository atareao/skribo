# Proposal: Admin — episodios de serie paginados en backend con filtros y orden

**Issue:** #120 — https://github.com/atareao/skribo/issues/120
**Plan:** `plans/PLAN-043.md`

## Goal

La pestaña Episodios del detalle de serie carga todos los episodios de golpe
(`GET /api/admin/series/{id}/episodes` ignora `limit`/`offset` y devuelve
`total = items.len()`). Se pagina de verdad en backend, con filtros y orden,
y se elimina el bloque «Publicar episodios (acción inline)» del detalle.

## Scope

### 1. Paginación real en backend

- `episode_repo::list_by_series` — aplicar `LIMIT`/`OFFSET` y devolver
  `(Vec<Episode>, i64)` con COUNT real bajo los mismos filtros (precedente:
  `redirect_repo::list_paginated`, `series_repo::list` de #117).
- `api::episodes::list_episodes` — respuesta `{items, total, limit, offset}`
  con `total` real; normalización de `limit` (default 20, tope 100) y
  `offset` (>= 0), mismo patrón que `api::redirects`.

### 2. Filtros en backend

Query params de `GET /api/admin/series/{series_id}/episodes`:

- `season: i16` — filtra por temporada exacta.
- `number: i32` — filtra por número exacto.
- `status` — `draft|published|scheduled|archived` (ya existía; se mantiene).
- `q` — búsqueda parcial case-insensitive sobre `title`
  (`title LIKE '%' || ? || '%'` con `LOWER()` en ambos lados; SQLite LIKE ya
  es case-insensitive para ASCII — usar `LIKE` directamente, coherente con el
  FTS unicode61 del proyecto).

### 3. Orden en backend

- `sort` — uno de `season|number|status|title` (lista blanca; valor
  desconocido → default).
- `order` — `asc|desc` (valor desconocido → `desc`).
- **Con `sort` explícito**: se ordena por ese campo y, en empate,
  `number DESC` como desempate estable.
- **Sin `sort` explícito** (default): se conserva el orden original
  `sort_order ASC, season ASC, number ASC` — el drag-drop sigue funcionando
  y la paginación pública de la landing (`render_series_landing`, test
  `series_detail_paginates_20_per_page`) no cambia. El orden
  `season DESC, number DESC` del issue se aplica cuando el admin elige
  ordenar por temporada; ver «Decisiones de diseño» abajo.

**Decisión de diseño:** el reorder drag-drop del detalle de serie se
deshabilita cuando hay filtros/orden activo o la lista tiene más de una
página (mover entre páginas no es posible con dnd-kit). Sin filtros y en la
página 1 se conserva el reorder actual.

### 4. Publicar episodios (acción inline)

- Quitar el bloque `Collapse` «Publicar episodios (acción inline)» de
  `SeriesDetail.tsx` (duplica la acción de publicar).
- `SeasonEpisodeTable` gana acción **Publicar** por fila (prop opcional
  `onPublish` + `publishingId`), la activa `SeriesDetail`. La tabla global
  `EpisodesList` no cambia en esta feature (fuera de alcance de #120).

### 5. Frontend — pestaña Episodios de SeriesDetail

- Estado de página (`page`, `pageSize` default 10) con paginador antd
  (patrón `RedirectsList`), filtros (season, number, status, q) y orden
  (selector sort/order).
- `useEpisodes` / `listEpisodesBySeries` amplían sus params
  (`season`, `number`, `q`, `sort`, `order`).
- Clamp de página si queda vacía tras borrar/filtrar (patrón SeriesList).

## No incluye

- Cambios en `EpisodesList` (vista global de episodios) más allá de lo que
  obliguen los tipos compartidos.
- Cambios en el pipeline de publicación (máquina de estados, FTS, feeds).
- Borrar episodio por fila (hoy no existe en la tabla; fuera de alcance).

## Impact

### Contratos

**Backend (Rust):**
- `episode_repo::list_by_series(pool, series_id, filter) -> AppResult<(Vec<Episode>, i64)>`
  donde `filter` es un struct `EpisodeListFilter { status, season, number, q,
  sort, order, limit, offset }` (nuevo type en episode_repo o models).
- `api::episodes::ListEpisodesParams` añade `season`, `number`, `q`, `sort`,
  `order`.

**Frontend (TypeScript):**
- `listEpisodesBySeries(seriesId, params)` y `useEpisodes(seriesId, params)`
  aceptan `season`, `number`, `q`, `sort`, `order`.
- `SeasonEpisodeTable` props: `onPublish?: (id: number) => void`,
  `publishingId?: number`, `reorderDisabled` ya existe.

### Escenarios BDD

**Paginación:**
- Given 25 episodios en la serie
- When `GET /api/admin/series/1/episodes?limit=10&offset=0`
- Then `items.length === 10` y `total === 25`

**Filtro por temporada:**
- Given episodios en temporadas 1 y 2
- When `?season=2`
- Then solo episodios de temporada 2, `total` correcto

**Filtro por título:**
- Given episodios "Docker desde cero" y "Podcast semanal"
- When `?q=docker`
- Then solo "Docker desde cero" (case-insensitive: `?q=DOCKER` también)

**Orden default:**
- Given episodios de varias temporadas/números
- When sin params de orden
- Then se conserva el orden original (sort_order, season, number ASC)

**Orden explícito:**
- When `?sort=title&order=asc`
- Then items ordenados por título ascendente

**Vista:**
- Given el detalle de serie con >10 episodios
- Then la pestaña Episodios muestra paginador y cambio de página real
- And no existe el bloque «Publicar episodios (acción inline)»
- And cada fila tiene acción Publicar (deshabilitada si ya está publicado)

## Riesgos

- `list_by_series` tiene otros llamadores (reorder? sitemap? feeds?): verificar
  antes de cambiar la firma (rg).
- El orden default **se conserva** (`sort_order ASC, season ASC, number ASC`)
  para no romper la paginación pública ni el drag-drop; el orden nuevo
  (season DESC…) solo aplica con `sort=season` explícito.
- dnd-kit + paginación: el reorder solo tiene sentido sin filtros/página 1;
  deshabilitar el asa en esos casos.