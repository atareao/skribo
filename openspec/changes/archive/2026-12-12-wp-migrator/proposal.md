# Proposal: Migrador de WordPress → skribo

## Why
skribo sustituye a una instalación WordPress con el requisito duro de preservar slugs y URLs (SEO). Hoy no existe ninguna vía para traer el contenido existente (posts, páginas, medios, categorías y etiquetas) desde WordPress: sin migrador, la sustitución obliga a reimportar a mano y arriesga romper URLs indexadas.

## What Changes
- Nuevo subcomando CLI `skribo import wordpress --input <wxr|dir> [--media-dir <dir>] [--map <file>] [--dry-run]`, separado del `migrate` existente (que evoluciona el esquema).
- Importa ítems de un export **WXR** (`WordPress eXtended RSS`): posts, páginas y custom types mapeables a los `post_type` de skribo.
- Convierte el HTML de `content:encoded` a Markdown y lo pasa por el pipeline de skribo para precompilar `content_html`.
- Importa **medios** desde `uploads/`: deduplicación por `sha256`, reutilizando `media_files`; resuelve la **imagen destacada** (`_thumbnail_id` → attachment).
- Importa **términos** (categorías → `category`, etiquetas → `tag`) y sus relaciones en `post_terms`.
- Genera filas en `redirects` (301) desde la URL antigua de WordPress hacia la ruta canónica de skribo cuando difieran.
- Añade `posts.external_id` (procedencia + id de origen) con índice único parcial, para **idempotencia**.
- Emite un **reporte** de importación con contadores y motivos de omisión.

## Capabilities

### New Capabilities
- `wordpress-migrator`: importación de contenido de un export WXR de WordPress preservando URLs, medios y términos.

### Modified Capabilities
- (ninguna)

## Impact
- `migrations/`: nueva migración (`posts.external_id` + índice único parcial).
- `src/import/`: módulo nuevo (parseo WXR, mapeo, conversión HTML→Markdown, medios, términos, redirects, reporte).
- `src/main.rs`: nuevo subcomando `import`; `Cargo.toml`: dependencias de parseo XML y conversión HTML→Markdown.
- Reutiliza `src/markdown.rs` (pipeline), `src/db` (`write_pool`), y las tablas `posts`, `terms`, `post_terms`, `media_files`, `redirects`, más FTS5 `posts_fts`.
- `docs/wordpress-migrator.md` (documentación de la feature); `admin-ui/` sin cambios.
- No-goals: comentarios, usuarios/autenticación, plugins/temas, shortcodes no soportados, dump SQL de MySQL.
