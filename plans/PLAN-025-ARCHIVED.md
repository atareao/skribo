# PLAN-025 — Vistas propias para el editor de plantillas

- **Issue:** #75 (feat(templates): editor en vista propia (lista /templates, nueva y editar :name)).
- **Rama:** `feature/template-views` desde `development`.
- **Motivación:** `/admin/templates` hoy mezcla lista + editor inline en la misma página. Se quiere el mismo patrón que Posts: lista, nueva y editar como vistas/rutas separadas.

## Estado actual verificado

- Router (`admin-ui/src/router.tsx`): Posts tiene `posts` (lista), `posts/new` (`PostNew`), `posts/:id/edit` (`PostEdit`) con `PostEditor` compartido. Templates tiene una sola ruta `templates` → `Templates.tsx`.
- `Templates.tsx`: contiene lista + selección + editor + preview + historial + reset + borrar + creación modal en una sola pantalla (estado local `detail/source/dirty/...`).
- API/cliente ya soporta lista/detalle/create/update/preview/versions/restore/reset/delete (`admin-ui/src/api/templates.ts`).
- Guard de navegación: `useBlocker` + `useUnsavedChangesWarning` (patrón PostEditor / Templates actual).

## Diseño

### Rutas (router.tsx)

- `templates` → `TemplatesList.tsx` (lista).
- `templates/new` → `TemplateNew.tsx` (crear). **Antes** de `:name` para no colisionar.
- `templates/:name` → `TemplateEdit.tsx` (editar). `:name` es un segmento (incluye `.html`; React Router lo captura como un segmento de path). «new» no acaba en `.html`, pero por claridad se declara la ruta `new` antes.

### Componentes

- `admin-ui/src/pages/TemplatesList.tsx`: tabla/lista (nombre, default/ad-hoc, modificada, versión, actualizada, acciones). Botón «Nueva» → navega a `/admin/templates/new`. «Editar» → `/admin/templates/${encodeURIComponent(name)}` (o el name directo, es un segmento). Borrar con Popconfirm solo ad-hoc (deshabilitado en default). Reutiliza carga vía `listTemplates()`.
- `admin-ui/src/pages/TemplateNew.tsx`: vista de creación. Campo nombre (`.html` kebab, validación cliente) + editor de source (textarea) + preview (reusa endpoint preview por nombre aún no creado: se usa POST preview con nombre elegido solo tras crear, o se hace preview "local" no persistido llamando a un nombre temporal no válido — **decisión**: para crear, pedir nombre + source y al Guardar hace POST create; preview antes de crear: deshabilitar o mostrar aviso "guarda para previsualizar" / alternativamente permitir preview usando endpoint de preview con un nombre embebido elegido como base no aplica. **Decisión recomendada:** en "Nueva" mostrar nombre + source + Guardar; sin preview real hasta creada (o preview solo tras guardar). Mantener simple y honesto; la preview completa vive en la vista de edición. Guard de cambios sin guardar.
- `admin-ui/src/pages/TemplateEdit.tsx`: vista de edición a página completa para `useParams().name`. Carga detalle+versiones; editor source + botón Guardar; Preview (POST preview) con iframe sandbox; historial + restaurar; Reset (solo default, deshabilitado en ad-hoc); Borrar (solo ad-hoc, con confirm, luego navega a lista). Guard `useBlocker`/`beforeunload` cuando dirty. Manejo de 404 (plantilla no existe) con mensaje y enlace a lista.
- `admin-ui/src/components/template-editor/TemplateEditorForm.tsx` (opcional, solo si reduce duplicación real entre New/Edit): formulario+preview compartido. No sobre-abstraer: New y Edit pueden compartir un bloque pequeño si queda claro.

### Comportamiento

- «Nueva» crea por POST y navega a `/admin/templates/${name}`.
- Borrar en edición (ad-hoc) navega a `/admin/templates` tras éxito.
- Sin estado de "plantilla seleccionada" en la lista: la URL es la fuente de verdad.
- Mantener la protección contra perder cambios (useBlocker) como en PostEditor.

### Tests (TDD)

- `TemplatesList.test.tsx` (o actualizar Templates.test.tsx): lista renderiza, Nueva navega a /templates/new, Editar navega a /templates/:name, Borrar deshabilitado en default y funciona en ad-hoc.
- `TemplateEdit.test.tsx`: carga detalle por :name, guarda, preview, restore/reset/borrar con reglas default/ad-hoc, 404 si no existe, guard de navegación dirty.
- `TemplateNew.test.tsx`: valida nombre, crea y navega a la ruta de edición.

## Tareas

1. [ ] OpenSpec `template-views` aprobado.
2. [ ] RED frontend (tests de lista/nueva/editar/rutas/guard).
3. [ ] GREEN: dividir rutas/componentes, mover editor a vista por nombre, mantener cliente API.
4. [ ] Gates: vitest (templates + post editor por regresión), tsc, lint, build.
5. [ ] Actualizar docs/template-editor.md; archive; renombrar plan; PR.

## Fuera de alcance

- Cambios de backend/API (no necesarios).
- Renombrar plantilla.
