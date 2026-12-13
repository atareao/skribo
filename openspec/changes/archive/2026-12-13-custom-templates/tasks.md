# Tasks

## 1. RED
- [x] 1.1 Backend: crear ad-hoc (lista/preview/post la usa), nombre inválido 400, duplicado 409, DELETE ad-hoc (fallback en post), DELETE default 403, reset ad-hoc 400, PUT-preview-restore ad-hoc. Selectable: ad-hoc aceptada en posts REST/MCP.
- [x] 1.2 Frontend: botón Nueva (modal→crear→editor), Borrar deshabilitado en default y con confirm en ad-hoc, badge custom, selector del editor ofrece la ad-hoc (por flag selectable).

## 2. GREEN
- [x] 2.1 Repo/API: POST/DELETE, campos is_default/is_custom/selectable, reset 400 en ad-hoc, PUT/preview por existencia.
- [x] 2.2 TemplateStore: carga ad-hoc vigentes con fallback ante corrupta; selectable = subconjunto ∪ ad-hoc.
- [x] 2.3 Validación posts REST/MCP con el criterio ampliado.
- [x] 2.4 UI Templates (Nueva/Borrar/badge) + cliente; filtro por selectable en TemplateSection.

## 3. REFACTOR / gates
- [x] 3.1 cargo test/clippy/fmt (+check mcp); vitest/tsc/lint/build.

## 4. Cierre
- [x] 4.1 Actualizar docs/template-editor.md, auditorías, marcar tareas, archive change, renombrar PLAN-024 a PLAN-024-ARCHIVED, PR a development.
