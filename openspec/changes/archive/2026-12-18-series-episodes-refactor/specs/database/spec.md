# Spec Delta

## Purpose

Este delta define la nueva estructura de base de datos para la gestión de series (posts, podcasts, shows) y episodios, migrando de esquemas legados a un modelo unificado en Skribo, preservando la integridad de datos y el SEO.

## ADDED Requirements

### Requirement: Estructura de Series y Tipos de Contenido
El sistema SHALL soportar tipos de series (`post`, `podcast`, `show`) definidos por el enum `SeriesType` y mantener la unicidad de slugs (`series.slug`) y la relación con metadatos (SEO, JSON-LD, imágenes). Las series deben tener campos como `title`, `description`, `seo_title`, `seo_description` y `seo_json_ld`.

#### Scenario: Creación de serie tipo post
- **GIVEN** un usuario desea crear una serie de tipo blog
- **WHEN** se llama a `POST /api/admin/series` con `{slug: "blog", type: "post", title: "Mi Blog", ...}`
- **THEN** se crea una fila de serie con `type = 'post'`
- **AND** `default_season = 1`
- **AND** `status = 'published'`

### Requirement: Estructura de Episodios y Relaciones
El sistema SHALL gestionar episodios (`episodes`) vinculados a una serie (`series_id`), manteniendo la unicidad del slug por serie (`episodes.slug`) y la integridad referencial (`CASCADE`). Los episodios deben incluir campos como `title`, `content_md`, `content_html`, `excerpt`, y metadatos complejos (`EpisodeMeta`).

#### Scenario: Número de episodio global por serie
- **GIVEN** una serie con 3 episodios (números 1, 2, 3)
- **WHEN** se crea un cuarto episodio
- **THEN** su `number = 4` (generado automáticamente)
- **AND** `season` por defecto es 1
- **AND** `slug` debe ser único dentro de la serie

#### Scenario: Metadatos varían por tipo de serie
- **GIVEN** una serie de tipo podcast
- **WHEN** se crea un episodio con `meta.audio = {url: "...", duration: 1200}`
- **THEN** el episodio es válido
- **AND** si `meta.audio` falta al publicar → error de validación
- **GIVEN** una serie de tipo show
- **WHEN** se crea un episodio con `meta.video = {url: "...", platform: "youtube", embed_id: "abc123"}`
- **THEN** el episodio es válido
- **GIVEN** una serie de tipo post (tutorial)
- **WHEN** se crea un episodio con `meta.software = {repo_url: "...", license: "MIT"}`
- **THEN** el episodio es válido

### Requirement: Gestión de Páginas y Comentarios
El sistema SHALL gestionar páginas (`pages`) con un slug global único y comentarios (`comments`) anidados (hilos) con FK a episodios (`episode_id`) y a otros comentarios (`parent_id`). Los comentarios deben ser sanitizados (`content_html`) y gestionados por estados (`Pending`, `Approved`, `Spam`).

#### Scenario: Creación de página única
- **GIVEN** un usuario desea crear una página
- **WHEN** se crea la página
- **THEN** el slug debe ser único a nivel global
- **AND** la página debe tener `status` definido

### Requirement: Redirecciones y Búsqueda FTS5
El sistema SHALL mantener una tabla de redirecciones (`redirects`) que puede incluir `series_id` y patrones (`pattern`). Además, debe mantener un índice FTS5 (`episodes_fts`) sincronizado con los datos de episodios (`title`, `content_html`, `meta`) utilizando el tokenizador `unicode61 remove_diacritics 2` para búsquedas unificadas.

#### Scenario: Búsqueda FTS5 unificada
- **GIVEN** existen episodios en series de blog, podcast y tutorial
- **WHEN** se busca "docker" vía `EpisodeRepo::search_fts("docker", 0, 20)`
- **THEN** los resultados incluyen episodios de todos los tipos de serie
- **AND** ordenados por relevancia (rank FTS5)
- **AND** cada resultado incluye `series_id`, `episode_number`, `season`, `title`