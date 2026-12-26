# OpenSpec Change Proposal: Import WXR Comments y CPTs con Nombres Reales

**Issue:** #114  
**Fecha:** 2026-12-25  
**Contexto:** El importador WXR actual (`src/import/wxr.rs`) tiene desajustes con la BD real de WordPress atareao.es: los CPTs usan nombres otros que el código espera (`capitulo` y `aplicacion` vs `"chapter"` y `"aplicaciones"`), y los comentarios no parsean del WXR.

## Why

El código actual espera CPTs con nombres en plural ("chapter" y "aplicaciones") mas la BD WordPress atareao.es los singular ("capitulo" y "aplicacion"). Adentr `capitulo` los `post_parent=0` (no resuelve el tutorial padre por jerarquía), y el WXR se parsea sin comentarios (`<wp:comment>` se omite enteros de la importación). Adentr idempotencia para reejecutar la importación sin duplicar episodios ni comentarios ya importados.

## What Changes

1. **Parsear `<wp:comment>` del WXR**: añadir el struct `WxrComment` con campos `comment_id`, `post_id`, `author`, `author_email`, `author_url`, `content`, `comment_parent` (para hilos), `status` (`approve`/`pending`/`spam`), `date_created`; mapear `approve` → `approved`, `trash` → omitir.
2. **Corregir los mapeo de CPTs**: 
   - `series_for_item()` debe mapear `aplicacion` → serie `aplicaciones` (type `show`).
   - `series_for_item()` debe mapear `capitulo` → episodio del tutorial padre (por jerarquía `wp:post_parent`), no a serie propia.
   - Resolver la jerarquía `capitulo → tutorial` por slug cuando `post_parent=0` (busca del ítem padre con slug resuelto por `post_id`).
3. **Importar comentarios al episodio correspondiente**: persist comments en la tabla `comments`, FK `episode_id` derivado del `wp:post_id` del ítem commentado; idempotencia por `(episode_id, author_name, created_at)` o por `id` externo (si se expone `wp:comment_id`).
4. **Idempotencia al reimportar**: no duplicar episodios (por `slug`+`series_id` ya resuelve por `AlreadyImported` en `persist.rs`) ni comentarios (por `external_id` WP comment ID si se expone, o por `episode_id`+`(author_name, created_at)` si no).
5. **Reporte**: el `BatchReport` del `persist.rs` debe extender con `comments_created` y `comments_skipped`.

## Impact

### Specs afectadas
- `wordpress-migrator` — MODIFIED: 
  - Parsear `<wp:comment>` del WXR con struct `WxrComment`.
  - Mapear `capitulo` y `aplicacion` (nombres reales del BD).
  - Persist comments en `comments`, idempotencia.
- `database` — sin cambios (la tabla `comments` ya existe con la migración `20261216000000_series_episodes_refactor.up.sql`).

### Código afectado (NO editan, solo se lista)
- `src/import/wxr.rs` — añadir `WxrComment` struct, parsear `<wp:comment>` en `WxrItemBuilder`, corregir `series_for_item()` para `capitulo`/`aplicacion`.
- `src/import/mod.rs` — extender `WxrItem` con `comments: Vec<WxrComment>`.
- `src/import/persist.rs` — function `persist_comments()` que inserta en `comments` por episodio, idempotencia por WP comment ID.
- `src/import/run.rs` — extender el reporte (`BatchReport`) para comentarios.
- `src/models/comment.rs` — sin cambios (la struct `Comment` ya está).

## Referencias

- Issue #114: importar el WXR completo de atareao.es.
- BD real: CPTs `podcast`, `software`, `aplicacion`, `tutorial`, `capitulo` (singulares).
- BD real: `capitulo` los `post_parent=0` (resolvers por slug del tutorial).
- BD real: 10098 comentarios approved, 11 en trash.
- BD real: 859 podcast ya importados (idempotencia obligada).
- Tabla `comments` esquema (migración `20261216000000_series_episodes_refactor.up.sql`):
  - `episode_id INTEGER REFERENCES episodes(id)`
  - `parent_id INTEGER REFERENCES comments(id)` (hilos)
  - `author_name TEXT NOT NULL`
  - `author_email TEXT`, `author_url TEXT`
  - `content_md TEXT NOT NULL`, `content_html TEXT NOT NULL`
  - `status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'spam'))`
  - `mastodon_url`, `mastodon_account`, `ip_hash`, `user_agent`
  - `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`