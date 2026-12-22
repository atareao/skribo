# admin-ui-lint-cleanup (issue #97)

## Qué es

Limpieza de defectos de lint preexistentes en `admin-ui` **más** el fix de causa raíz de la flakiness de teardown de `vitest`, que hacía que `npx vitest run` saliera `exit=1` por Uncaught Exceptions incluso con todos los tests en verde. Sin cambios de comportamiento observable de la aplicación.

## Ficheros implicados

- `admin-ui/src/api/comments.test.ts` — error `@typescript-eslint/no-unused-vars` (`_args`). Fix: `vi.fn<typeof fetch>(async () => ...)` (mock sin parámetro no usado y conservando el tipado de `mock.calls`, evitando `TS2493`).
- `admin-ui/src/pages/EpisodesList.tsx` — warning `react-hooks/exhaustive-deps`: `seriesItems` envuelto en `useMemo(() => seriesData?.items ?? [], [seriesData])`.
- `admin-ui/src/pages/SeriesDetail.tsx` — 3 warnings: `episodes` envuelto en `useMemo(() => episodesData?.items ?? [], [episodesData])`.
- `admin-ui/src/pages/SeriesList.tsx` — 2 warnings: variable estable `deletingSeriesId = deleteSeries.variables === undefined ? undefined : String(deleteSeries.variables)`, usada en las deps del `useMemo` de columnas y en el `loading` del botón Borrar (elimina la dep de expresión compleja y la dep faltante).
- `admin-ui/vitest.setup.ts` — fix de flakiness (ver abajo).

## Cómo funciona el fix de flakiness

Síntoma: `npx vitest run` → `exit=1` con `ReferenceError: window is not defined` en `performWorkOnRootViaSchedulerTask` / `Immediate.performWorkUntilDeadline` (scheduler de React), "caught after test environment was torn down". Atribuido a ficheros variables y solo bajo **paralelismo entre ficheros**: con `--no-file-parallelism` sale `exit=0`. Preexistente (el baseline sin cambios de #97 falla igual).

Causa raíz: trabajo pendiente del scheduler de React (`setImmediate`) agendado antes del teardown del entorno jsdom que ejecuta después, cuando `window` ya no existe.

Fix (causa raíz, sin retries ni cambios de config — veto de #91): al final del `afterEach` global de `vitest.setup.ts` se drena el trabajo pendiente **mientras jsdom sigue vivo**:

```ts
// setImmediate es global en el runtime Node de vitest pero no está en los
// tipos DOM del proyecto (lib ES2020/DOM, sin @types/node) → acceso vía globalThis.
const nextImmediate = (): Promise<void> =>
  new Promise<void>((resolve) =>
    (globalThis as unknown as { setImmediate: (cb: () => void) => void }).setImmediate(resolve),
  );

// ...al final de afterEach:
await nextImmediate();
if (typeof requestAnimationFrame === 'function') {
  await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
}
await nextImmediate();
```

## Variables / configuración

Ninguna nueva. No se toca `vitest.config.ts` (ni retries, ni `fileParallelism`, ni `testTimeout`, ni workers).

## Cómo verificar / desplegar

```bash
cd admin-ui
npx eslint src    # 0 errores, 0 warnings
npx tsc -b        # OK (NUNCA --noEmit: tsconfig raíz es solution file con files: [])
npx vitest run    # exit=0, 0 "Errors", 43 ficheros / 356 tests
```

Se acepta como verde con exit=0 y 0 "Errors" en ejecuciones repetidas (verificado 5× consecutivas).

## Decisiones

- Lint: estabilizar dependencias reales con `useMemo`, nunca `// eslint-disable`.
- Mock: tipar con `vi.fn<typeof fetch>` en vez de silenciar `_args` (la config no ignora prefijos `_`).
- Flakiness: drenar el scheduler (causa raíz) en lugar de `--no-file-parallelism`/retries (vetados por #91) o mocks inertes de rAF (rompían tests legacy).

## Follow-ups

- Vigilar si reaparece algún uncaught de teardown en ficheros concretos (un leak agendado después del `afterEach` no lo capturaría el drenaje); si ocurre, aislar el componente/test culpable y cancelar su trabajo pendiente.
- Cosmético: revisar la indentación del comentario del bloque de drenaje en `vitest.setup.ts`.

Relacionado: #91 (admin-ui-flakiness-chunk). Plan: `plans/PLAN-034.md`. Change OpenSpec: `openspec/changes/admin-ui-lint-cleanup/`.