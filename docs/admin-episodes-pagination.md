# Episodes paginados en backend — #120

Issue: #120 · PR: #124 (merge `be7764c`) · Change openspec: `openspec/changes/archive/2026-12-27-admin-episodes-pagination` · Plan: `plans/PLAN-043-ARCHIVED.md`

## Qué es

La pestaña Episodios del detalle de serie (`/admin/series/:id`) pasa de
cargar todos los episodios de golpe (límite 200, `total` falseado a
`items.len()`) a paginarse contra el backend con filtros y orden, y el
bloque «Publicar episodios (acción inline)» se sustituye por una acción
Publicar por fila.

## Ficheros implicados

Backend:
- `src/content/episode_repo.rs` — `EpisodeListFilter` nuevo; `list_by_series(pool, series_id, filter) -> AppResult<(Vec<Episode>, i64)>` con `COUNT(*)` real, `LIMIT`/`OFFSET` y `ORDER BY` dinámico con whitelist.
- `src/api/episodes.rs` — `ListEpisodesParams` extendido (`season`, `number`, `q`, `sort`, `order`); `limit` normalizado (default 20, máx 100), `offset >= 0`; respuesta `{items, total, limit, offset}` con total real.
- Call sites migrados a la nueva firma: `src/public/handlers.rs` (landing de serie), `src/public/sitemap.rs` (episodios de serie + feed podcast), `src/mcp.rs` (tool `list_episodes`).

Frontend:
- `admin-ui/src/api/episodes.ts` — `ListEpisodesParams` exportado; params construidos en la query string.
- `admin-ui/src/hooks/useEpisodes.ts` — `useEpisodes(seriesId, params)`.
- `admin-ui/src/pages/SeriesDetail.tsx` — paginador (`Pagination`, 10/página), filtros (temporada, estado, búsqueda por título), selector de orden/dirección; bloque de publicación inline eliminado; reorder deshabilitado con filtros o fuera de página 1; efecto para retroceder de página cuando queda vacía.
- `admin-ui/src/components/SeasonEpisodeTable.tsx` — props opcionales `onPublish`/`publishingId`; botón Publicar por fila (oculto si `status === 'published'`).

Tests:
- `tests/episode_repo.rs`, `tests/admin_api.rs`, `admin-ui/src/pages/SeriesDetail.test.tsx`.

## Cómo funciona

- **Filtros**: `season` (i16), `number` (i32), `status`, `q` (título, `LIKE` case-insensitive). El `COUNT` aplica los mismos filtros, así que `total` es real en cada página.
- **Orden**: `sort` aceptado con whitelist `season|number|status|title`; `order` `asc` (cualquier otro valor → DESC). Valor inválido de `sort`/`order` → fallback silencioso al default (HTTP 200), consistente con la tolerancia del resto de la API.
- **Orden por defecto**: se conserva el original `sort_order ASC, season ASC, number ASC`. Esto fue una corrección de diseño sobre la propuesta inicial (que decía `season DESC, number DESC`): ese default rompía `series_detail_paginates_20_per_page`, porque la landing pública pagina 20 episodios por página y espera el orden editorial ascendente. Con el default conservado, drag-drop y paginación pública siguen intactos y `season DESC` se consigue con `?sort=season&order=desc`.
- **Reorder drag-drop**: solo tiene sentido sin filtros y en página 1 (dnd-kit no puede mover entre páginas); el asa se deshabilita en cualquier otro caso.
- **Publicar por fila**: `POST /api/admin/episodes/:id/publish` desde la fila; el botón desaparece cuando el episodio ya está publicado.

## Decisiones

- Default de orden conservado (ver arriba) en lugar del season DESC del issue: la identidad editorial `ep-01…ep-N` es un invariante de la zona pública.
- `limit` topado a 100 para acotar consultas; la UI usa 10.
- Búsqueda `q` simple con `LIKE` (sin FTS): el listado de episodios de una serie acota poco el universo y evita mantener otro índice.

## Follow-ups

- La vista global `EpisodesList` (fuera del alcance de #120) sigue sin paginación de servidor.
- No se añadió acción de borrar por fila en `SeasonEpisodeTable` (el borrado sigue en el editor).