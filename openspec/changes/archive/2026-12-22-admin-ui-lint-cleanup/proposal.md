# Proposal

## Why

Al cerrar la feature #91 quedaron, en `admin-ui`, defectos de lint preexistentes (1 error + 6 warnings) y una flakiness de teardown latente: `npx vitest run` sale `exit=1` por Uncaught Exceptions `ReferenceError: window is not defined` del scheduler de React que ejecuta tras el teardown del entorno jsdom (solo bajo paralelismo entre ficheros). Ambos rompen el gate de calidad del repo (lint limpio + suite verde). Se detectan al verificar la limpieza de lint y se abordan aquí.

## What Changes

- Corregir el error `@typescript-eslint/no-unused-vars` en `admin-ui/src/api/comments.test.ts` (mock `fetch` sin parámetro no usado, tipado con `vi.fn<typeof fetch>`).
- Resolver los 6 warnings `react-hooks/exhaustive-deps` en `admin-ui/src/pages/EpisodesList.tsx`, `SeriesDetail.tsx` y `SeriesList.tsx` (estabilizar dependencias con `useMemo`).
- **Fix de flakiness**: drenar el trabajo pendiente del scheduler de React (`setImmediate`) y de rc-motion (`requestAnimationFrame`) al final del `afterEach` global de `admin-ui/vitest.setup.ts`, mientras jsdom sigue vivo, para que su callback no ejecute tras el teardown del entorno. **Sin** retries, `retryFailures`, aumento de `testTimeout`, `fileParallelism:false`, reducción de workers ni mocks que enmascaren (veto de #91).
- Sin cambios de comportamiento observable de la aplicación.

## Capabilities

Cambio de refactor/tooling (lint + infraestructura de test): **no cambia ningún comportamiento a nivel de spec**. Fija `skip_specs: true` en `.openspec.yaml`; sin delta de specs.

### New Capabilities
- Ninguna.

### Modified Capabilities
- Ninguna.

## Impact

- Ficheros: `admin-ui/src/api/comments.test.ts`, `admin-ui/src/pages/EpisodesList.tsx`, `admin-ui/src/pages/SeriesDetail.tsx`, `admin-ui/src/pages/SeriesList.tsx`, `admin-ui/vitest.setup.ts`.
- Sin cambios de API, backend ni dependencias.