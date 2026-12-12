# PLAN-012 — Rediseño UX del editor de posts

- **Issue**: #43
- **OpenSpec change**: `post-editor-ux` (delta sobre `admin-posts`)
- **Rama**: `feature/post-editor-ux` (base `development`)
- **Estado**: EN CURSO

## Objetivo
Rediseñar la vista «Editar Post» para hacerla práctica al escribir: dos columnas con sidebar de ajustes, editor Markdown con toolbar/atajos/vista dividida, barra de acciones sticky y autoguardado local. Solo frontend.

## Alcance
- Layout dos columnas + sidebar (pestañas en móvil).
- `MarkdownToolbar` + atajos Ctrl/Cmd+B/I/K + vista Editar/Previa/Dividido.
- Barra sticky con guardar, cambios sin guardar y recuento de palabras.
- Autoguardado local (`localStorage`) del borrador, con recuperación y descarte.

## No-goals
- Backend/API, serialización y manejo de errores 409/400/404.
- WYSIWYG ni dependencias pesadas de edición sin decisión explícita.

## Dependencias
- Requiere `feature/admin-theme` (ya mergeada: `PageHeader`, tokens, shell). Implementar sobre `development`.

## Tareas (TDD)
Ver `openspec/changes/post-editor-ux/tasks.md` (5 grupos).

## Verificación
- `cd admin-ui && npm run build` · `npm run lint` (0 problems) · `npx vitest run`.
- Auditoría `@react-reviewer` sin hallazgos abiertos.

## Checklist de cierre
- [ ] Tests y build verdes
- [ ] Auditoría `@react-reviewer` aprobada
- [ ] `docs/admin-panel.md` actualizado
- [ ] PR a `development` (cierra #43)
- [ ] Renombrar a `plans/PLAN-012-ARCHIVED.md`