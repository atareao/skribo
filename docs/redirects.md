# Redirecciones (redirects) en Skribo

Gestión manual de redirecciones 301/302/307/308 desde el panel `/admin/redirects`, coherente con el lookup público existente (`src/public/redirects.rs`).

## Tabla

```sql
redirects(
  id TEXT PRIMARY KEY,                    -- UUID v7
  from_path TEXT NOT NULL UNIQUE,         -- origen (path exacto)
  to_path TEXT NOT NULL,                  -- destino (path same-site)
  status_code INTEGER NOT NULL DEFAULT 301 CHECK (301,302,307,308),
  series_id INTEGER REFERENCES series(id) ON DELETE SET NULL,  -- serie a la que pertenece (prioridad)
  pattern TEXT,                                                         -- placeholders {number},{slug},{season},{series_slug}, nullable
  created_at, updated_at
)
```

## Validaciones (backend + frontend, idénticas)

- `from_path` y `to_path`: path absoluto same-site — empieza por `/`, no `//`, no `/\`, no CR/LF, no percent-encoded en autoridad (`%2f%2f…`, `%5c…`).
- Self-loop (normalizado con/sin barra, case-insensitive): rechazado en API y en fallback público.
- `status_code` ∈ {301, 302, 307, 308} (default 301).
- `from_path` UNIQUE → 409 Conflict si duplicado.
- `series_id` (nullable): si se indica, el redirect es específico de esa serie y tiene prioridad sobre los globales (`series_id IS NULL`).
- Política case: **paths case-sensitive en BD/lookup** (`/A/` y `/a/` pueden coexistir como orígenes distintos; el lookup matchea el caso exacto), pero **self-loop bloqueado case-insensitive** (`/A/`→`/a/` se rechaza en API y en fallback).

## Placeholders (en `pattern`)

El conjunto de placeholders soportado es exactamente:
- `{number}` — número de episodio.
- `{slug}` — slug del episodio.
- `{season}` — número de temporada.
- `{series_slug}` — slug de la serie.

**Resolución:** los placeholders se capturan del path de la petición según `pattern` (p. ej. `episodio/{number}` captura `42`) y se interpolan en `to_path`. Los valores dinámicos no capturados (p. ej. `{slug}` a partir de `{number}`, o viceversa, o `{season}`) se resuelven contra la BD (`redirect_repo::resolve_redirect_with_db`). Si no se puede resolver (episodio inexistente, contexto incompleto, destino inseguro/self-loop), **no se emite redirect** y se continúa al siguiente handler (404), sin bucles.

## API admin

| Método | Ruta | Respuesta |
|---|---|---|
| GET | `/api/admin/redirects?limit=20&offset=0` | `{items, total, limit, offset}` (limit clamp [1,100]) |
| POST | `/api/admin/redirects` | 201 `Redirect` |
| GET | `/api/admin/redirects/{id}` | `Redirect` / 404 |
| PUT | `/api/admin/redirects/{id}` | 200 `Redirect` / 404 / 400 / 409 |
| DELETE | `/api/admin/redirects/{id}` | 200 `{"ok":true}` / 404 |

## UI

Página `/admin/redirects` (menú "Redirecciones"): tabla paginada (Origen → Destino, Código, Creado), modal crear/editar (`FormField` + `Select`), `Popconfirm` para borrar. Validación cliente con `aria-invalid`/`aria-describedby`; errores backend en `Alert` dentro del modal.

## Lookup público

El flujo de redirección pública está compuesto por dos capas:

### `redirect_middleware` (nueva, prioridad)
Se ejecuta antes que el fallback y respecto a la normalización de barra final. Orden de prioridad:

1. **Redirect serie-específico** — usando `redirect_repo::resolve_redirect_with_db` con `series_id` extraído del path (match contra series conocidas). Si hay match y el destino es seguro y no es self-loop → responde con el `status_code` correspondiente (301/302/307/308) y `Location` header.

2. **Redirect global** — `series_id` NULL. Misma lógica de resolución y validación de seguridad. Si coincide, redirige.

3. **Normalización de barra final (301)** — si la ruta no coincide con ningún redirect, y no está exenta (`/api*`, `/admin*`, `/mcp` (path configurable en vivo desde settings), `/health`, `/health/` y ficheros con extensión), se responde 301 añadiendo barra final (`/`), preservando query string si la hubiera.

### `public_fallback` (última defensa)
Queda como respaldo después de `redirect_middleware`. Consulta `redirects` con `resolve_redirect_with_db` (DB-aware, soporta patrones) antes de renderizar 404. **Invariante: nunca un 404 sin consultar la tabla `redirects`**. También gestiona feeds de podcast por serie y rutas de sitemap/robots.txt. Si no hay redirect que coincida, renderiza la plantilla 404.

**Seguridad:** todos los destinos pasan por `is_safe_redirect_target` (misma-site, sin CR/LF, sin inyección de autoridad abierta) y se verifica `is_self_loop` (case-insensitive normalizada con/sin barra). Queda bloqueado cualquier redirect que apunte a `//evil.com`, `/\evil.com`, `%2f%2fevil.com` o variants double-encoded.

## Import WordPress

`skribo import wordpress` crea redirects 301 automáticos cuando el permalink importado difiere de la canónica (preserva URLs heredadas/SEO). Sin duplicados (INSERT OR IGNORE + UNIQUE).

## Tests

- `tests/redirects_test.rs` (48): validaciones puras, integration API (CRUD, 400, 409, paginación, case policy).
- `tests/redirect_middleware.rs` (12): escenarios BDD de la Fase 4 — global, serie-prioritaria, number↔slug, season, normalización de barra final antes de 404, exclusión `/api`/`/admin`/`/mcp`/`/health`/extensión, fallo de patrón → 404 sin bucle.
- `admin-ui/src/pages/Redirects.test.tsx` (12): tabla, crear/editar/eliminar, validación cliente, 400/409, paginación.
