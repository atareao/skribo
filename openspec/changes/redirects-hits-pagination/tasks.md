# Tasks — redirects-hits-pagination (issue #90)

## Fase RED — tests fallidos primero (prohibido escribir implementación antes)
- [ ] T1: Test de migración: columna `hits` existe en `redirects`, `NOT NULL DEFAULT 0` (extender tests de migración/redirect_repo existentes).
- [ ] T2: Tests de repo `list_paginated`: página correcta con limit/offset; `total` real; bordes (offset > total → lista vacía + total correcto).
- [ ] T3: Tests de API: GET `/api/admin/redirects` pagina en SQL (solo la página pedida, total real) y los items incluyen `hits`; compat legacy (limit<=0→20, >100→100, offset<0→0).
- [ ] T4: Tests de incremento: resolución pública exacta incrementa hits; resolución de patrón incrementa; lecturas admin NO incrementan; POST crea con hits=0.
- [ ] T5: Test de update: PUT no modifica `hits`.
- [ ] T6: Test frontend (vitest): RedirectsList renderiza la columna hits; `tsc -b` valida el tipo `hits: number`.
- [ ] T7: Ejecutar los tests y confirmar FALLO (rojo) de los nuevos; suite legacy sigue verde.

## Fase GREEN — implementación mínima
- [ ] T8: Migración `migrations/<ts>_redirects_hits.up.sql` / `.down.sql` (ADD/DROP COLUMN hits, default 0).
- [ ] T9: `src/content/redirect_repo.rs`: `hits` en struct `RedirectEntry` + SELECT base + `create` (default 0); nueva `list_paginated` (LIMIT/OFFSET + COUNT, read_pool); `update` no toca hits; función de incremento `record_hit` (write_pool, UPDATE por id).
- [ ] T10: `src/public/redirects.rs`: llamar al incremento cuando se sirva la redirección (ruta exacta + ruta de patrón).
- [ ] T11: `src/api/redirects.rs`: `list_redirects` usa `list_paginated`; compat legacy y forma de respuesta intactas.
- [ ] T12: `admin-ui/src/types/redirects.ts`: `hits: number` en `Redirect`; `admin-ui/src/pages/Redirects.tsx`: columna hits de solo lectura en el listado (Mobile-First intacto).
- [ ] T13: Ejecutar tests y confirmar VERDE (100%) de los nuevos y de la suite completa.

## Fase REFACTOR + gates
- [ ] T14: `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` limpios.
- [ ] T15: `cargo test` completo 0 fallos.
- [ ] T16: admin-ui: `npx tsc -b` 0 errores (NUNCA `tsc --noEmit`: no verifica admin-ui), `npm run build` OK, `npx vitest run` verde (RedirectsList + redirects).
- [ ] T17: `docs/redirects-hits-pagination.md`: qué es, ficheros implicados, cómo funciona (hits + paginación), decisión de diseño del incremento, y sección "Relajación deliberada de from_path con pattern" (placeholders `{...}` permitidos, skeleton validado con is_safe_redirect_target).

## Cierre
- [ ] T18: Commit inmediato tras cada fase verificada (gitmoji + conventional commits).
- [ ] T19: PR a `development` con `gh`; comentario de evidencia en issue #90; cerrar issue.
- [ ] T20: `openspec archive redirects-hits-pagination`; renombrar `plans/PLAN-032.md` → `plans/PLAN-032-ARCHIVED.md`; actualizar HANDOFF.md.
