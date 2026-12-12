# Design

## Context
Ver proposal.md — Why. skribo es un binario único en Rust. El contenido vive en la tabla única `posts` con discriminador `post_type` (7 valores: post, page, tutorial, chapter, podcast, software, note) y `UNIQUE(post_type, slug)`; los capítulos usan `UNIQUE(tutorial_id, slug)`. `content_html` se precompila al guardar con el pipeline Markdown de skribo (comrak + syntect + ammonia) en `src/markdown.rs`. FTS5 `posts_fts` se mantiene por triggers. Las rutas públicas terminan en `/` (middleware 301) y antes de un 404 se consulta `redirects(from_path, to_path, status_code)`. Toda escritura pasa por `write_pool` (máx. 1). El subcomando existente `migrate` (`src/migrate.rs`) evoluciona el esquema; por eso el importador es un comando distinto.

## Goals / Non-Goals
**Goals:**
- Importar contenido de WordPress preservando slugs y URLs.
- Idempotencia: reejecutar no duplica ni degrada.
- Reutilizar el pipeline de contenido y las capas de acceso existentes.

**Non-Goals:**
- Dump SQL de MySQL, importación de comentarios y usuarios, plugins/temas, conversión perfecta de shortcodes, edición/procesado de imágenes más allá de copiar y dedup.

## Decisions
- **Fuente: WXR + carpeta `uploads/`** (no volcado SQL). Formato estándar, autocontenido y estable; el volcado SQL acopla al esquema interno y a la serialización PHP de WordPress. Alternativa descartada: parsear `mysqldump`.
- **Subcomando nuevo `import wordpress`**, no sobrecargar `migrate` (que ya significa migración de esquema). Alternativa descartada: `migrate wordpress` (ambigüedad).
- **Conversión HTML→Markdown** de `content:encoded` con una crate de HTML→Markdown, y después pipeline de skribo → `content_html`. Mantiene el invariante (Markdown editable, saneado, con gist/TOC). Se eliminan los comentarios de bloque de Gutenberg. Alternativa descartada: guardar el HTML crudo como `content_html` (rompe el invariante; `skribo reindex` lo perdería).
- **Parseo XML por streaming** con crate ligera. Alternativa descartada: DOM completo (más memoria).
- **Idempotencia por `posts.external_id`** con valor `wp:<post_id>`, e índice único parcial `WHERE external_id IS NOT NULL`. Alternativa descartada: dedup solo por `(post_type, slug)`.
- **Mapeo de tipos**: `post`→`post`, `page`→`page`; custom types vía `--map` (JSON); por defecto `post`.
- **Mapeo de estados**: `publish`→`published`; `draft`/`pending`/`future`/`private`→`draft`; `trash`/`auto-draft`/`inherit` se omiten. Se preserva `published_at` desde `wp:post_date`.
- **Medios por basename**: el WXR referencia URLs; se resuelve el fichero en `--media-dir` por su nombre y se deduplica por `sha256` contra `media_files`.
- **Redirects**: por cada ítem cuyo permalink de WordPress (`<link>`) difiera de la ruta canónica de skribo se inserta `redirects(from_path, to_path, 301)`; no se sobrescriben redirecciones existentes.
- **`--dry-run`**: analiza y reporta sin escribir.

## Risks / Trade-offs
- Conversión HTML→Markdown imperfecta (Gutenberg, shortcodes, tablas complejas) → mitigación: fixtures de prueba y follow-up documentado para shortcodes.
- Colisión de `slug` con contenido existente → no sobrescribir; reportar como `skipped` con motivo.
- Volumen elevado → escritura transaccional por lotes en `write_pool`; FTS5 se actualiza por triggers.
- WXR de versiones distintas de WordPress → parser tolerante a namespaces y campos ausentes.
- Resolución de medios dependiente de que el usuario aporte `uploads/` → si falta un fichero, el post se importa y se reporta el adjunto ausente.

## Migration Plan
1. Migración aditiva `posts.external_id` + índice único parcial (`NULL` permitido: no afecta a datos existentes).
2. Nuevo subcomando; sin cambios de rutas ni de configuración.
3. Rollback: la columna es aditiva; el import se ejecuta preferiblemente con `--dry-run` primero.

## Open Questions
- ¿Soportar además un dump SQL (`--format sql`)? Deferible.
- ¿Importar `series` desde plugins de WordPress? Deferible.
