# Tasks

## 1. Baseline y arreglo del error de lint

- [x] 1.1 Registrar baseline en `admin-ui`: `npx eslint src` (1 error + 6 warnings), `npx tsc -b` y `npx vitest run`. Verificación: salidas guardadas.
- [x] 1.2 Corregir `_args` en `src/api/comments.test.ts` con `vi.fn<typeof fetch>(async () => ...)`. Verificación: `npx eslint src/api/comments.test.ts` limpio, `npx tsc -b` OK (sin TS2493) y test verde.

## 2. Warnings react-hooks/exhaustive-deps

- [x] 2.1 Resolver el warning de `src/pages/EpisodesList.tsx:59` (useMemo). Verificación: `npx eslint src/pages/EpisodesList.tsx` limpio.
- [x] 2.2 Resolver los 3 warnings de `src/pages/SeriesDetail.tsx:101` (useMemo). Verificación: `npx eslint src/pages/SeriesDetail.tsx` limpio.
- [x] 2.3 Resolver los 2 warnings de `src/pages/SeriesList.tsx:251` (variable estable + deps). Verificación: `npx eslint src/pages/SeriesList.tsx` limpio.

## 3. Fix de causa raíz: flakiness de teardown (issue #97)

- [x] 3.1 Diagnosticar: confirmar que el fallo solo ocurre bajo paralelismo (`--no-file-parallelism` → exit 0) y que es preexistente (baseline también falla). Verificación: experimentos guardados.
- [x] 3.2 Drenar el scheduler de React y rAF de rc-motion en el `afterEach` global de `vitest.setup.ts` (helper `nextImmediate()` con acceso tipado vía globalThis). Verificación: `npx tsc -b` OK y `npx eslint src` limpio.

## 4. Verificación de integración y documentación

- [x] 4.1 Verificación global: `npx eslint src` (0/0) + `npx tsc -b` OK + 5× `npx vitest run` con exit=0 y 0 errores cada una. Verificación: salidas de los comandos.
- [x] 4.2 Documentar en `docs/admin-ui-lint-cleanup.md` (lint + fix de flakiness; decisiones y follow-ups; referencia a #97). Verificación: fichero existe y referencia #97.