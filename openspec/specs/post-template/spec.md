# post-template Specification

## Purpose
TBD - created by archiving change post-template. Update Purpose after archive.

## Requirements

### Requirement: Plantilla opcional por contenido
Cada post SHALL poder declarar `template_name` (nullable). Si es NULL, el render público SHALL usar la plantilla por defecto de su tipo (`detail.html` para post/page/note). Si tiene valor, el render SHALL usar esa plantilla cuando exista en el entorno vigente del `TemplateStore`; si no existe, SHALL caer a la por defecto y registrar `warn!`. La API SHALL rechazar con 400 un `template_name` fuera de la allowlist de plantillas embebidas/vigentes.

#### Scenario: Render con plantilla propia
- GIVEN un page publicado con `template_name = "detail.html"` (o una plantilla de detalle personalizada) distinto del defecto
- WHEN se visita su URL pública
- THEN se renderiza con esa plantilla y el mismo contexto/SEO que el detalle estándar

#### Scenario: Sin override no cambia nada
- GIVEN un post con `template_name` NULL
- WHEN se visita su URL
- THEN se renderiza con `detail.html` como antes

#### Scenario: Nombre inválido en la API
- GIVEN un admin autenticado
- WHEN crea/actualiza un post con `template_name` fuera de la allowlist
- THEN 400 y no se persiste el cambio

#### Scenario: Plantilla declarada ya no resoluble
- GIVEN un post con `template_name` válido al guardar que deja de existir en el entorno vigente
- WHEN se visita su URL
- THEN se renderiza con la plantilla por defecto y se loguea warn

### Requirement: Selector de plantilla en el editor de posts
El editor SHALL incluir un selector «Plantilla» cuyas opciones provengan de `GET /api/admin/templates` más la opción por defecto («Automática», que guarda NULL). La selección SHALL viajar en el payload de creación/actualización y restaurarse desde el draft/borrador guardado.

#### Scenario: Elegir plantilla y guardar
- GIVEN el editor abierto con las plantillas cargadas
- WHEN el usuario elige una plantilla concreta y guarda
- THEN el post persiste ese `template_name` y al reabrir el editor el selector muestra esa elección

#### Scenario: Volver a automática
- GIVEN un post con `template_name` concreto
- WHEN el usuario elige «Automática» y guarda
- THEN se persiste NULL y el render vuelve a la plantilla por defecto del tipo
