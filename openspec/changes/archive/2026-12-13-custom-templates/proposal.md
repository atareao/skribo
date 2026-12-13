# Proposal

## Why

La allowlist cerrada de plantillas (10 embebidas) impide tener una plantilla propia para un artículo o landing concreta sin recompilar el binario. Se necesita creación/borrado de plantillas ad-hoc desde el panel, con las embebidas protegidas como default. Issue #73, plan `plans/PLAN-024.md`.

## What Changes

- **Crear**: `POST /api/admin/templates {name, source}` con validación de nombre (`*.html` kebab), 409 si duplica embebida/existente, validación de entorno candidato antes de persistir (v1 + reload).
- **Borrar**: `DELETE /api/admin/templates/{name}` solo para ad-hoc (no embebidas → 403); elimina versiones y recarga el store. Los posts que la usaban caen a `detail.html` con warn.
- **API**: listado/detalle exponen `is_default`, `is_custom`, `selectable`. PUT/preview/versions/restore aceptan ad-hoc existentes; `reset` en ad-hoc → 400.
- **Posts**: una ad-hoc existente es seleccionable en el selector de plantilla (misma validación REST/MCP ampliada).
- **UI**: botón «Nueva» (modal nombre→editor), Borrar deshabilitado en default con Popconfirm en ad-hoc, badge custom, selector del editor filtrando por `selectable`.

## Impact

- Affected specs: `templates` (crear/borrar/ad-hoc), `post-template` (seleccionable ampliado).
- Code: `src/public/templates.rs`, `src/content/templates.rs`, `src/api/templates.rs`, `src/api/posts.rs`, `src/mcp.rs`; `admin-ui` (`Templates.tsx`, `TemplateSection.tsx`, cliente de templates).
