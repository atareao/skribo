# Tasks: series-list-view (PLAN-045)

## Phase 0 — Baseline

- [ ] `cargo test series` → verde previo registrado.
- [ ] `npx vitest run src/pages/SeriesList.test.tsx` → verde previo (los fallos
      conocidos de `SettingsForm.test.tsx` son ajenos).

## Phase 1 — RED (backend)

- [ ] `tests/`: `GET /api/admin/series?q=…` filtra por título (parcial,
      case-insensitive) y combina con `type`/`status`. FALLA: `q` no existe.
- [ ] `tests/`: el listado devuelve `episodes_count` y `last_episode_at` por
      item (serie con 3 episodios → `3` y la fecha del más reciente; serie sin
      episodios → `0` y `null`). FALLA: los campos no existen.
- [ ] Ejecutar → FALLAN (RED).

## Phase 2 — GREEN (backend)

- [ ] `series_repo::list`: parámetro `q` + subconsultas
      `episodes_count`/`last_episode_at`.
- [ ] `ListParams.q` + `list_series` (trim; vacío → `None`).
- [ ] Proyección/modelo expone los nuevos campos.
- [ ] `cargo test series` → verde.

## Phase 3 — RED/GREEN (frontend)

- [ ] `SeriesList.test.tsx`: asserts de sin-descripción, botón «Nueva serie» en
      la fila de filtros, input de título y columnas «Episodios»/«Último
      episodio». FALLA.
- [ ] `types/content.ts`, `api/series.ts`, `hooks/useSeries.ts`: `q`,
      `episodes_count`, `last_episode_at`.
- [ ] `SeriesList.tsx`: `PageHeader` solo título; fila de filtros con input +
      combos + botón; columna «Último episodio».
- [ ] `npx vitest run src/pages/SeriesList.test.tsx` → verde.

## Phase 4 — Verificación + REFACTOR

- [ ] `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check`.
- [ ] `cargo test` (suite completa Rust).
- [ ] Borrar `admin-ui/node_modules/.tmp/*.tsbuildinfo`; `tsc -b`;
      `npx eslint src/`; `npx vitest run`; `npm run build`.
- [ ] `openspec validate series-list-view`.
- [ ] Commit gitmoji en rama `feature/series-list-view`; PR a `development`.