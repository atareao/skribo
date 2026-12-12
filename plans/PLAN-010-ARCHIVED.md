# PLAN-010 — Tema profesional del panel admin (verde/teal, claro/oscuro)

- **Issue**: #40
- **OpenSpec change**: `admin-theme` (capability nueva `admin-theme`)
- **Rama**: `feature/admin-theme` (base `development`)
- **Estado**: COMPLETADO (PR #42 mergeado)

## Objetivo
Dar al panel `/admin` (React 19 + Ant Design v6) un aspecto profesional: tema de marca verde/teal, modo claro/oscuro conmutable y persistido, shell con identidad (header/menú/dropdown/breadcrumbs) y encabezados de página consistentes. Solo frontend; sin cambios en backend.

## Alcance
- Tokens de marca y `ConfigProvider theme` (claro/oscuro).
- Conmutador de tema persistido en `localStorage`.
- Shell rediseñado (header, menú con iconos, sección activa, dropdown de usuario, breadcrumbs, footer).
- `PageHeader` común en Dashboard/Posts/Medios/Settings.
- Login y Setup Wizard con identidad de marca.
- Mobile-First y accesibilidad.

## No-goals
- Lógica de negocio, endpoints nuevos, i18n, cambios en Rust.

## Tareas (TDD)
Ver `openspec/changes/admin-theme/tasks.md` (7 grupos).

## Verificación
- `cd admin-ui && npm run build` (oráculo) · `npm run lint` · `npx vitest run`.
- Auditoría `@react-reviewer` sin hallazgos abiertos.

## Entregables
- `docs/admin-panel.md` actualizado.

## Checklist de cierre
- [ ] Tests y build verdes
- [ ] Auditoría `@react-reviewer` aprobada
- [ ] `docs/admin-panel.md` actualizado
- [ ] PR a `development` (cierra #40)
- [ ] Renombrar a `plans/PLAN-010-ARCHIVED.md`
