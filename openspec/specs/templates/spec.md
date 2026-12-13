# templates Specification

## Purpose
TBD - created by archiving change template-editor. Update Purpose after archive.

## Requirements

### Requirement: Motor de plantillas recargable con fallback embebido
El sistema SHALL servir las plantillas públicas desde un `TemplateStore` con `ArcSwap<Environment>`: embebidos `rust-embed` como base, con el override vigente de BD aplicado por plantilla. Al arrancar o recargar, un override que no compila SHALL descartarse con `warn!` y sustituirse por el embebido, sin impedir el arranque ni romper el render público. Tras cada mutación exitosa el store SHALL recargar desde BD y hacer swap atómico sin reiniciar el proceso.

#### Scenario: Sin overrides se sirve el embebido
- GIVEN una BD sin filas en `templates`
- WHEN arranca el servidor y se pide `/`
- THEN se renderiza con las 10 plantillas embebidas

#### Scenario: Override válido se aplica en caliente
- GIVEN un override válido guardado vía API
- WHEN se recarga el store sin reiniciar el proceso
- THEN el render público usa el nuevo source

#### Scenario: Override corrupto en BD no rompe el arranque
- GIVEN una fila con source MiniJinja inválido insertada en BD
- WHEN arranca el servidor
- THEN arranca con el embebido para esa plantilla y loguea warn

### Requirement: API admin de plantillas con allowlist cerrada
La API SHALL exponer bajo `/api/admin/templates` (protegido por `auth_middleware`): lista, detalle, guardado con validación, preview sin persistencia, historial, restore y reset. Solo las 10 embebidas son operables; cualquier otro nombre SHALL devolver 404. El guardado SHALL construir el entorno candidato completo (embebidos + overrides vigentes + source propuesto) y persistir solo si compila; en caso contrario 400 con el detalle del error y BD/entorno intactos.

#### Scenario: Guardar source inválido no persiste
- GIVEN un admin autenticado
- WHEN hace PUT /{name} con sintaxis MiniJinja rota
- THEN 400 con detalle del error, sin nueva versión y el entorno público intacto

#### Scenario: Nombre fuera de la allowlist
- GIVEN un admin autenticado
- WHEN hace GET/PUT/preview/versions sobre un nombre no embebido
- THEN 404

#### Scenario: Preview no persiste
- GIVEN un source válido enviado a POST /{name}/preview
- WHEN responde 200 con el HTML renderizado en el entorno candidato
- THEN no existe nueva versión en BD ni cambio en el render público

#### Scenario: Reset al original
- GIVEN una plantilla con override vigente publicado
- WHEN se invoca POST /{name}/reset
- THEN se publica una nueva versión con el source embebido actual (nota «reset al original») y el render usa el embebido

#### Scenario: Restore de versión anterior
- GIVEN historial con al menos 2 versiones
- WHEN se restaura una versión anterior
- THEN se publica como nueva versión vigente con su source, conservando el historial

### Requirement: Configuración de preview con contexto real o fixture
El preview SHALL renderizar con el contexto real del contenido cuando se indique un slug/id aplicable a esa plantilla, y con una fixture de ejemplo en caso contrario. Editar `base.html` SHALL reflejarse en el preview de las plantillas que extienden de ella, porque se renderiza el entorno candidato completo y no la plantilla aislada.

#### Scenario: Preview de detail con post real
- GIVEN un slug de post existente
- WHEN se pide preview de `detail.html` con ese slug
- THEN el HTML usa los datos reales de ese contenido

### Requirement: Página de edición en el panel admin
El panel SHALL incluir `/admin/templates` con: lista de las 10 plantillas con estado (original/modificada, versión, fecha), editor de source, preview en vivo, errores de validación inline, historial con restauración, reset con confirmación y bloqueo de navegación SPA con cambios sin guardar.

#### Scenario: Preview en vivo y error inline
- GIVEN un source modificado en el editor
- WHEN el usuario pide preview
- THEN ve el HTML resultante (iframe sandboxeado) o el error de validación inline, sin perder lo editado

#### Scenario: Navegación con cambios sin guardar
- GIVEN cambios sin guardar en el editor
- WHEN el usuario intenta navegar a otra ruta SPA
- THEN se pide confirmación (quedarse/salir), reutilizando el patrón de `useBlocker`
