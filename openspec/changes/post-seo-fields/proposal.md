# Proposal: SEO por contenido (campos por post)

## Why
Hoy el SEO por contenido es 100% **derivado** en el render: no hay columnas SEO en `posts` ni campos en el editor. Solo el SEO global (`site_title`/`site_description`/`site_url`) es editable. Se necesita poder **sobrescribir** por página el meta título/descripción, canonical, OpenGraph y `noindex`, manteniendo el fallback a los valores derivados.

## What Changes
- **BD** (`migrations/0005_post_seo.sql`): nuevas columnas en `posts`: `meta_title`, `meta_description`, `canonical_url`, `og_title`, `og_description`, `og_image_id` (FK `media_files`), `robots_noindex` (0/1), `focus_keyword`.
- **Modelo Rust** (`src/content/models.rs`): nuevos campos en `Post`, `NewPost` y (por `#[serde(flatten)]`) `AdminPostResponse`.
- **Persistencia** (`src/content/db.rs`): `POST_COLUMNS`, `row_to_post`, `create_post`, `update_post`.
- **API admin** (`src/api/posts.rs`): aceptar y devolver los campos (create/update/get).
- **Render público** (`src/public/handlers.rs`, `src/public/seo.rs`, `templates/base.html`): precedencia **override → derivado** para title/description/canonical/og:*; `og:image` de `og_image_id` con fallback a imagen destacada; `<meta name="robots">` solo cuando `noindex`.
- **Editor** (`admin-ui/src/pages/PostEditor.tsx` + `types/content.ts`): sección **SEO** con contadores y carga de imagen OG.

## Capabilities

### Modified Capabilities
- `content-posts`: `posts` incorpora campos SEO opcionales y la API admin los acepta/devuelve.
- `structured-data`: canonical y OpenGraph/Twitter pasan a respetar el override por post; se añade el meta `robots` (`noindex`).

### Added Capabilities
- `admin-posts`: nueva sección SEO en el editor.

## Impact
- `migrations/0005_post_seo.sql` (nueva), `src/content/models.rs`, `src/content/db.rs`, `src/api/posts.rs`, `src/public/handlers.rs`, `src/public/seo.rs`, `templates/base.html`, `admin-ui/src/pages/PostEditor.tsx`, `admin-ui/src/types/content.ts`.
- Tests: `src/content/db.rs`, `src/public/handlers.rs` (o `tests/`), `admin-ui/src/pages/PostEditor*.test.tsx`.
- Retrocompatible: sin overrides, HTML idéntico al actual.
- `docs/seo.md` (nuevo).
