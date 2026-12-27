# Tasks: Admin — episodios de serie paginados (#120)

## Fase 0 — Baseline

- [ ] `cargo test episode` y `npx vitest run` (ficheros tocados) en verde.

## Fase 1 — RED

### Backend

- [ ] `tests/episode_repo.rs`: test de paginación/filtros/orden de
      `list_by_series` (nueva firma con filter): limit/offset + total real,
      season, number, status, q (case-insensitive), sort/order, default
      conserva el orden original (sort_order/season/number ASC).
- [ ] `tests/admin_api.rs`: extender bloque episodes — `list_by_series` con
      `?limit=10&offset=0` y >10 episodios: `items.len()==10`, `total==N`;
      caso `?season=`, `?q=`, `?sort=title&order=asc`; caso sort inválido →
      default sin error.
- [ ] Ejecutar → FALLAN (RED).

### Frontend

- [ ] `SeriesDetail.test.tsx`: la pestaña Episodios pide
      `?limit=10&offset=0` y renderiza paginador con total; cambiar página
      pide nuevo offset; filtros (season/q) recargan con params; no existe el
      bloque «Publicar episodios (acción inline)»; fila con botón Publicar
      (deshabilitado si publicado) que llama a POST publish.
- [ ] Ejecutar `npx vitest run src/pages/SeriesDetail.test.tsx` → FALLAN (RED).

## Fase 2 — GREEN

### Backend

- [ ] `src/content/episode_repo.rs`: struct `EpisodeListFilter` +
      `list_by_series(pool, series_id, filter) -> (Vec<Episode>, i64)` con
      COUNT + LIMIT/OFFSET + ORDER dinámico (whitelist sort, default season
      DESC, number DESC; sort_order ASC como desempate cuando no hay sort
      explícito).
- [ ] `src/api/episodes.rs`: `ListEpisodesParams` + season/number/q/sort/
      order; `list_episodes` con total real y normalización de limit/offset.
- [ ] Adaptar otros llamadores de `list_by_series` (rg) y re-exports.
- [ ] `cargo test episode` + suite completa → GREEN.

### Frontend

- [ ] `api/episodes.ts` + `hooks/useEpisodes.ts`: params season/number/q/
      sort/order.
- [ ] `SeriesDetail.tsx`: estado page/pageSize + filtros + orden; paginador
      (patrón RedirectsList); quitar Collapse «Publicar episodios (acción
      inline)»; pasar `onPublish`/`publishingId` a la tabla; reorder
      deshabilitado con filtros/orden/página >1.
- [ ] `SeasonEpisodeTable.tsx`: acción Publicar por fila (props opcionales).
- [ ] `npx tsc --noEmit` + `npx vitest run` → GREEN.

## Fase 3 — REFACTOR

- [ ] `cargo clippy --all-targets -- -D warnings` + `cargo fmt --check`.
- [ ] `npx eslint src/` limpio.
- [ ] Suite completa verde (backend + frontend).

## Fase 4 — CONSOLIDATE & ARCHIVE

- [ ] Marcar tasks; `openspec archive admin-episodes-pagination`.
- [ ] `plans/PLAN-043.md` → `PLAN-043-ARCHIVED.md`; `docs/admin-episodes-pagination.md`.
- [ ] PR a `development` con `Closes #120`; commits gitmoji.