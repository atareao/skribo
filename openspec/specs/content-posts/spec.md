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
Los posts SHALL incluir campos esenciales (`title`, `summary`, `content_md`, `content_html`, `status`, etc.), relaciones 1:1 para metadatos (`podcast_episodes`, `software_profiles`) y taxonomías (`terms`/`post_terms`), y SHALL admitir **campos SEO opcionales**: `meta_title`, `meta_description`, `canonical_url`, `og_title`, `og_description`, `og_image_id` (FK `media_files`, `ON DELETE SET NULL`), `robots_noindex` (0/1) y `focus_keyword`. Todos SHALL ser opcionales/nulos por defecto.

#### Scenario: Validación de FK
- **GIVEN** un post de tipo `chapter` sin `tutorial_id`
- **WHEN** se intenta guardar el post
- **THEN** la API debe responder con 400 Bad Request.

#### Scenario: Campos SEO opcionales por defecto
- **GIVEN** un post creado sin campos SEO
- **WHEN** se lee el post
- **THEN** sus campos SEO son nulos (y `robots_noindex` = 0), sin errores

#### Scenario: Persistencia de campos SEO
- **GIVEN** un post con `meta_title`, `meta_description`, `canonical_url` y `focus_keyword`
- **WHEN** se guarda y se vuelve a leer
- **THEN** los valores se conservan tal cual

### Requirement: API Admin
La API admin SHALL exponer CRUD completo (`GET/POST/PUT/DELETE /api/admin/posts`) con soporte para filtros y paginación, y SHALL aceptar y devolver los campos SEO opcionales por post.

#### Scenario: Slug Duplicado
- **GIVEN** un post con un slug existente para su `post_type`
- **WHEN** se intenta crear un nuevo post con ese slug
- **THEN** la API debe responder con 409 Conflict.

#### Scenario: Borrado Seguro
- **GIVEN** posts existen
- **WHEN** se borra el post
- **THEN** la FK debe ser respetada (`tutorial_id ON DELETE SET NULL`).

#### Scenario: SEO en la respuesta admin
- **GIVEN** un post con `meta_title` y `robots_noindex` = 1
- **WHEN** se consulta `GET /api/admin/posts/{id}`
- **THEN** la respuesta incluye esos campos SEO
