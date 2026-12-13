# template-views Specification

## Purpose
TBD - created by archiving change template-views. Update Purpose after archive.

## Requirements

### Requirement: Lista de plantillas como vista independiente
`/admin/templates` SHALL mostrar solo la lista de plantillas (nombre, default/ad-hoc, modificada, versión, actualizada) con acciones Editar y Borrar (Borrar deshabilitado en default) y un botón «Nueva» que navega a `/admin/templates/new`.

#### Scenario: Navegar a crear y a editar
- GIVEN la lista de plantillas cargada
- WHEN el usuario pulsa «Nueva» o «Editar» en una fila
- THEN navega a `/admin/templates/new` o a `/admin/templates/{name}` respectivamente

### Requirement: Creación en vista propia
`/admin/templates/new` SHALL permitir indicar nombre válido y source, crear la plantilla y navegar a su vista de edición al guardar. Los errores 400/409 SHALL mostrarse inline.

#### Scenario: Crear y abrir editor
- GIVEN un nombre válido no usado y un source válido
- WHEN el usuario guarda
- THEN se crea la plantilla y la ruta cambia a `/admin/templates/{name}`

### Requirement: Edición por ruta con herramientas completas
`/admin/templates/:name` SHALL cargar la plantilla por nombre y ofrecer editor de source, guardar, preview, historial/restaurar, reset (solo default, deshabilitado en ad-hoc) y borrar (solo ad-hoc, con confirmación y navegación a la lista). SHALL bloquear la navegación SPA con cambios sin guardar. Si la plantilla no existe, SHALL mostrar error con enlace a la lista.

#### Scenario: Guardar cambios sucios
- GIVEN el usuario modifica el source en `/admin/templates/{name}`
- WHEN intenta navegar
- THEN se le pide confirmación (quedarse/salir)

#### Scenario: Borrar ad-hoc desde edición
- GIVEN una plantilla ad-hoc abierta en edición
- WHEN confirma borrar
- THEN se elimina y navega a `/admin/templates`
