# PLAN-034 — Limpieza de lint + fix de flakiness de vitest en admin-ui

- **Issue:** #97 — https://github.com/atareao/skribo/issues/97
- **OpenSpec change:** `openspec/changes/admin-ui-lint-cleanup/` (pure refactor, `skip_specs: true`)
- **Rama:** `feature/admin-ui-lint-cleanup` (desde `development`)
- **Fecha:** 2026-12-22

## Objetivo

Dejar `admin-ui/src` sin errores ni warnings de ESLint **y** `npx vitest run` verde (exit 0, sin "Errors"), sin cambios de comportamiento observable.

## Alcance

1. Error `@typescript-eslint/no-unused-vars` en `admin-ui/src/api/comments.test.ts` (mock `fetch`).
2. 6 warnings `react-hooks/exhaustive-deps`: `EpisodesList.tsx`, `SeriesDetail.tsx`, `SeriesList.tsx`.
3. **Flakiness de teardown**: Uncaught `window is not defined` bajo paralelismo en `npx vitest run` (preexistente). Fix por drenaje del scheduler de React en `vitest.setup.ts`.

## Fuera de alcance

- Cambios funcionales.
- Config de vitest (retries, `fileParallelism`, testTimeout, workers) y mocks que enmascaren: veto #91.

## Tareas (TDD / Red-Green-Refactor)

- [x] 1. Baseline: `npx eslint src`, `npx tsc -b`, `npx vitest run`.
- [x] 2. Fix lint mock `fetchMock` (`vi.fn<typeof fetch>`, sin `_args`; evita TS2493).
- [x] 3. Fix warnings `EpisodesList.tsx` (useMemo).
- [x] 4. Fix warnings `SeriesDetail.tsx` (useMemo).
- [x] 5. Fix warnings `SeriesList.tsx` (variable estable + deps).
- [x] 6. Diagnóstico flakiness: solo bajo paralelismo; preexistente.
- [x] 7. Fix por causa raíz: drenar scheduler de React + rAF en `afterEach` de `vitest.setup.ts`.
- [x] 8. Verificación: `npx eslint src` (0/0) + `npx tsc -b` OK + 5× `npx vitest run` exit 0/0 errores.
- [x] 9. Docs: `docs/admin-ui-lint-cleanup.md`.
- [x] 10. Gitflow: `feature/admin-ui-lint-cleanup` → commits gitmoji → PR a `development`.

## Criterios de aceptación

- `cd admin-ui && npx eslint src` → 0 errores, 0 warnings.
- `cd admin-ui && npx tsc -b` → OK.
- `cd admin-ui && npx vitest run` → exit 0 y 0 "Errors" en 5 ejecuciones seguidas, sin retries ni cambios de config.
- Sin `eslint-disable` sin justificación.

## Notas

- Tests admin-ui: usar `npx tsc -b` (NUNCA `--noEmit`; tsconfig raíz es solution file con `files: []`).
- Al delegar en frontend-dev: verificar SIEMPRE con CLI propia; dar objetivo atómico; cuidado con el cwd `admin-ui` (los subagentes han ejecutado desde la raíz y han corrompido ficheros volcando salidas).