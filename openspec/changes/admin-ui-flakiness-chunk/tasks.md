# Tasks: admin-ui-flakiness-chunk

## Fase 0 — Baseline (characterization)
- [ ] Registrar baseline de la situación actual: 3× `npx vitest run` en paralelo (fallos observados y conjuntos de tests que fallan) y `npm run build` con el warning de chunk. La salida se captura en la sesión, no se commitea.

## Fase RED — Flakiness
- [ ] Escribir el test o aserción que evidencie la causa raíz (p. ej. temporizadores/async pendientes tras el cleanup, o reproducción del estiramiento de delays bajo carga).
- [ ] Ejecutar `npx vitest run` y confirmar ROJO en el mecanismo nuevo mientras el resto de la suite legacy mantiene su comportamiento.

## Fase GREEN — Flakiness
- [ ] Aplicar el fix mínimo: eliminar tiempo real (user-event sin delays y/o animaciones de antd sincronizadas en el setup), `restoreMocks` o reset equivalente, y limpieza del async pendiente entre tests.
- [ ] Verificar criterio de aceptación: 3× `npx vitest run` en paralelo con 100% verdes y sin uncaught exceptions post-teardown.
- [ ] `npx tsc -b` con 0 errores.

## Fase GREEN — Chunk
- [ ] Convertir los imports eager de páginas en `router.tsx` a lazy (patrón react-router `lazy:` existente).
- [ ] `npm run build` sin warning de chunk >500 kB; si no basta, `manualChunks` para antd; si se documenta excepción, escribirla en `docs/`.
- [ ] Smoke de las rutas lazy: navegación correcta y comportamiento Mobile-First intacto.

## Fase REFACTOR
- [ ] Deduplicar setup (p. ej. factory global de user-event si procede) sin cambiar comportamiento.
- [ ] Lint y suite de tests completos en verde.

## Cierre
- [ ] `docs/admin-ui-flakiness-chunk.md`: qué es, ficheros implicados, mecanismo diagnosticado, decisiones y follow-ups.
- [ ] Comentario de evidencia en el issue #91 y verificación de sus criterios de aceptación.
- [ ] PR a `development` (gitflow + gitmoji), merge y cierre del issue.
- [ ] `openspec archive admin-ui-flakiness-chunk` y renombrar `plans/PLAN-033.md` a `plans/PLAN-033-ARCHIVED.md`.
