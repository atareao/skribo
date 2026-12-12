# PLAN-013 — Espaciado consistente de campos en el panel

- **Issue**: #45
- **OpenSpec change**: `admin-spacing` (delta sobre `admin-theme`)
- **Rama**: `feature/admin-spacing` (base `development`)
- **Estado**: EN CURSO

## Objetivo
Dar un espaciado consistente a los campos del panel: etiquetas separadas de sus controles, separación uniforme entre campos y padding de página coherente; sustituir colores hardcodeados por tokens. Solo frontend.

## Alcance
- Componente compartido `FormField` (etiqueta + tooltip + control) con espaciado por tokens.
- Migrar `Settings`, `PostEditor`, `Media`.
- Padding de página/secciones coherente.

## No-goals
- Backend/API y lógica/comportamiento (solo presentación).

## Dependencias
- Requiere `feature/post-editor-ux` (toca `PostEditor.tsx`). Implementar sobre `development` una vez mergeado el editor.

## Tareas (TDD)
Ver `openspec/changes/admin-spacing/tasks.md` (4 grupos).

## Verificación
- `cd admin-ui && npm run build` · `npm run lint` (0 problems) · `npx vitest run`.
- Auditoría `@react-reviewer` sin hallazgos abiertos.

## Checklist de cierre
- [ ] Tests y build verdes
- [ ] Auditoría `@react-reviewer` aprobada
- [ ] `docs/admin-panel.md` actualizado
- [ ] PR a `development` (cierra #45)
- [ ] Renombrar a `plans/PLAN-013-ARCHIVED.md`