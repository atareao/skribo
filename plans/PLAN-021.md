# PLAN-021 — Pulido UI admin (sidebar/topbar/migas/acciones/posts/versión)

- **Issue:** #66 (https://github.com/atareao/skribo/issues/66)
- **Rama:** `feature/admin-ui-polish`
- **Estado:** pendiente de aprobación

## Objetivo
Simplificar el panel: sin barra superior ni migas/títulos redundantes; sidebar colapsable; acciones Borrar/Mostrar en Posts; versión visible en sidebar.

## Alcance
1. **Quitar barra superior (Header)**. Mover controles al sidebar:
   - Desktop: Sider colapsable (AntD `collapsible`), brand arriba, menú, y en la zona inferior toggle tema + menú usuario (email/logout).
   - Móvil: sin Header; botón `MenuOutlined` en el área de contenido (arriba) abre Drawer (que ya existe) con menú + controles + versión.
2. **Sidebar colapsable** en escritorio; estado colapsado local (no persistido, o persistido en localStorage si es trivial).
3. **Quitar migas de pan y títulos redundantes**:
   - Eliminar `Breadcrumb` de `AdminLayout`.
   - Rehacer `PageHeader` para que solo muestre `extra` (acciones) y opcional `description` cuando aporte; eliminar uso de `title` redundante en páginas (Dashboard/Posts/Settings/Media/Redirects/PostEditor). Mantener acciones (Nuevo, Guardar, Subir, filtros).
4. **Posts: acciones Borrar y Mostrar**:
   - `Mostrar`: abre URL pública en nueva pestaña según `post_type+slug` (`/post|page|note|podcast|software|tutorial/{slug}/`). Para `chapter` (sin tutorial slug en listado) no mostrar acción.
   - `Borrar`: confirmación (Popconfirm/Modal) + `DELETE /api/admin/posts/{id}` + refresco listado.
5. **Versión en sidebar**: mostrar `v{version}` (inyectada desde `admin-ui/package.json` vía `define` en Vite) en el pie del Sider/Drawer. Quitar footer "Skribo · panel de administración" del content.
6. **Menor (follow-up previo):** `isMultilineSetting` recibe `SettingValue` (uniforme) y usa Set explícito `MULTILINE_KEYS`.

## No-goals
- No cambiar backend/rutas API.
- No rediseñar páginas más allá de quitar redundancias.

## Metodología
Issue (#66) → TDD/actualización tests UI afectados → @react-reviewer → PR.

## Criterios de aceptación
- Sin Header superior; tema/logout accesibles.
- Sidebar colapsable (desktop) y drawer (móvil) funcional.
- Sin breadcrumbs ni títulos redundantes; acciones visibles.
- Posts: borrar funciona (confirmación) y mostrar abre URL pública correcta.
- Versión visible en sidebar.
- vitest/tsc/lint/build verdes; sin regresiones a11y.