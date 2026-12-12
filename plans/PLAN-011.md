# PLAN-011 — Configuración en pestañas verticales, alfabética y con ayuda contextual

- **Issue**: #41
- **OpenSpec change**: `admin-settings-ux` (delta sobre `admin-settings`)
- **Rama**: `feature/admin-settings-ux` (base `development`)
- **Estado**: EN CURSO

## Objetivo
Rediseñar `/admin/settings`: pestañas verticales por categoría, orden alfabético y, por campo, etiqueta amigable + tooltip. Solo frontend.

## Alcance
- Catálogo frontend de categorías y campos (etiqueta amigable + tooltip), con fallback a la clave.
- `Tabs` vertical con degradado responsive.
- Orden alfabético de pestañas y campos.
- Tooltips por campo.

## No-goals
- Backend/API, lógica de guardado, secretos y pruebas de integración.

## Dependencias
- Requiere `feature/admin-theme` (reutiliza `PageHeader`). Implementar sobre esa base una vez mergeada en `development`.

## Tareas (TDD)
Ver `openspec/changes/admin-settings-ux/tasks.md` (4 grupos).

## Verificación
- `cd admin-ui && npm run build` · `npm run lint` · `npx vitest run`.
- Auditoría `@react-reviewer` sin hallazgos abiertos.

## Checklist de cierre
- [ ] Tests y build verdes
- [ ] Auditoría `@react-reviewer` aprobada
- [ ] `docs/admin-panel.md` actualizado
- [ ] PR a `development` (cierra #41)
- [ ] Renombrar a `plans/PLAN-011-ARCHIVED.md`
