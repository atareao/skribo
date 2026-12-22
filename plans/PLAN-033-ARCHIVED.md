# PLAN-033 — admin-ui: estabilizar tests flaky en paralelo y recortar chunk >500 kB

**Issue:** #91 · **Rama:** feature/admin-ui-flakiness-chunk (desde development @ 5151f41) · **Change OpenSpec:** admin-ui-flakiness-chunk

## Goal
1. Eliminar la flakiness de la suite de vitest de admin-ui en modo paralelo corrigiendo la CAUSA RAÍZ (prohibido retries).
2. Llevar `npm run build` por debajo del warning de chunk >500 kB mediante code-splitting (o excepción documentada).

## No objetivos
- Cambios de comportamiento de UI ni de Mobile-First.
- Cambios en el backend Rust.
- Subir `testTimeout` o añadir retries como solución.

## Diagnóstico (evidencia CLI 2026-12-22)
- Run 1 en paralelo: `TemplateNew.test.tsx` falla (2 tests) más uncaught "window is not defined" post-teardown originadas en `RedirectsList.test.tsx` y `TemplateNew.test.tsx`.
- Run 2 en paralelo: `Media.test.tsx` (2 tests) y `Posts.test.tsx` (1 test) fallan con "Test timed out in 5000ms" (modal/Popconfirm + user-event v14).
- En aislado todo verde: la causa es la contención de timers reales bajo carga paralela (delays de user-event + animaciones rc-motion de antd v6); el trabajo async pendiente resuelve tras el teardown.
- Config actual: `vite.config.ts` test solo `{ environment: 'jsdom', globals: true, setupFiles }`; sin `testTimeout`, sin `restoreMocks`, sin fake timers.
- Bundle: `dist/assets/index-*.js` ~1,4 MB; `router.tsx` importa eager 8 páginas (Series/Episodes/Pages ya usan lazy); antd 6.7.3 es la dependencia más pesada.

## Hitos (TDD + SDD)
- [ ] H0 Baseline: 3× `npx vitest run` en paralelo más `npm run build`, salida capturada en sesión.
- [ ] H1 RED flakiness: test o aserción que evidencie temporizadores/async pendientes tras cleanup (o reproducción bajo carga); suite legacy sin regresiones durante RED.
- [ ] H2 GREEN flakiness: fix mínimo. Candidatos rankeados: (a) user-event sin delays reales (`delay: null` o factory global), (b) animaciones de antd sincronizadas/deshactivadas en tests (stub de rAF/timers en `vitest.setup.ts`), (c) `restoreMocks: true` y limpieza de async pendiente. Criterio: 3× `vitest run` verdes.
- [ ] H3 GREEN chunk: lazy en `router.tsx` (patrón react-router ya existente) hasta quitar el warning; plan B `manualChunks` para antd; plan C excepción documentada en `docs/`.
- [ ] H4 REFACTOR: dedupe de setup, lint y tests verdes.
- [ ] H5 Cierre: `docs/admin-ui-flakiness-chunk.md`, evidencia en issue #91, PR a `development`, `openspec archive`, renombrar este plan a `PLAN-033-ARCHIVED.md`.

## Criterios de aceptación (issue #91)
- ≥3 ejecuciones consecutivas de `npx vitest run` en paralelo, todas verdes (0 flakiness).
- `npm run build` sin warning de chunk >500 kB (o decisión documentada en `docs/`).
- `npx tsc -b` con 0 errores (TRAMPA: `tsc --noEmit` no verifica nada en admin-ui).
- Sin cambios de comportamiento de UI; Mobile-First intacto (Drawer <768px, Sider escritorio).

## Riesgos
- El fix de animaciones podría requerir tocar internals de antd (rc-motion): mitigación preferir stub global de rAF/timers en el setup antes que mocks profundos.
- El lazy por ruta podría romper tests que renderizan la app completa: revisar los tests de router/shell durante GREEN.
- El warning podría persistir por el core de antd: plan B `manualChunks` de vendor; plan C excepción documentada.

## Trazabilidad
- Issue #91 (assignee: atareao). Proposal: `openspec/changes/admin-ui-flakiness-chunk/proposal.md`.
- Orden de commits esperado: proposal+plan → fix tests (RED→GREEN) → splitting del bundle → docs+cierre. Conventional commits + gitmoji.