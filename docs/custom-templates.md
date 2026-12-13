# Plantillas ad-hoc (crear/borrar)

Creación y borrado de plantillas no embebidas desde `/admin/templates`, para tener una plantilla propia para un artículo o landing concreta sin recompilar el binario. Issue #73 · Plan `plans/PLAN-024-ARCHIVED.md`. Detalle de funcionamiento en `docs/template-editor.md` § «Plantillas ad-hoc».

## Ficheros implicados

- `src/api/templates.rs` — `POST /` (crear) y `DELETE /{name}` (solo ad-hoc).
- `src/content/templates.rs` — `create_custom_template`/`delete_custom_template`, campos `is_default/is_custom/selectable`.
- `src/public/templates.rs` — validación de nombre, carga de ad-hoc en `TemplateStore` (fixpoint multipasada), `is_selectable`.
- `src/api/posts.rs` / `src/mcp.rs` — una ad-hoc existente es `template_name` válido.
- `admin-ui/src/pages/Templates.tsx` — botón «Nueva», Borrar (deshabilitado en default), badges; `admin-ui/src/api/templates.ts` — create/delete sin depender del body 201 (`TemplateVersion`).

## Decisiones

- Sin cambio de esquema: ad-hoc = fila en BD cuyo nombre no es embebido; las embebidas quedan protegidas (DELETE 403, reset solo en ellas).
- Crear valida el entorno candidato completo (incluida la nueva) antes de persistir; duplicado con source inválido responde 409 (check dentro del lock de mutación).
- Borrar es destructivo (filas + versiones); el render de contenidos que la usaban cae a `detail.html`.
