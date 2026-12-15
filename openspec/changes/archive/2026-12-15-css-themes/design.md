# Design: Sistema de Temas CSS Versionados para Skribo

## Contexto
Skribo necesita gestionar temas CSS públicos versionados, con historial, restauración y activación, sin romper el modelo "zero config files" (config en BD). El modelo replica exactamente el patrón de plantillas (`templates` + `template_versions`).

## Decisiones

### Modelo de datos (espejo plantillas)
- Dos tablas: `css_themes` (estado vigente) + `css_theme_versions` (historial inmutable por versión).
- `css_themes.current_version_id` FK a `css_theme_versions.id`.
- `is_active` con índice único parcial `WHERE is_active = 1` (invariante: 0 o 1 tema activo).
- `is_embedded` marca el tema original del binario (`global`).
- Secuencia de versión por tema: `MAX(version)+1` dentro de transacción (write_pool).

### Seed
- Solo `global` (v1 = `static/css/main.css` == `FALLBACK_CSS`), `is_embedded=1`, `is_active=1`.
- No se seedan `dark/light/custom`; se crean como ad-hoc vía admin.

### Validación CSS (POST/PUT/restore/reset)
- No vacío / solo espacios.
- Tamaño ≤ 1 MiB.
- Llaves balanceadas (`{` == `}`), chequeo por balanceo de caracteres.

### Nombres
- Ad-hoc: slug `^[a-z0-9]+(?:-[a-z0-9]+)*$`, máx 64 chars.
- `active` reservado (colisiona con `/api/css/active`).

### Endpoints (espejo templates)
Admin (auth): list paginado, create, detail, put (nueva versión), delete (solo ad-hoc), versions, restore, reset (solo embebido), activate.
Públicos: `GET /api/css/active`, `GET /api/css/{name}`.

### Cacheo HTTP
- ETag real: `"css-{name}-v{version}"` (sin timestamp).
- `Last-Modified`: IMF-fixdate desde `updated_at` (UTC SQLite). Si no parsea, se omite.
- `Cache-Control: public, max-age=31536000, immutable` **solo** cuando la request trae `?v=` (URL versionada).
- Sin `?v=` → `no-cache` (evita servir stale tras activar otro tema con misma versión).
- Fallback embebido (sin tema activo): `public, max-age=300`.
- 304 en `If-None-Match` coincide.

### Cache-busting en SSR
`<link rel="stylesheet" href="/api/css/active?v={version}&n={name}">` inyectado server-side (`css::active_href`). `n` validado por allowlist/slug; cambio de tema con misma versión cambia URL.

### Errores / observabilidad
- BD falla en `active_href` → `tracing::warn!` + fallback `?v=0` (no silencioso).
- No `unwrap/panic` en ruta de request.

## No-objetivos
- No tocar `admin-ui/`.
- No ficheros de config nuevos; solo env `SKRIBO_*` existentes.
- No commits/PR en esta tarea.
