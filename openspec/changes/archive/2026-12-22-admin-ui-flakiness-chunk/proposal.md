# Proposal: admin-ui — estabilizar tests flaky en paralelo y recortar chunk >500 kB

## Why

Deuda registrada en el issue #91 (verificación final del slice admin, HANDOFF). Diagnóstico con evidencia CLI del 2026-12-22 (rama `feature/admin-ui-flakiness-chunk`):

- Flakiness reproducida en modo paralelo con fallos NO deterministas:
  - Ejecución 1: `TemplateNew.test.tsx` falla (2 tests) más excepciones no capturadas "window is not defined ... caught after test environment was torn down" originadas en `RedirectsList.test.tsx` y `TemplateNew.test.tsx`.
  - Ejecución 2: `Media.test.tsx` (2 tests) y `Posts.test.tsx` (1 test) fallan con "Test timed out in 5000ms". Los tres son interacciones de modal/Popconfirm de antd ejecutadas con `userEvent.setup()` (user-event v14, delays de puntero con timers reales).
  - En ejecuciones aisladas (`npx vitest run src/pages/TemplateNew.test.tsx`) todo verde: el fallo solo aparece con la suite completa en paralelo.
- Mecanismo: user-event v14 simula los punteros con `setTimeout` reales; las animaciones rc-motion de antd v6 también usan timers reales y requestAnimationFrame. Con 42 ficheros de test en paralelo los workers compiten por CPU y esas esperas de tiempo real se estiran más allá del `testTimeout` (5000 ms por defecto, no configurado en `vite.config.ts`) y del `waitFor` (1000 ms por defecto). El trabajo async pendiente (scheduler de user-event, transiciones rc-motion) resuelve después del teardown del entorno jsdom y produce las uncaught exceptions.
- Configuración de tests actual (`admin-ui/vite.config.ts`, sección test): solo `environment: 'jsdom'`, `globals: true`, `setupFiles: './vitest.setup.ts'`. Sin `testTimeout`, sin `restoreMocks`, sin fake timers y sin control de concurrencia.
- Bundle: `admin-ui/dist/assets/index-*.js` ronda 1,4 MB y el build emite el warning de chunk >500 kB. En `admin-ui/src/router.tsx` las páginas SetupWizard, AdminGate, Dashboard, Posts, PostNew, PostEdit, Settings y Media se importan eager; solo Series/Episodes/Pages usan `lazy` de react-router. antd 6.7.3 es la dependencia más pesada y acaba en el mismo chunk.

## What Changes

- Estabilizar la suite de tests sin retries (vetados por el issue):
  - Eliminar la dependencia de tiempo real en los tests de interacción: `user-event` sin delays reales (`delay: null` en el setup o factory global) y animaciones de antd desactivadas o sincronizadas en tests (p. ej. stub de requestAnimationFrame/timers en `vitest.setup.ts`). La solución exacta se fija en la fase RED con evidencia.
  - Endurecer la configuración de test: `restoreMocks` (o equivalente de reset entre tests) para evitar fugas de los mocks de módulo `vi.mock('../api/client')` usados en Media/Posts/Redirects, y limpieza del trabajo async pendiente entre tests.
  - Prohibido como solución: subir `testTimeout`, añadir retries o reducir la paralelización como parche principal.
- Code-splitting del bundle:
  - Convertir los imports eager de páginas de `router.tsx` en lazy, reutilizando el patrón `lazy:` de react-router que ya usan Series/Episodes/Pages.
  - Si tras el lazy el chunk sigue superando 500 kB, aplicar `build.rollupOptions.output.manualChunks` para aislar antd en un chunk vendor; si finalmente se decide mantener la excepción, documentar la justificación en `docs/`.
- Verificación según criterios del issue: 3 ejecuciones consecutivas de `npx vitest run` en paralelo 100% verdes; `npm run build` sin warning de chunk (o excepción documentada); `npx tsc -b` con 0 errores (TRAMPA conocida: `tsc --noEmit` no verifica nada en admin-ui porque el tsconfig raíz es un solution file con `files: []`).

## Impact

- Affected specs: `admin_ui` (ADDED "Estabilidad de la suite de tests en paralelo" y ADDED "Tamaño de chunk del bundle de producción").
- Affected code: `admin-ui/vite.config.ts`, `admin-ui/vitest.setup.ts`, `admin-ui/src/router.tsx`, tests de Media/Posts/Redirects/TemplateNew (solo lo necesario para eliminar el tiempo real) y posiblemente `admin-ui/package.json` (scripts).
- Sin cambios de comportamiento de UI; Mobile-First intacto (Drawer <768px, Sider escritorio). Cero cambios en el backend Rust.

## Notas de traza

- Issue #91 (punto de entrada obligatorio, asignada al usuario). Plan: `plans/PLAN-033.md`.
- Rama: `feature/admin-ui-flakiness-chunk` (desde `development` @ 5151f41).
- Decisión de diseño — mecanismo de flakiness: temporizadores reales (delays de user-event más animaciones rc-motion) bajo contención paralela; evidencia de dos ejecuciones con conjuntos de fallo distintos y verdes en aislado. Alternativa rechazada y vetada por el issue: subir `testTimeout` o retries.
- Decisión de diseño — splitting: lazy por ruta primero (mantiene el patrón ya existente en Series/Episodes/Pages); `manualChunks` solo si hiciera falta; excepción documentada como último recurso.
