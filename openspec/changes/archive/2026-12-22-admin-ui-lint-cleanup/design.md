# Design

## Context

`admin-ui` es la SPA React 19 + Ant Design. Gate de calidad: `npx eslint src` limpio, `npx tsc -b` OK y `npx vitest run` verde (exit 0). La suite corre con `environment: jsdom`, `globals: true` y `setupFiles: ./vitest.setup.ts`; sin config de pool/workers. Ver proposal.md - Why.

Evidencia del bug (diagnóstico): `npx vitest run` en paralelo → `exit=1` con Uncaught Exceptions `window is not defined` (`performWorkOnRootViaSchedulerTask` → `Immediate.performWorkUntilDeadline`) atribuidas a ficheros variables (PageEditor, App.router, CssThemesList, AdminLayout, TemplatesList, PagesList). Con `--no-file-parallelism` → exit 0 / 0 errores. Un fichero origen en aislamiento (CssThemesList) sale limpio. El baseline (sin cambios de #97) falla igual: es preexistente.

## Goals / Non-Goals

**Goals:**
- Lint `admin-ui/src` limpio (0 errores, 0 warnings) y `npx tsc -b` OK.
- `npx vitest run` verde (exit 0, sin "Errors") en ejecuciones repetidas, respetando el veto de #91.

**Non-Goals:**
- Cambiar config de vitest (retries, `fileParallelism`, testTimeout, workers): vetado por #91.
- `// eslint-disable` sin justificación.

## Decisions

- **Dependencias de hooks**: estabilizar dependencias reales (`useMemo`) en lugar de silenciar la regla.
- **Mock de test**: `vi.fn<typeof fetch>(async () => ...)` — sin parámetro no usado y conservando el tipado de `mock.calls` (evita `TS2493`). Alternativa descartada: `_args` + rename (la config no ignora `_`).
- **Fix de la flakiness — drenaje, no supresión**: el leak es trabajo del scheduler de React (`setImmediate`) agendado antes del teardown que ejecuta después. Se drena al final del `afterEach` global con `await nextImmediate()` (dos veces, intercalando un rAF doble de rc-motion) mientras jsdom sigue vivo; así el callback corre antes de desmontar. `setImmediate` no está tipado (lib DOM sin @types/node) → acceso vía `globalThis` con cast (`nextImmediate()`). Alternativas descartadas: `--no-file-parallelism`/retries (vetados) y mocks inertes de rAF (rompían tests legacy en #91).

## Risks / Trade-offs

- [El drenaje añade un pequeño coste por test (2 macrotareas + rAF doble)] → Aceptable; medido en ~1 s extra en la suite completa.
- [Un leak agendado después del `afterEach` no lo captura el drenaje] → Verificación con batería de 5 ejecuciones de `npx vitest run` (todas exit=0, 0 errores); si reaparece, revisar el origen concreto.