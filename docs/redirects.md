# Redirecciones (redirects) en Skribo

Gestión manual de redirecciones 301/302/307/308 desde el panel `/admin/redirects`, coherente con el lookup público existente (`src/public/redirects.rs`).

## Tabla

```sql
redirects(
  id TEXT PRIMARY KEY,                    -- UUID v7
  from_path TEXT NOT NULL UNIQUE,         -- origen (path exacto)
  to_path TEXT NOT NULL,                  -- destino (path same-site)
  status_code INTEGER NOT NULL DEFAULT 301 CHECK (301,302,307,308),
  created_at, updated_at
)
```

## Validaciones (backend + frontend, idénticas)

- `from_path` y `to_path`: path absoluto same-site — empieza por `/`, no `//`, no `/\`, no CR/LF, no percent-encoded en autoridad (`%2f%2f…`, `%5c…`).
- Self-loop (normalizado con/sin barra, case-insensitive): rechazado en API y en fallback público.
- `status_code` ∈ {301, 302, 307, 308} (default 301).
- `from_path` UNIQUE → 409 Conflict si duplicado.
- Política case: **paths case-sensitive en BD/lookup** (`/A/` y `/a/` pueden coexistir como orígenes distintos; el lookup matchea el caso exacto), pero **self-loop bloqueado case-insensitive** (`/A/`→`/a/` se rechaza en API y en fallback).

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

`public_fallback` (`src/public/redirects.rs`): si ninguna ruta casa, busca `from_path` tal cual y en su forma con/sin barra; si hay fila y el destino es seguro/sin self-loop, responde con el `status_code` guardado. Si no, 404 renderizada.

## Import WordPress

`skribo import wordpress` crea redirects 301 automáticos cuando el permalink importado difiere de la canónica (preserva URLs heredadas/SEO). Sin duplicados (INSERT OR IGNORE + UNIQUE).

## Tests

- `tests/redirects_test.rs` (48): validaciones puras, integration API (CRUD, 400, 409, paginación, case policy).
- `admin-ui/src/pages/Redirects.test.tsx` (12): tabla, crear/editar/eliminar, validación cliente, 400/409, paginación.
