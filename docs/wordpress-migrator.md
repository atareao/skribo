# Migrador de WordPress

Importa contenido de una instalación WordPress hacia skribo preservando slugs, URLs, medios y términos, de forma idempotente.

## Ficheros implicados
- `migrations/0004_post_external_id.sql` — añade `posts.external_id` (nullable) + índice único parcial (idempotencia).
- `src/import/mod.rs` — `ImportOptions`, `ImportError`, tipos neutros `WxrItem`/`WxrTerm`.
- `src/import/wxr.rs` — parser WXR por streaming (`quick-xml`) + mapeo de tipos y estados.
- `src/import/content.rs` — conversión HTML→Markdown (`htmd`) + limpieza de comentarios Gutenberg + precompilación de `content_html` (reutiliza `src/markdown.rs::render_markdown`).
- `src/import/media.rs` — resolución de adjuntos en `--media-dir`, dedup por `sha256` (reutiliza `src/media.rs::store_media`).
- `src/import/persist.rs` — persistencia de posts (idempotencia por `external_id`), términos (`post_terms`) y redirecciones (301), en transacción por ítem.
- `src/import/run.rs` — orquestador `run_import` + `format_report`.
- `src/main.rs` — subcomando clap `import wordpress`.
- `tests/fixtures/minimal.wxr`, `tests/fixtures/full.wxr` — fixtures de prueba.

## Cómo funciona
Flujo del orquestador (`run_import`):
1. Parsear el WXR (`wxr.rs`) a `WxrItem` (título, slug, `wp:post_type`, `wp:status`, `wp:post_date`, contenido HTML, permalink, términos, `_thumbnail_id`).
2. Mapear tipo (`post`→`post`, `page`→`page`, custom vía `--map`, defecto `post`) y estado (`publish`→`published`; `draft/pending/future/private`→`draft`; `trash/auto-draft/inherit`→omitido).
3. Convertir contenido HTML→Markdown y precompilar `content_html` con el pipeline del proyecto.
4. Importar medios desde `--media-dir` (por basename), dedup por `sha256`; resolver imagen destacada vía `_thumbnail_id`.
5. Persistir posts (por lote/ítem, en `write_pool`), saltando los ya importados (`external_id = wp:<post_id>`) y las colisiones de `(post_type, slug)` con otro `external_id` (sin sobrescribir).
6. Crear/reutilizar términos (`category`→`category`, `post_tag`→`tag`) y sus relaciones `post_terms`.
7. Insertar `redirects` 301 cuando la ruta del permalink de WordPress difiere de la ruta canónica de skribo (no sobrescribe redirecciones existentes).
8. Emitir un reporte con contadores y motivos.

## Variables / opciones
Subcomando:
```bash
skribo import wordpress --input <ruta.wxr|directorio> [--media-dir <uploads>] [--map <mapa.json>] [--dry-run]
```
- `--input` — fichero WXR o directorio con exports.
- `--media-dir` — directorio `uploads/` de WordPress para resolver adjuntos.
- `--map` — JSON `{ "tipo_wp": "tipo_skribo" }` para custom post types.
- `--dry-run` — analiza y reporta sin escribir (transacción revertida).
- No introduce variables de entorno nuevas; se respetan las `SKRIBO_*` de arranque.

## Cómo habilitar / desplegar
- Compilar: `cargo build --release` (respetando el orden de release si se cambia `admin-ui`).
- Ejecutar en el host donde vive la base de datos, p. ej.:
  `skribo import wordpress --input export.xml --media-dir ./uploads`.
- No hay ficheros de configuración ni flags nuevos más allá del subcomando.

## Decisiones
- Fuente WXR + carpeta `uploads/` (no dump SQL): formato estándar y autocontenido.
- Comando `import wordpress` separado de `migrate` (que evoluciona el esquema).
- HTML→Markdown + pipeline propio para preservar el invariante de `content_html` editable y saneado.
- Idempotencia por `posts.external_id` (`wp:<post_id>`), migración aditiva.
- Detalle completo en `openspec/changes/wp-migrator/design.md`.

## Follow-ups
- Soporte de dump SQL de MySQL (`--format sql`).
- Importación de la taxonomía `series` (no existe en WordPress estándar).
- Conversión de shortcodes de plugins no soportados.
- Mapeo automatizado de custom post types frecuentes.