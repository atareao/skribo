# Redirects: contador de hits + paginación SQL

Issue #90 · Change OpenSpec `redirects-hits-pagination` · Plan `plans/PLAN-032.md`.

## Qué es

El módulo de redirecciones gana dos capacidades:

1. **Contador de hits (`hits`)**: cada redirección registra cuántas veces fue servida públicamente (coincidencia exacta o de patrón). Solo lectura desde el panel admin.
2. **Paginación SQL real**: el listado admin `GET /api/admin/redirects` pagina con `LIMIT/OFFSET` + `COUNT(*)` en vez de cargar la tabla completa en memoria.

## Ficheros implicados

| Pieza | Fichero |
|---|---|
| Schema | `migrations/20261222000000_redirects_hits.up.sql` / `.down.sql` |
| Repo | `src/content/redirect_repo.rs` (`RedirectEntry`, `list_paginated`, `record_hit`) |
| Handler admin | `src/api/redirects.rs` (`list_redirects`) |
| Middleware público | `src/public/redirects.rs` (incremento al servir) |
| Panel | `admin-ui/src/types/redirects.ts`, `admin-ui/src/pages/RedirectsList.tsx` |

## Cómo funciona

### Contador de hits

- Columna `hits INTEGER NOT NULL DEFAULT 0` (migración).
- Cuando el middleware público sirve una redirección —match directo, tras normalización de slash, o la ruta fallback— se ejecuta `record_hit`: `UPDATE redirects SET hits = hits + 1 WHERE id = ?` por `write_pool`. El incremento es best-effort: un fallo del contador nunca rompe la redirección.
- Las lecturas admin (`GET /api/admin/redirects` y `GET /api/admin/redirects/{id}`) NO incrementan.
- `update` no toca `hits`: es solo lectura. `NewRedirectEntry` no lo acepta.
- La resolución exacta y la de patrón cuentan por igual (ambas resuelven a `ResolvedRedirect` con `redirect_id`).

### Paginación SQL

- `list_paginated(pool, limit, offset) -> (Vec<RedirectEntry>, i64)`: `COUNT(*)` para el total y `LIMIT ? OFFSET ?` por `read_pool`, orden `created_at DESC, id DESC`.
- El handler mantiene la compat legacy: `limit<=0 → 20`, `limit>100 → 100`, `offset<0 → 0`. Forma de respuesta: `{items, total, limit, offset}`.

## Decisiones de diseño

- **Incremento síncrono por `write_pool`** (no `tokio::spawn`): determinista y testeable con TDD. `write_pool` tiene máximo 1 conexión y el UPDATE por primary key es despreciable en un CMS monousuario. Si se midiera contención, el batching async queda como follow-up.
- **Best-effort (`let _ =`)**: perder un hit es aceptable; servir la redirección no depende del contador.
- **Sin filtro `series_id` en el listado admin**: se conserva el comportamiento preexistente; no ampliar alcance.

## Relajación deliberada de `from_path` con pattern

Las redirecciones con `pattern` (p. ej. `episodio/{number}`) relajan deliberadamente la validación de `from_path` y `to_path`:

- Se permiten placeholders `{...}` en `to_path` (p. ej. `/blog/{slug}/`).
- El **skeleton** de `to_path` (tokens `{...}` retirados) se valida con `is_safe_redirect_target`: debe ser path relativo same-site que empieza por `/` y no por `//`.
- `has_pattern_target` se mantiene como requisito adicional, no sustitutivo.
- La detección de self-loop se aplica solo a entradas sin patrón.

Es una **decisión deliberada**, no un descuido: el skeleton garantiza seguridad estructural y la resolución en runtime extrae valores del path (episodios, temporadas) antes de generar el destino. Código: `src/content/redirect_repo.rs` (validación) y `src/public/redirects.rs` (`is_safe_redirect_target`, `match_pattern`).

## Cómo habilitar/deshabilitar

Sin variables de entorno, flags ni configuración. La migración se aplica automáticamente al arrancar (sqlx embebida). Para revertirla: migración down (requiere SQLite >= 3.35.0 por `DROP COLUMN`).

## Follow-ups

- Batching async de `record_hit` si se mide contención de escritura.
- El duplicado legacy sin rutear `admin-ui/src/pages/Redirects.tsx` fue retirado en este mismo change (auditoría react-reviewer); `RedirectsList.tsx` es la única implementación del listado.
