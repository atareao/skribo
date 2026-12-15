# Spec: api/css-endpoints Endpoints (Modelo definitivo)

## Purpose
Endpoints API para servir y gestionar temas CSS versionados (espejo de `/api/admin/templates/*`).

## Endpoints Públicos

### GET /api/css/active
Sirve el CSS del tema activo (`css_themes.is_active = 1`).

- **200 OK** `Content-Type: text/css; charset=utf-8`
- **Cache-Control**: `public, max-age=31536000, immutable` (solo si request trae query `?v=...&n=...`; sin query → `no-cache`).
- **ETag**: `"css-{name}-v{version}"` (p.ej. `"css-global-v1"`).
- **Last-Modified**: IMF-fixdate desde `updated_at` (omitido si no parsea).
- **304 Not Modified** si `If-None-Match` coincide con ETag.
- Sin tema activo → `FALLBACK_CSS` embebido con `Cache-Control: public, max-age=300`.

### GET /api/css/{name}
Sirve CSS por nombre de tema (embebido o ad-hoc existente). `active` es ruta estática y NO creable como tema.

- **200 OK** con mismas cabeceras que `/active`.
- **404** `{"error":"Versión CSS no encontrada"}` si no existe.

## Endpoints Admin (protegidos por `auth_middleware`)

### GET /api/admin/css?limit&offset
Lista temas (embebidos + ad-hoc) paginados.

- **Response**: `{items:[{name, version, is_active, is_embedded, description, updated_at}], total, limit, offset}`
- Default `limit=20`, `offset=0`. Orden global `name ASC`.

### POST /api/admin/css
Crea tema ad-hoc nuevo (v1).

- **Body**: `{name, css_content, note?}`
- **201** objeto versión creado `{id, theme_name, version, css_content, note, created_by, created_at}`
- **409** si nombre ya existe (embebido o ad-hoc).
- **400** si nombre inválido (slug, no `active`) o CSS inválido (validación).

### GET /api/admin/css/{name}
Detalle del tema: CSS vigente + metadatos.

- **Response**: `{name, version, css_content, is_active, is_embedded, description, updated_at}`
- **404** si no existe.

### PUT /api/admin/css/{name}
Publica nueva versión (bump `version`).

- **Body**: `{css_content, note?}`
- **200** objeto versión.
- **404** si no existe.
- **400** CSS inválido.

### DELETE /api/admin/css/{name}
Borra tema ad-hoc (fila en `css_themes` + sus versiones).

- **200** `{ok:true}`
- **400** si es embebido (`global`).
- **404** si no existe como ad-hoc.

### GET /api/admin/css/{name}/versions
Historial de versiones (desc).

- **Response**: `{items:[{id, theme_name, version, css_content, note, created_by, created_at}]}`
- **404** si tema no existe.

### POST /api/admin/css/{name}/versions/{version}/restore
Publica versión histórica como nueva vigente (valida contra entorno actual).

- **200** objeto versión nueva.
- **404** si tema o versión no existe.
- **400** CSS histórico no válido hoy.

### POST /api/admin/css/{name}/reset
Publica original embebido como nueva vigente (solo embebidos).

- **200** objeto versión.
- **400** "el tema ad-hoc no tiene original embebido: {name}".
- **404** si no existe.

### POST /api/admin/css/{name}/activate
Activa tema (`is_active=1` en esa, `0` en el resto, transaccional).

- **200** `{ok:true, name}`
- **404** si no existe.

## Cache-busting en plantillas públicas
`<link rel="stylesheet" href="/api/css/active?v={version}&n={name}">` (construido server-side; `name` validado slug).
Cambio de tema con misma versión → URL cambia por `n=`, rompe `immutable`.

## ETag real
`"css-{name}-v{version}"` (no incluye timestamp).

## Last-Modified
IMF-fixdate desde `updated_at` (`YYYY-MM-DD HH:MM:SS` UTC). Omitido si parseo falla.