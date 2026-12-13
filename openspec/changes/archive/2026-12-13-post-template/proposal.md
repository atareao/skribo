# Proposal

## Why

Hoy `post`/`page`/`note` comparten siempre `detail.html` (`detail_response` hardcodea el nombre), así que páginas como Contacto o Sobre mí no pueden tener una plantilla propia. Con el editor de plantillas (#69) ya disponible, falta el vínculo contenido→plantilla. Issue #71, plan `plans/PLAN-023.md`.

## What Changes

- **Datos**: migración `0007_post_template.sql` añade `posts.template_name TEXT` nullable (NULL = por defecto del tipo).
- **Modelo/API**: `Post.template_name` y `NewPost.template_name`; la API valida que, si viene, esté en la allowlist de plantillas (400 si no).
- **Render**: `detail_response` usa `post.template_name` si resuelve en el `TemplateStore` vigente; si no resuelve, fallback a `detail.html` con `warn!`. Con NULL no cambia el comportamiento.
- **Editor**: selector «Plantilla» en el editor de posts (sección nueva, opciones desde `GET /api/admin/templates` + «Automática» = null), integrado en el draft/dirty existente.

## Impact

- Specs: `templates` (resolución por contenido), `content-posts` (campo nuevo), `admin-posts` (selector).
- Código: migración 0007, `src/content/models.rs`, repo/API de posts, `src/public/handlers.rs` (`detail_response`), `admin-ui` (tipo, draft, `TemplateSection.tsx`, `PostEditor.tsx`).
