# Spec Delta

## Purpose

Implementar la funcionalidad CRUD completa para posts, incluyendo listado avanzado, editor tipado y manejo de errores específicos de la API.

## ADDED Requirements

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
