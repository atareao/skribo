# Tasks: series-soft-delete (issue #125)

## Phase 0 — Baseline

- [ ] `cargo test series` y `cargo test reserved` (o el fichero de reserved
      slugs que exista en `tests/`) → registrar estado verde previo.
- [ ] `npx vitest run src/pages/SeriesList.test.tsx src/pages/SeriesDetail.test.tsx`
      → verde previo salvo fallos conocidos.

## Phase 1 — RED

- [ ] `tests/series_repo.rs`: test `series_repo_archive` — archive cambia
      `status` a archived, conserva la fila y los episodios; segunda llamada
      es idempotente. (Falla: `archive` no existe → error de compilación
      cuenta como RED).
- [ ] `tests/admin_api.rs`: `admin_api_series_delete_archives` — crear serie
      con 2 episodios, `DELETE` → 200 `{"ok":true,"status":"archived"}`;
      GET detalle → 200 con `status:"archived"`; GET episodios → 2 items;
      DELETE repetido → 200; DELETE id inexistente → 404.
- [ ] Test reserved slug: serie con slug `inbox` no se resuelve por el
      handler genérico (extender el fichero donde vivan
      `reserved_paths_are_not_captured_by_generic_series_route` o afines).
- [ ] Ejecutar → FALLAN (RED).

## Phase 2 — GREEN

- [ ] `src/content/series_repo.rs`: `archive(pool, id) -> AppResult<Series>`;
      eliminar `delete()`.
- [ ] `src/api/series.rs`: `delete_series` llama a `archive`, responde
      `{"ok":true,"status":"archived"}`; 404 si no existe.
- [ ] `src/public/handlers.rs`: añadir `"inbox"` a `is_reserved_slug`.
- [ ] `cargo test` del fichero afectado → verde.

## Phase 3 — Frontend

- [ ] `admin-ui/src/hooks/useSeries.ts`: `useDeleteSeries` →
      `useArchiveSeries` (mismo endpoint DELETE; mensaje «Serie archivada»).
- [ ] `admin-ui/src/pages/SeriesList.tsx`: botón «Archivar» + Popconfirm
      («¿Archivar esta serie? Podrás restaurarla cambiándole el estado.»);
      fila archivada no muestra el botón (o muestra estado Archivada).
- [ ] `admin-ui/src/pages/SeriesDetail.tsx`: acción «Archivar» + Popconfirm;
      tras archivar navega a `/admin/series`.
- [ ] Actualizar `SeriesList.test.tsx` / `SeriesDetail.test.tsx`: nombre del
      botón, Popconfirm, llamada DELETE y toast/navegación.
- [ ] `npx vitest run` de esos ficheros → verde.

## Phase 4 — REFACTOR + verificación

- [ ] `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
      `cargo fmt --check`, `cargo test` completo.
- [ ] `npx tsc --noEmit`, `npx eslint src/`, `npx vitest run` completo
      (2 fallos preexistentes SettingsForm aceptados).
- [ ] `openspec validate series-soft-delete`.

## Phase 5 — Cierre

- [ ] Commits gitmoji en `feature/series-soft-delete`, PR a `development`
      con `Closes #125`.
- [ ] Tras merge: cerrar #125, archivar change, `PLAN-044-ARCHIVED.md`,
      `docs/series-soft-delete.md`, actualizar `HANDOFF.md`.