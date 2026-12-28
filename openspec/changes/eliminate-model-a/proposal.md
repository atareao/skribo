# OpenSpec Change Proposal: Eliminate Model A

## Why

El refactoring `series-episodes-refactor` (2026-12-18) fue **aditivo**: añadió las tablas `series`, `episodes`, `pages`, `comments` y el índice `episodes_fts` sin retirar el modelo anterior. El resultado es dos modelos de datos convientes:

- **Modelo A (legacy)**: tabla `posts` con 7 `post_type` (`post`, `page`, `tutorial`, `chapter`, `podcast`, `software`, `note`) + `podcast_episodes` + `software_profiles` + FTS `posts_fts`.
- **Modelo B (destino, ya implementado)**: `series` + `episodes` + `pages` + `comments` + `episodes_fts`, con repos `src/content/{series,episode,page,comment}_repo.rs`, API `src/api/{series,episodes,pages,comments}.rs`, plantillas `templates/{series,episode}.html` y admin-ui `Series/Episodes/Pages/Comments`.

El importador WXR (`src/import/*`) escribe SOLO en `posts` (Modelo A), y el backend arraceada doble escritura: rutas, búsqueda, sitemap, feeds, JSON-LD y MCP siguen los dos modelos a la vez. Deaker es un costo de mantenimiento, una fuente de inconsistencias y de superficie de tests; la decisión del usuario es **no migrar datos** — se re-importará todo de nuevo desde el WXR real de atareao.es — por tanto la estrategia es: **reescribir el importador a Modelo B, retirar Modelo A (backend+frontend) y una migración que DROPee las tablas legacy** (sin re-mapear datos).

## What Changes

1. **Importador → Modelo B**: reescribir `src/import/*` para parsear el WXR y escribir directamente en `series`/`episodes`/`pages` (con `external_id` por `wp:<post_id>`), manteniendo la preservación de slugs, redirecciones, medios, términos y el reporte de importación; los ítems se indexan en `episodes_fts`.
2. **Backend retirar Modelo A**:
   - Eliminar el enum `PostType` (`src/content/models.rs`) y el repo `posts` (`src/content/repos.rs`).
   - Retirar los handlers públicos legacy en `src/public/handlers.rs`: `post_detail`, `page_detail`, `note_detail`, `podcast_detail`, `software_detail`, `tutorial_index`, `chapter_detail`, `category_detail`, `tag_detail`; las rutas quedan en `series_detail`/`episode_detail_public`/`series_or_page_detail`.
   - Retirar las plantillas `templates/{detail,chapter,podcast,software,tutorial,taxonomy,home}.html` legacy (quedan las de Modelo B).
   - Actualizar consumidores: `src/mcp.rs` (tools sobre `series`/`episodes`), `src/public/sitemap.rs` (generación sobre Modelo B), `src/json_ld.rs` (tipado por `SeriesType`), búsqueda (`episodes_fts`).
3. **admin-ui retirar Modelo A**: eliminar las páginas `src/pages/{Posts,PostNew,PostEdit,PostEditor}.tsx` y el cliente `src/api/posts.ts`; quedan `admin_ui`/`admin_api` con series/episodes/pages/comments (ya implementados).
4. **Migración DROP legacy**: una migración SQLx que dropia las tablas `posts`, `podcast_episodes`, `software_profiles`, `terms`, `post_terms` y la tabla virtual `posts_fts` (sin re-mapear datos; los datos se re-importan con el importador nuevo).
5. **Spec/Doc**: actualizar `openspec/specs/` para eliminar las menciones a Modelo A; document en `docs/` la eliminación y la procedimiento de re-importación.

## Impact

### Specs afectadas
- `database` — REMOVED requisitos legacy (`posts`, 7 tipos, `podcast_episodes`, `software_profiles`, `posts_fts`); MODIFIED esquema inicial.
- `content-posts` — REMOVED (reemplazado por `episodes`/`series`).
- `admin-posts` — REMOVED (ya existe `admin_api`/`admin_ui` con series/episodes).
- `wordpress-migrator` — MODIFIED (importa a Modelo B).
- `public-ssr` / `public_handlers` — MODIFIED (rutas quedan sobre Modelo B).
- `full-text-search` — MODIFIED (`episodes_fts`).
- `sitemap-feeds`, `structured-data`, `mcp-server` — MODIFIED a Modelo B.
- `migration` — ADDED migración de drop legacy.

### Código afectado (NO editan, solo se lista)
- `src/content/models.rs`, `src/content/repos.rs`, `src/content/db.rs`, `src/api/posts.rs`
- `src/public/handlers.rs` (handlers legacy), `src/public/sitemap.rs`, `src/json_ld.rs`, `src/mcp.rs`
- Plantillas: `templates/{detail,chapter,podcast,software,tutorial,taxonomy,home}.html`
- admin-ui: `src/pages/{Posts,PostNew,PostEdit,PostEditor}.tsx`, `src/api/posts.ts`
- Importador: `src/import/*`
- Migraciones: nueva migración para DROP legacy.