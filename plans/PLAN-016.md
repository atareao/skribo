# PLAN-016 — SEO por contenido (campos por post)

- **Issue:** #55 (https://github.com/atareao/skribo/issues/55)
- **Change OpenSpec:** `openspec/changes/post-seo-fields/` (deltas sobre `content-posts`, `admin-posts`, `structured-data`)
- **Rama:** `feature/post-seo-fields`
- **Estado:** OpenSpec redactado — pendiente de aprobación para TDD
- **Docs:** `docs/seo.md` (nuevo)

## Objetivo
Permitir sobrescribir el SEO por contenido (meta título/descripción, canonical, OpenGraph, og:image, noindex, focus keyword) desde el panel, con fallback al comportamiento derivado actual. Retrocompatible: sin overrides, el HTML emitido es idéntico.

## Estado actual (diagnóstico)
- La tabla `posts` (`migrations/0001_init.sql:17`) NO tiene columnas SEO.
- El editor (`admin-ui/src/pages/PostEditor.tsx`) no expone campos SEO.
- Todo el SEO por página se deriva en el render: `<title>` de `post.title` + `site_name` (`templates/base.html:6`), description de `summary` (`src/public/handlers.rs:94` `description_for`, `:239`), canonical de la ruta (`src/public/seo.rs:92` `canonical_for`), og:* de title/summary/type (`handlers.rs:291-292`, `seo.rs:305`), og:image de la imagen destacada (`handlers.rs:248`).
- Solo el SEO global (`site_title`/`site_description`/`site_url`) es editable (`Settings → General`).

## Alcance
- **BD** (`migrations/0005_post_seo.sql`): columnas en `posts`: `meta_title`, `meta_description`, `canonical_url`, `og_title`, `og_description`, `og_image_id` (FK `media_files`, ON DELETE SET NULL), `robots_noindex` (0/1), `focus_keyword`.
- **Backend:** campos en `Post`/`NewPost`/`AdminPostResponse` (`src/content/models.rs`); persistencia (`src/content/db.rs`: `POST_COLUMNS`, `row_to_post`, `create_post`, `update_post`); API (`src/api/posts.rs`); render con precedencia override→derivado (`src/public/handlers.rs`, `templates/base.html`) y `robots` meta.
- **Frontend:** sección SEO en `PostEditor.tsx` + tipos en `types/content.ts`.
- **Tests:** Rust (db + render/precedencia/retrocompat) y frontend (editor).

## No-goals (van a otras fases)
- Gestión de redirecciones (#2), `robots.txt`/verificación/analytics (#3), preview SERP/social avanzada (follow-up).

## Metodología
Issue (#55) → change OpenSpec → spec (aprobada) → TDD RED→GREEN→REFACTOR → auditoría (`@rust-reviewer` + `@react-reviewer`) → `openspec archive` → PR a `development`.

## Tareas
1. RED: tests Rust (mapeo y persistencia SEO; precedencia en render; retrocompat) y frontend (sección SEO). Rojos.
2. GREEN: migración 0005; modelo; repositorio; API; render + `robots`; editor. Gates verdes.
3. REFACTOR: helper único de precedencia; sin duplicar ramas.
4. Cierre: auditorías, `docs/seo.md`, `openspec archive`.

## Criterios de aceptación
- Sin campos SEO, HTML idéntico al actual (retrocompatible).
- Con overrides, `<title>`, meta description, canonical, og:*, og:image y `robots` reflejan el override.
- El editor envía y precarga los campos; contadores de caracteres.
- Gates verdes: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run`, `npx tsc --noEmit`, `npm run lint`.
