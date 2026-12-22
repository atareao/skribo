# admin-posts Specification

## Purpose
Implementar la funcionalidad CRUD completa para posts, incluyendo listado avanzado, editor tipado y manejo de errores específicos de la API.

## Requirements

### Requirement: Post Listing and Filtering
La lista de posts SHALL soportar filtros por `post_type` (7 tipos) y `status` (draft/published/archived), búsqueda (`/api/admin/search`) y paginación.

#### Scenario: Listado filtrado
- **GIVEN** Existen posts de tipo 'podcast' y 'software'
- **WHEN** El usuario aplica filtro `post_type=podcast`
- **THEN** Solo se muestran los posts de tipo 'podcast' en la paginación.

### Requirement: Post Editor and Metadata
El editor SHALL permitir la creación/edición de posts, incluyendo campos `title`, `slug`, `summary`, `content_md`, `status`, y metadatos 1:1 según el tipo (ej. `podcast_episodes`).

#### Scenario: Creación de post válido
- **GIVEN** El usuario completa todos los campos requeridos para un post
- **WHEN** El usuario guarda el post
- **THEN** El post es creado/actualizado y aparece en la lista con el estado correcto.

### Requirement: Error Handling
El sistema SHALL manejar específicamente los errores 409 (slug duplicado), 400 (validaciones de formulario) y 404 (post no encontrado) durante las operaciones CRUD.

#### Scenario: Slug duplicado
- **GIVEN** Existe un post con un slug específico
- **WHEN** El usuario intenta crear un nuevo post con el mismo slug
- **THEN** El sistema muestra un error 409 y no persiste el post.

---

### Requirement: Admin Post Metadata Read and Term Sync
`GET /api/admin/posts/{id}` SHALL devolver los metadatos 1:1 persistidos del post (`podcast` para tipo `podcast`, `software` para tipo `software`) y la lista actual de `term_slugs` asociados, sin alterar la serialización pública del post. `PUT /api/admin/posts/{id}` SHALL sincronizar las taxonomías: asociar los `term_slugs` recibidos y eliminar las asociaciones existentes que ya no aparezcan en el payload.

#### Scenario: Lectura de metadatos de episodio de podcast
- **GIVEN** Existe un post de tipo `podcast` con fila en `podcast_episodes` (`audio_url`, `duration_seconds`, etc.)
- **WHEN** El cliente llama a `GET /api/admin/posts/{id}`
- **THEN** La respuesta incluye un objeto `podcast` con `audio_url`, `audio_type`, `duration_seconds`, `episode_number`, `season_number`, `episode_type`, `explicit`, `guid`, y `term_slugs` con los slugs asociados.

#### Scenario: Lectura de metadatos de software
- **GIVEN** Existe un post de tipo `software` con fila en `software_profiles`
- **WHEN** El cliente llama a `GET /api/admin/posts/{id}`
- **THEN** La respuesta incluye un objeto `software` con `version`, `license`, `repository_url`, `download_url`, `changelog_md`, `requirements_md`, `platform`, `architecture`.

#### Scenario: Post sin metadatos
- **GIVEN** Existe un post de tipo `post` sin metadatos 1:1 ni términos
- **WHEN** El cliente llama a `GET /api/admin/posts/{id}`
- **THEN** `podcast` y `software` son `null` (o ausentes) y `term_slugs` es un array vacío.

#### Scenario: Sincronización de términos al actualizar
- **GIVEN** Un post asociado a los términos `["rust", "sqlite"]`
- **WHEN** El cliente envía `PUT /api/admin/posts/{id}` con `term_slugs = ["sqlite", "web"]`
- **THEN** Tras la operación el post queda asociado exactamente a `["sqlite", "web"]` (se elimina `rust`, se añade `web`), ignorando slugs inexistentes.

### Requirement: Admin Search Filters
`GET /api/admin/search` SHALL aceptar los filtros opcionales `post_type` y `status`, además de `q`, `limit` y `offset`, y aplicarlos al conjunto de resultados de la búsqueda full-text. Los valores inválidos de `post_type`/`status` SHALL responder 400.

#### Scenario: Búsqueda filtrada por tipo
- **GIVEN** Existen posts de tipo `podcast` y `software` cuyo texto coincide con `q=rust`
- **WHEN** El cliente llama a `GET /api/admin/search?q=rust&post_type=podcast`
- **THEN** Solo se devuelven los hits de tipo `podcast`.

#### Scenario: Búsqueda filtrada por estado
- **GIVEN** Existen posts `draft` y `published` que coinciden con `q`
- **WHEN** El cliente llama a `GET /api/admin/search?q=...&status=published`
- **THEN** Solo se devuelven los hits con estado `published`.

#### Scenario: post_type inválido
- **GIVEN** Un cliente envía `post_type=basura`
- **WHEN** Llama a `GET /api/admin/search`
- **THEN** La respuesta es 400 con `{"error":"..."}`.

### Requirement: Disposición de dos columnas con sidebar de ajustes
El editor SHALL mostrar una columna principal (título + contenido) y un sidebar de ajustes con slug, tipo, estado, visibilidad, imagen destacada, términos y metadatos condicionales (podcast/software). Por debajo de 768px SHALL usar pestañas «Escribir» y «Ajustes» en lugar del sidebar.

#### Scenario: Escritorio con sidebar
- **GIVEN** una pantalla de 768px o más
- **WHEN** el usuario abre el editor
- **THEN** se muestra la columna de contenido y, a su derecha, el sidebar de ajustes

#### Scenario: Móvil con pestañas
- **GIVEN** una pantalla de menos de 768px
- **WHEN** el usuario abre el editor
- **THEN** se muestran pestañas «Escribir» y «Ajustes», con el contenido en la primera

### Requirement: Barra de herramientas y atajos de Markdown
El editor SHALL ofrecer una barra de herramientas para insertar formato Markdown (encabezados H1/H2/H3, negrita, cursiva, enlace, lista, cita, código e imagen) que actúe sobre la selección, y atajos de teclado (Ctrl/Cmd+B para negrita, Ctrl/Cmd+I para cursiva, Ctrl/Cmd+K para enlace).

#### Scenario: Insertar formato sobre la selección
- **GIVEN** el usuario ha seleccionado un texto en el contenido
- **WHEN** pulsa el botón de negrita
- **THEN** el texto seleccionado queda envuelto en `**…**` y la selección se conserva

#### Scenario: Atajo de negrita
- **GIVEN** el foco está en el área de contenido con texto seleccionado
- **WHEN** el usuario pulsa Ctrl/Cmd+B
- **THEN** se aplica el mismo formato que el botón de negrita

### Requirement: Vista dividida en vivo
El editor SHALL permitir alternar entre los modos «Editar», «Previa» y «Dividido»; en el modo «Dividido» SHALL mostrar el contenido y su previsualización lado a lado.

#### Scenario: Alternar a vista dividida
- **GIVEN** el editor en modo «Editar»
- **WHEN** el usuario selecciona «Dividido»
- **THEN** se muestran el área de contenido y la previsualización renderizada simultáneamente

### Requirement: Barra de acciones sticky
El editor SHALL mostrar una barra de acciones fija con la acción de guardar/publicar, un indicador de cambios sin guardar y un recuento de palabras del contenido.

#### Scenario: Indicador de cambios sin guardar
- **GIVEN** un post cargado sin modificaciones
- **WHEN** el usuario modifica el contenido
- **THEN** la barra indica que hay cambios sin guardar y, tras guardar correctamente, vuelve a estado limpio

#### Scenario: Recuento de palabras
- **GIVEN** un contenido con texto
- **WHEN** el usuario escribe
- **THEN** la barra muestra el número de palabras actualizado

### Requirement: Autoguardado local del borrador
El editor SHALL autoguardar el borrador en `localStorage` (clave por post: `skribo-post-draft:<id|new>`), de forma que al reabrir el editor con cambios sin guardar SHALL ofrecerse restaurarlos, y SHALL avisar antes de salir con cambios sin guardar. El autoguardado local NO SHALL afectar al backend.

#### Scenario: Recuperar borrador
- **GIVEN** el usuario editó el contenido y cerró sin guardar
- **WHEN** vuelve a abrir el editor del mismo post
- **THEN** puede restaurar el borrador local guardado

#### Scenario: Borrador descartado tras guardar
- **GIVEN** un borrador local existente
- **WHEN** el usuario guarda el post correctamente en el servidor
- **THEN** el borrador local se elimina

### Requirement: Sección SEO en el editor de posts
El editor de posts SHALL incluir una sección **SEO** con: meta título (con contador), meta descripción (con contador), URL canónica (opcional), OpenGraph (título, descripción, imagen vía selector de medios), interruptor `noindex` y palabra clave objetivo. Los campos SHALL ser opcionales, SHALL cargarse al editar y SHALL enviarse en el payload de crear/actualizar. Los contadores SHALL mostrar el número de caracteres respecto a una guía (p. ej. 60/160).

#### Scenario: Edición y guardado de SEO
- **GIVEN** un post abierto en el editor
- **WHEN** el usuario rellena meta título/descripción y guarda
- **THEN** el payload incluye esos campos y se persisten

#### Scenario: Precarga de SEO en edición
- **GIVEN** un post existente con campos SEO
- **WHEN** se abre en el editor
- **THEN** los campos SEO aparecen precargados

#### Scenario: Contador de caracteres
- **GIVEN** el campo meta título
- **WHEN** el usuario escribe
- **THEN** se muestra el número de caracteres frente a la guía recomendada

#### Scenario: Selección de imagen OG
- **GIVEN** la sección SEO
- **WHEN** el usuario elige una imagen vía el selector de medios
- **THEN** `og_image_id` queda fijado (con vista previa) y se envía al guardar

### Requirement: Bloqueo de navegación SPA con cambios sin guardar
El editor de posts SHALL bloquear la navegación SPA (cambio de ruta dentro de `/admin`) cuando existan cambios sin guardar (`isDirty`), mostrando una confirmación que permita **quedarse** o **salir** (descartar). SHALL mantener el aviso `beforeunload` para recarga/cierre de pestaña.

#### Scenario: Navegación SPA con cambios sucios pide confirmación
- **GIVEN** el usuario ha modificado un post y `isDirty` es true
- **WHEN** pulsa un enlace del menú u otra ruta SPA
- **THEN** se muestra confirmación y la navegación queda bloqueada hasta elegir
- **AND** si elige quedarse, permanece en el editor con los cambios
- **AND** si elige salir, navega y se descartan los cambios no guardados

#### Scenario: Navegación sin cambios fluye normal
- **GIVEN** `isDirty` es false
- **WHEN** el usuario navega a otra ruta
- **THEN** la navegación ocurre sin confirmación

#### Scenario: beforeunload se mantiene
- **GIVEN** `isDirty` es true
- **WHEN** el usuario intenta recargar/cerrar
- **THEN** el navegador muestra su aviso nativo (comportamiento actual preservado)
