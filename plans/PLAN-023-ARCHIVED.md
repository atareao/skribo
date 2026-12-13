# PLAN-023 — Campo `template` en el post + selector en el editor

- **Issue:** #71 (feat(posts): campo template por post + selector en editor). Sigue a #69/#70 (editor de plantillas).
- **Rama:** `feature/post-template` desde `development`.
- **Motivación:** hoy `post`/`page`/`note` comparten `detail.html` en `detail_response` (`src/public/handlers.rs:375-385`); no se puede dar una plantilla propia a p. ej. Contacto o Sobre mí.

## Estado actual verificado

- `Post` y `NewPost` en `src/content/models.rs` (sin campo template). Migraciones sqlx hasta `0006_templates.sql`.
- `detail_response(state, post_type, slug, template, path)` recibe la plantilla hardcodeada `"detail.html"` para post/page/note.
- `TemplateStore` (src/public/templates.rs) con allowlist cerrada de 10 embebidas y API `GET /api/admin/templates` (lista con estado).
- Editor: `admin-ui/src/pages/PostEditor.tsx` + secciones en `admin-ui/src/components/post-editor/` (`SeoSection.tsx` como patrón, `postEditorDraft.ts`), hook `usePostEditorState`, tipos en `admin-ui/src/types/`, cliente API en `admin-ui/src/api/`.

## Diseño

### Datos / backend

- Migración `0007_post_template.sql`: `ALTER TABLE posts ADD COLUMN template_name TEXT` (nullable; NULL = plantilla por defecto del tipo). Sin FK (las plantillas viven en TemplateStore/BD con allowlist).
- `Post.template_name: Option<String>` y `NewPost.template_name: Option<String>` (`#[serde(default)]`, `skip_serializing_if = "Option::is_none"` en Post): se persiste en create/update (mismo camino que campos SEO).
- Validación en la API de posts: si viene no-null, debe estar en la allowlist de `TemplateStore`/embebidas; si no, 400 claro. Vacío/`null` = sin override.
- Render: `detail_response` resuelve `post.template_name` → si existe en el entorno vigente, esa; si falta en el entorno (override borrado, nombre ya no válido), fallback a la plantilla por defecto del tipo y `warn!`. post/page/note por defecto siguen en `detail.html`. Sin cambio de comportamiento con `template_name` NULL (retrocompatible con tests existentes).
- Decisión a fijar en el spec: si el selector ofrece solo plantillas "de detalle" (detail, podcast, software, tutorial, chapter, base no...) o las 10 allowlist. Recomendado v2: ofrecer las allowlist completas pero documentar que home/taxonomy/search/404/base no son render de detalle; **no** restringir en backend más allá de la allowlist (flexibilidad), dejando la curación a la UI si se quiere.

### Frontend

- Nuevo campo en el draft (`postEditorDraft.ts`) + tipo TS (`template_name?: string | null`).
- Selector "Plantilla" en el editor (nueva sección `TemplateSection.tsx` siguiendo `SeoSection`): opciones = `GET /api/admin/templates` (nombre + badge si modificada) + opción por defecto ("Automática (por defecto)" = null). Al guardar, viaja en el payload de create/update.
-_dirty/draft: integrado en el mecanismo existente (usePostEditorState/draft autosave), sin guard nuevo.

### Tests (TDD)

Backend RED: migración/modelo (round-trip create→get con template_name), API 400 con nombre fuera de allowlist, render con template_name válido usa esa plantilla, render con nombre inexistente cae a detail.html con warn, NULL no cambia nada. Frontend RED: selector renderiza opciones del endpoint, guardar incluye template_name, draft restaura la selección.

## Tareas

1. [ ] OpenSpec change `post-template` aprobado.
2. [ ] RED backend (modelo/API/render) + RED frontend (selector/draft).
3. [ ] GREEN: migración 0007, modelo, validación, resolución en detail_response; sección UI + cliente.
4. [ ] REFACTOR/gates: cargo test/clippy/fmt; vitest/tsc/lint/build.
5. [ ] Docs: sección v2 en docs/template-editor.md o docs/post-template.md; auditorías rust/react reviewer.
6. [ ] Cierre: tasks, archive change, renombrar plan a PLAN-023-ARCHIVED, PR a development.

## Fuera de alcance

- Plantillas por slug automáticas (`page--contacto.html`), publicar plantillas nuevas desde el editor de posts, cambios en sitemap/feeds/SEO por plantilla.
