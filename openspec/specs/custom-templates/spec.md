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

### Requirement: Ad-hoc seleccionables en episodios y series
Toda plantilla ad-hoc vigente SHALL ser seleccionable como `episodes.template`, como `series.episode_template` y como `series.template`. La validación SHALL aceptar el nombre si existe como ad-hoc en la tabla `templates`, con independencia del campo destino, y SHALL rechazarlo en caso contrario con error de validación. Al borrarse una ad-hoc referenciada, los contenidos que la declaraban SHALL volver a la cascada (nivel 2/3 para episodios, `series.html` para landings) registrando `warn!`, sin producir un 500.

#### Scenario: Ad-hoc creada es seleccionable en los tres campos
- **GIVEN** un admin autenticado y una plantilla ad-hoc `landing.html` creada con source válido
- **WHEN** se asigna `landing.html` a `series.template`, a `series.episode_template` y al `template` de un episodio
- **THEN** las tres operaciones responden 2xx y persisten el valor
- **AND** el render público de la landing y de los episodios usa `landing.html`

#### Scenario: Ad-hoc borrada deja de ser seleccionable
- **GIVEN** una plantilla ad-hoc `landing.html` ya borrada de BD
- **WHEN** se intenta asignar `landing.html` a `series.template`, a `series.episode_template` o al `template` de un episodio
- **THEN** la API responde error de validación y no persiste el valor

#### Scenario: Render resiliente tras borrar la ad-hoc en uso
- **GIVEN** una serie con `episode_template = 'landing.html'` y episodios con plantilla automática
- **WHEN** el admin borra `landing.html` y se pide la URL pública de un episodio
- **THEN** la respuesta es 200 renderizada con la cascada (default del tipo o `episode.html`)
- **AND** se registra un `warn!`

#### Scenario: Nombre inválido rechazado igual que hoy
- **GIVEN** un admin autenticado
- **WHEN** intenta crear una plantilla con nombre inválido (`../x.html`, `Landing`) o duplicada (`home.html`)
- **THEN** responde 400 (nombre inválido) o 409 (duplicado) y no persiste nada
