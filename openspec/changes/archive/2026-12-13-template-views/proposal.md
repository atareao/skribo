# Proposal

## Why

La edición de plantillas ocurre en una sola pantalla con lista+editor inline, lo que mezcla contextos y no coincide con el patrón de Posts (lista / nuevo / editar por ruta). Se quiere una vista por plantilla con URL propia. Issue #75, plan `plans/PLAN-025.md`.

## What Changes

- Router: `templates` (lista), `templates/new` (crear), `templates/:name` (editar), ruta `new` declarada antes de `:name`.
- Componentes: `TemplatesList` (tabla + Nueva/Borrar), `TemplateNew` (nombre+source+crear→navega), `TemplateEdit` (editor completo por `:name` con preview/historial/reset/borrar/guard dirty).
- Sin cambios de backend/API.

## Impact

- Specs: `admin-shell`/`templates` (navegación UI).
- Code: `admin-ui/src/router.tsx`, reemplazo/refactor de `Templates.tsx` en páginas nuevas, tests.
