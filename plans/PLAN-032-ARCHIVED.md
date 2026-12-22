# PLAN-032 — Redirects: contador hits + paginación SQL (issue #90)

**Issue:** #90 ✨ feat(redirects): exponer hits y paginación SQL real (asignada al usuario).
**Change OpenSpec:** `redirects-hits-pagination` (proposal + deltas de `admin_api` y `redirects_middleware`).
**Rama:** `feature/redirects-hits-pagination` desde `development` @ 5236afe.

## Objetivo

Que el panel admin pueda ver cuántas veces cada redirección ha sido servida (`hits`) y que el listado de redirecciones pagine de verdad en SQL en vez de cargar la tabla completa en memoria.

## Hallazgo de verificación previa (matiza el issue)

`hits` NO existe hoy en ningún sitio: sin columna, sin incremento, sin campo en `RedirectEntry`. El alcance real es construirlo de cero (migración + incremento en resolución pública + exposición API/TS), no "exponer" algo existente.

## Mapa arquitectónico

| Pieza | Fichero | Rol |
|---|---|---|
| Schema | `migrations/0001_init.sql` (tabla `redirects`) + nuevo par `<ts>_redirects_hits.up/down.sql` | Columna `hits INTEGER NOT NULL DEFAULT 0` |
| Repo | `src/content/redirect_repo.rs` (`RedirectEntry`:12, `list`:270, SELECT base:49, validación pattern:85-135) | Struct + SELECT + `list_paginated` + `record_hit` |
| Handler admin | `src/api/redirects.rs` (`list_redirects`:20, paginación en memoria:31-40) | Usar `list_paginated`; compat legacy intacta |
| Middleware público | `src/public/redirects.rs` (llama `resolve_redirect_with_db`:215,246,386) | Incrementar hits al servir (exacta + patrón) |
| Frontend | `admin-ui/src/types/redirects.ts` (interfaz `Redirect`), `admin-ui/src/pages/Redirects.tsx` (+tests) | Tipo `hits: number` + columna de solo lectura |
| Docs | `docs/redirects-hits-pagination.md` | Feature doc + relajación deliberada de `from_path` con pattern |

## Tareas (ciclo TDD estricto)

Fase RED (T1-T7): tests de migración, repo `list_paginated`, API paginada + hits, incremento (exacta/patrón/admin-no-incrementa/creación-cero), update-no-toca-hits, vitest RedirectsList. Confirmar rojo.
Fase GREEN (T8-T13): migración, repo (struct/SELECT/list_paginated/record_hit), middleware, handler, tipos TS + columna UI. Confirmar verde.
REFACTOR + gates (T14-T17): fmt, clippy -D warnings, cargo test completo, tsc -b, build, vitest, docs.
Cierre (T18-T20): commits inmediatos por fase, PR a development, issue #90 con evidencia, openspec archive, PLAN-032 → ARCHIVED, HANDOFF.

Detalle completo en `openspec/changes/redirects-hits-pagination/tasks.md`.

## Criterios de aceptación (del issue)

- [ ] `hits` presente en la respuesta de la API admin (listado y detalle) y en los tipos TS.
- [ ] Paginación SQL devuelve solo la página pedida con totales correctos.
- [ ] Gates Rust completos (fmt/clippy/test 0 fallos); `npx tsc -b` 0 errores.
- [ ] Proposal OpenSpec aprobada antes de código; PR a `development`.

## Restricciones

- Lecturas por `read_pool`; mutaciones solo por `write_pool`. Sin nuevos entornos, flags ni ficheros de configuración.
- Incremento de hits: UPDATE síncrono por write_pool (determinista para tests); fire-and-forget rechazado.
- Forma de respuesta del listado y compat legacy de parámetros (`limit<=0→20`, `>100→100`, `offset<0→0`) intactas.
- Mobile-First del panel intacto (Drawer <768px, Sider escritorio).

## Delegación

- `@backend-dev`: T8-T11 (migración, repo, middleware, handler) con TDD RED→GREEN.
- `@frontend-dev`: T12 + T6 (tipos, columna, vitest) con `tsc -b` como verificador.
- `@rust-reviewer` + `@react-reviewer`: auditoría tras GREEN.
- Escritura de ficheros siempre delegada; el directorio verifica gates por CLI.

## Riesgos

- Contención de `write_pool` (max 1) si hay rafagón de hits: aceptado para CMS monousuario; batching queda como follow-up.
- Flakiness de vitest bajo paralelismo (deuda #91): los tests nuevos de RedirectsList deben correr verdes en aislado y en paralelo; si la deuda #91 interfiere, se documenta y se ataca después (#91 ya está en cola).
