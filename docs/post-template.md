# Plantilla por post (`template_name`)

Permite que un `post`/`page`/`note` use una plantilla de detalle concreta en vez de la genérica `detail.html` (p. ej. una página «Contacto» o «Sobre mí» con HTML propio). Issue #71 · Plan `plans/PLAN-023.md`.Depende del editor de plantillas (`docs/template-editor.md`).

## Qué es

Campo opcional `template_name` en `posts` + selector «Plantilla» en el editor de posts. `NULL` (opción «Automática») = plantilla por defecto del tipo (`detail.html` para post/page/note), comportamiento idéntico al anterior a esta feature.

## Ficheros implicados

- `migrations/0007_post_template.sql` — `posts.template_name TEXT` nullable.
- `src/content/models.rs` — `Post.template_name` / `NewPost.template_name` (`Option<String>`).
- `src/content/db.rs` — persistencia (normaliza vacío/espacios a NULL) y columnas.
- `src/api/posts.rs` — validación: subconjunto seleccionable + solo tipos post/page/note (400 en caso contrario).
- `src/public/templates.rs` — `SELECTABLE_DETAIL_TEMPLATES` / `is_selectable_template`.
- `src/public/handlers.rs` — `resolve_effective_template` en `detail_response` (fallback a `detail.html` + `warn!` si no resuelve).
- `src/mcp.rs` — `template_name` opcional en la entrada MCP con la misma validación.
- `src/import/persist.rs` — el import WXR no transporta plantilla (inserta NULL explícito).
- `admin-ui/src/components/post-editor/TemplateSection.tsx` (+ `SELECTABLE_DETAIL_TEMPLATE_NAMES` en `postEditorDraft.ts`), `PostEditor.tsx`, `usePostEditorState.ts`, tipos en `admin-ui/src/types/content.ts`.

## Cómo funciona

1. En el editor (solo tipos post/page/note) el selector «Plantilla» lista las plantillas de detalle seleccionables desde `GET /api/admin/templates` — `detail.html`, `podcast.html`, `software.html`, `tutorial.html`, `chapter.html` — más «Automática (por defecto)». Una selección guardada fuera del subconjunto se conserva y se muestra marcada «(guardada)».
2. Al guardar, `template_name` viaja en el payload de create/update (`null` = automática) y se restaura desde el borrador local. Cambiar el tipo a podcast/tutorial/chapter/software limpia el valor (no se persiste nada invisible).
3. La API (REST y MCP) rechaza con 400 un nombre fuera del subconjunto seleccionable y un `template_name` no vacío en tipos distintos de post/page/note. Vacío/espacios se normaliza a NULL.
4. En el render público, `detail_response` usa la plantilla declarada si existe en el entorno vigente del `TemplateStore` (incluye overrides publicados en el editor de plantillas); si ya no resuelve, cae a `detail.html` y loguea `warn!`.

## Decisiones

- **Subconjunto de detalle, no toda la allowlist:** `base/home/search/taxonomy/404` no son render de un contenido; ofrecerlas producía páginas rotas válidas para la API.
- **Solo post/page/note:** podcast/software/tutorial/chapter tienen sus propios handlers con plantilla fija; declarar `template_name` en ellos sería un valor silenciosamente ignorado, así que se rechaza.
- **Fallback seguro en render:** nunca error público por una plantilla declarada que desapareció; el defecto es `detail.html` con el mismo contexto/SEO.

## Follow-ups

- Cablear la resolución también en los handlers de podcast/software/tutorial/chapter si se desea plantilla por contenido en esos tipos.
- Plantillas por slug automáticas (`page--contacto.html`) como alternativa sin tocar cada post.
