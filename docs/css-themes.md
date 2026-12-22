# Temas CSS

## Qué es

Permite gestionar el CSS del blog público desde el panel `/admin` con versionado e historial, sin tocar ficheros ni añadir configuración. El blog enlaza el tema activo como una hoja cacheable servida por la API. Funciona igual que el sistema de plantillas (historial de versiones, preview, reset al original, paginación).

## Modelo de datos (SQLite)

- `css_themes`: tema vigente. Columnas `name` (PK), `current_version_id`, `is_active`, `is_embedded`, `description`, `updated_at`. Índice único parcial `idx_css_themes_active ON css_themes(is_active) WHERE is_active = 1` (garantiza un único tema activo).
- `css_theme_versions`: historial. Columnas `id`, `theme_name`, `version`, `css_content`, `note`, `created_by`, `created_at`; `UNIQUE(theme_name, version)`.
- Migración: `migrations/0008_css_versions.sql`. Seed: solo el tema embebido `global` (v1 = contenido de `static/css/main.css`, `is_embedded=1`, `is_active=1`).

## Cómo funciona

Público (sin auth):
- `GET /api/css/active` — sirve el CSS del tema activo (`text/css`). `ETag: "css-{name}-v{version}"`; `Last-Modified` en IMF-fixdate; `304` con `If-None-Match`. `Cache-Control: public, max-age=31536000, immutable` solo cuando la petición trae `?v=`; sin query responde `no-cache`. Si no hay tema activo, sirve el CSS embebido (`FALLBACK_CSS` derivado de `static/css/main.css`) con caché corta.
- `GET /api/css/{name}` — CSS de un tema concreto; `404` si no existe. La ruta estática `active` no queda sombreada por el parámetro.

Admin (protegido por el middleware de auth, bajo `/api/admin`), espejo de `/api/admin/templates`:
- `GET /api/admin/css?limit&offset` — lista paginada `{items,total,limit,offset}` (default limit 20).
- `POST /api/admin/css` — `{name, css_content, note?}` → `201`; `409` si existe; `400` si nombre inválido (slug `^[a-z0-9]+(?:-[a-z0-9]+)*$`, máx 64, no `active`) o CSS inválido.
- `GET /api/admin/css/{name}` — detalle con `css_content`.
- `PUT /api/admin/css/{name}` — `{css_content, note?}` → publica una versión nueva (incrementa versión).
- `DELETE /api/admin/css/{name}` — borra tema ad-hoc; `400` si es embebido.
- `GET /api/admin/css/{name}/versions` — historial.
- `POST /api/admin/css/{name}/versions/{version}/restore` — restaura una versión como nueva.
- `POST /api/admin/css/{name}/reset` — solo temas embebidos: publica el original embebido; ad-hoc → `400`.
- `POST /api/admin/css/{name}/activate` — marca ese tema como el activo servido en `/api/css/active`.

Validación de CSS (`validate_css`): rechaza contenido vacío, > 1 MiB, o llaves `{`/`}` desbalanceadas.

Cache-busting: la plantilla pública enlaza `<link rel="stylesheet" href="/api/css/active?v={version}&n={name}">`; al cambiar el tema activo o su versión cambia la URL, evitando servir CSS obsoleto pese al `immutable`.

## Ficheros implicados

- `migrations/0008_css_versions.sql`
- `src/css.rs` (repositorio, validación, fallback, `active_href`, `http_date_from_sqlite`)
- `src/api.rs` (handlers y rutas `/api/css/*` y `/api/admin/css/*`)
- `templates/base.html` (enlace al tema activo)
- `src/public/handlers.rs`, `src/public/redirects.rs` (inyección de `css_active_href` en el contexto)
- `tests/api_css_test.rs`
- Admin: `admin-ui/src/pages/CssThemesList.tsx`, `CssThemeNew.tsx`, `CssThemeEdit.tsx`, `css-theme-helpers.ts`; `admin-ui/src/api/cssThemes.ts`; `admin-ui/src/types/cssThemes.ts`; rutas en `admin-ui/src/router.tsx`; entrada «Temas CSS» en `AdminLayout.tsx`.

## Variables / configuración

Sin variables nuevas. Solo las de arranque `SKRIBO_*` existentes. Todo el estado vive en las tablas `css_themes`/`css_theme_versions`.

## Cómo habilitar / desplegar

No requiere pasos: el binario incrusta el CSS embebido (fallback) y sirve el tema activo desde la BD. En el panel, «Temas CSS» → crear/editar/activar. El tema `global` siempre es restaurable con «Reset».

## Decisiones

- Modelo con historial (`css_theme_versions`) idéntico a `template_versions`, en lugar de una fila por tema con contador.
- `description` es de solo lectura (derivado); la escritura usa `note` (nota por versión).
- `immutable` solo con URL versionada; sin query → `no-cache`, para no servir CSS obsoleto al cambiar de tema con la misma versión.
- Se mantiene `static/css/main.css` únicamente como fuente del fallback embebido.

## Follow-ups

- Historial: endpoint de comparación entre versiones (diff).
- `GET /api/admin/css` podría incluir `css_content` para ahorrar una petición (hoy el detalle sí lo trae).
- Temas por post (hoy solo un tema activo global).
