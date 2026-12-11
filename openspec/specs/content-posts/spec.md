# content-posts Specification

## Purpose
Define la estructura de contenido y las reglas de negocio para los diferentes tipos de contenido en Skribo, asegurando la unicidad de slugs y la correcta gestión de metadatos y taxonomías.

## Requirements

### Requirement: Tipos y Estructura de Contenido
El sistema SHALL soportar tipos de contenido (`post`, `page`, `tutorial`, `chapter`, `podcast`, `software`, `note`) y mantener la unicidad de slugs por `post_type` y por `tutorial_id` para capítulos.

#### Scenario: Creación de Post Válida
- **GIVEN** un post es creado
- **WHEN** se llama a `POST /api/admin/posts`
- **THEN** el post debe tener un `id` UUID v7 y `created_at`/`updated_at` fijados.

### Requirement: Campos y Relaciones
Los posts SHALL incluir campos esenciales (`title`, `summary`, `content_md`, `content_html`, `status`, etc.) y mantener relaciones 1:1 para metadatos (`podcast_episodes`, `software_profiles`) y taxonomías (`terms`/`post_terms`).

#### Scenario: Validación de FK
- **GIVEN** un post de tipo `chapter` sin `tutorial_id`
- **WHEN** se intenta guardar el post
- **THEN** la API debe responder con 400 Bad Request.

### Requirement: API Admin
La API admin SHALL exponer CRUD completo (`GET/POST/PUT/DELETE /api/admin/posts`) con soporte para filtros y paginación.

#### Scenario: Slug Duplicado
- **GIVEN** un post con un slug existente para su `post_type`
- **WHEN** se intenta crear un nuevo post con ese slug
- **THEN** la API debe responder con 409 Conflict.

#### Scenario: Borrado Seguro
- **GIVEN** posts existen
- **WHEN** se borra el post
- **THEN** la FK debe ser respetada (`tutorial_id ON DELETE SET NULL`).
