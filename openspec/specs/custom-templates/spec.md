# custom-templates Specification

## Purpose
TBD - created by archiving change custom-templates. Update Purpose after archive.

## Requirements

### Requirement: Crear plantillas ad-hoc
El panel SHALL permitir crear plantillas nuevas (no embebidas) con nombre válido (`^[a-z0-9]+(?:[-_][a-z0-9]+)*\.html$`). La creación SHALL validar el entorno candidato incluyendo la nueva plantilla antes de persistir la primera versión; nombre inválido o source que no compila → 400 sin persistir; nombre ya existente (embebido o ad-hoc) → 409.

#### Scenario: Crear y usar una ad-hoc
- GIVEN un admin autenticado
- WHEN crea `landing.html` con un source válido
- THEN aparece en el listado marcada ad-hoc, es seleccionable en el selector de un post y su render público usa ese source

#### Scenario: Nombre inválido o duplicado
- GIVEN un admin autenticado
- WHEN intenta crear `../x.html`, `Landing`, o un nombre embebido como `home.html`
- THEN 400 (inválido) o 409 (duplicado) y no se persiste nada

### Requirement: Borrar solo plantillas no-default
Las plantillas embebidas (default) SHALL NOT poder borrarse: la UI SHALL mostrar Borrar deshabilitado en ellas y la API SHALL responder 403. Una ad-hoc SHALL poder borrarse con confirmación; al borrarla desaparece del entorno y de BD (con sus versiones), y los posts que la declaraban renderizan con la plantilla por defecto (`detail.html`) y `warn!`.

#### Scenario: Borrar ad-hoc en uso
- GIVEN una plantilla ad-hoc usada por un page publicado
- WHEN el admin la borra confirmando
- THEN deja de existir en el listado/entorno y el page vuelve a `detail.html`

#### Scenario: Default protegida
- GIVEN `detail.html` (embebida)
- WHEN se intenta DELETE por API o se mira la UI
- THEN 403 en API y botón deshabilitado con motivo en la UI

### Requirement: Ad-hoc seleccionables en posts
Toda plantilla existente (embebida de detalle o ad-hoc creada) SHALL ser seleccionable como `template_name` de un post/page/note. La validación REST/MCP SHALL aceptar el nombre si está en el subconjunto de detalle embebido o si existe como ad-hoc en BD, y rechazarlo en caso contrario. El listado de plantillas SHALL exponer `selectable` para que el selector del editor no hardcodee nombres.

#### Scenario: Post con ad-hoc
- GIVEN una ad-hoc `landing.html` creada
- WHEN se asigna a un page y se publica
- THEN el page renderiza con `landing.html`; al borrarla, vuelve a `detail.html`

### Requirement: Reset solo para embebidas
`POST /{name}/reset` SHALL seguir publicando el original embebido para plantillas default. Para ad-hoc SHALL responder 400 (no existe original embebido) y la UI SHALL deshabilitarlo.

#### Scenario: Reset en ad-hoc
- GIVEN una plantilla ad-hoc
- WHEN se invoca reset
- THEN 400 y la plantilla queda intacta
