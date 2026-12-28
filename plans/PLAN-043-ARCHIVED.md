# PLAN-043 — Admin: episodios de serie paginados en backend con filtros y orden

**Issue:** #120 — https://github.com/atareao/skribo/issues/120
**Change openspec:** `openspec/changes/admin-episodes-pagination/`
**Rama:** `feature/admin-episodes-pagination`
**Base:** `development`

## Resumen

La pestaña Episodios del detalle de serie carga todos los episodios de golpe.
Se pagina de verdad en backend, con filtros y orden, y se sustituye el bloque
«Publicar episodios (acción inline)» por una acción Publicar por fila.

1. **Paginación backend**: `episode_repo::list_by_series` con LIMIT/OFFSET +
   COUNT real; handler con `total` real y normalización de params.
2. **Filtros backend**: `season`, `number`, `status`, `q` (título, case-insensitive).
3. **Orden backend**: `sort` (season|number|status|title) + `order` (asc|desc);
   sin sort explícito se conserva el orden original (`sort_order ASC,
   season ASC, number ASC`) para no romper landing ni drag-drop.
4. **Frontend**: paginador + filtros + orden en la pestaña Episodios de
   SeriesDetail (patrón RedirectsList/SeriesList); quitar Collapse de
   publicación inline; botón Publicar por fila en SeasonEpisodeTable; reorder
   deshabilitado con filtros/orden/página >1.

## Tareas

Ver `openspec/changes/admin-episodes-pagination/tasks.md`.

## Criterios de aceptación

- [ ] El endpoint pagina en backend con limit/offset y total correcto con filtros.
- [ ] Filtros por temporada, número, estado y título operativos.
- [ ] Orden por temporada, número, estado y título; default descendente.
- [ ] La vista mantiene la UX de paginación de Series.
- [ ] El bloque «Publicar episodios (acción inline)» ya no aparece.
- [ ] clippy/fmt/test/tsc/eslint/vitest verdes (salvo 2 fallos preexistentes
      SettingsForm.test.tsx).

## Ficheros implicados (estimación)

**Backend:**
- `src/content/episode_repo.rs` (EpisodeListFilter + list_by_series nueva firma)
- `src/api/episodes.rs` (ListEpisodesParams + list_episodes)
- `tests/episode_repo.rs`, `tests/admin_api.rs`

**Frontend:**
- `admin-ui/src/api/episodes.ts`, `admin-ui/src/hooks/useEpisodes.ts`
- `admin-ui/src/pages/SeriesDetail.tsx` (paginador, filtros, orden, quitar Collapse, onPublish)
- `admin-ui/src/components/SeasonEpisodeTable.tsx` (acción Publicar por fila)
- `admin-ui/src/pages/SeriesDetail.test.tsx`

## Riesgos

- Cambiar la firma de `list_by_series` afecta a otros llamadores (verificar con rg).
- El orden default cambia (asc → desc): actualizar expectations de tests existentes.
- dnd-kit no puede reordenar entre páginas: deshabilitar asa con filtros/página >1.