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
