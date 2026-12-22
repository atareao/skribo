# Tasks

## 1. RED
- [x] 1.1 Tests lista: render, Nueva→/templates/new, Editar→/templates/:name, Borrar deshabilitado en default.
- [x] 1.2 Tests edición: carga por :name, guardar, preview, restore/reset/borrar según tipo, guard dirty, 404.
- [x] 1.3 Tests nueva: validación nombre, crear→navega a /templates/:name.

## 2. GREEN
- [x] 2.1 Router: templates/templates/new/templates/:name (new antes de :name).
- [x] 2.2 TemplatesList + TemplateNew + TemplateEdit (o form compartido mínimo), reutilizando api/templates.

## 3. REFACTOR / gates
- [x] 3.1 vitest (templates + regresión PostEditor), tsc, lint, build.

## 4. Cierre
- [x] 4.1 Actualizar docs/template-editor.md, archive, renombrar PLAN-025, PR.
