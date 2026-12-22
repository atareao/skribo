# migration Specification

## Purpose
Este delta define la migración de esquemas de base de datos legados a la nueva estructura unificada de series y episodios en Skribo, asegurando la preservación de URLs, SEO y la integridad de los datos históricos a través de un proceso de migración controlado.

## Requirements

### Requirement: Mapeo de Tipos de Contenido Legados
La migración SHALL mapear los tipos de contenido legados (`posts.post_type`) a los nuevos tipos de series (`series.type`) (`post`, `podcast`, `show`), definiendo reglas específicas para la asignación de temporadas y números de episodios.

#### Scenario: Blog posts obtienen temporada por año
- **GIVEN** un post de blog publicado el 2024-03-15
- **WHEN** se ejecuta la migración
- **THEN** el episodio tendrá `season = 2024`
- **AND** el `number` correlaciona con el orden cronológico dentro de la serie

### Requirement: Composición de Metadatos de Episodio
La migración SHALL componer el campo `meta` de cada episodio (`EpisodeMeta`) a partir de los datos específicos de los tipos legados (`podcast_episode`, `software_profile`), asegurando que los campos como `audio`, `video`, `software`, `gist_id` y `toc` se poblen correctamente en formato JSONB.

#### Scenario: Metadatos varían por tipo de serie
- **GIVEN** un episodio de podcast
- **WHEN** la migración se ejecuta
- **THEN** `meta.audio` se puebla desde `pe.audio_url`, `pe.duration`, etc.
- **AND** `meta.video` permanece NULL (legacy no tiene video)
- **GIVEN** un episodio de perfil de software
- **WHEN** la migración se ejecuta
- **THEN** `meta.software` se puebla desde `sp.repo_url`, `sp.license`, etc.

### Requirement: Creación de Tablas y Restricciones
La migración SHALL crear las tablas `series`, `episodes`, `pages`, `comments`, `redirects` y el índice virtual FTS5 (`episodes_fts`), aplicando restricciones clave como `uq_episodes_series_slug` y `uq_episodes_series_number`.

#### Scenario: Creación de tablas y restricciones
- **GIVEN** una base de datos legacy con posts, podcast_episodes, software_profiles y redirects
- **WHEN** se ejecuta `sqlx migrate run` (UP)
- **THEN** existen las tablas `series`, `episodes`, `pages`, `comments`, `episodes_fts`
- **AND** `redirects` tiene las columnas `series_id` y `pattern`
- **AND** el conteo de series, episodios y páginas coincide con los grupos definidos

### Requirement: Preservación de Datos y Migración Inversa
La migración SHALL preservar los datos de las tablas legadas (`posts`, `podcast_episodes`, `software_profiles`) como respaldo y permitir una reversión completa (DOWN) a la estructura original.

#### Scenario: Migración DOWN restaura esquema legado
- **GIVEN** una base de datos migrada con series/episodios/páginas
- **WHEN** se ejecuta la migración DOWN
- **THEN** la tabla `posts` se recrea con los 7 tipos de post legados
- **AND** `podcast_episodes` y `software_profiles` son restaurados
- **AND** la integridad de los datos (conteo, slugs, contenido) se preserva

### Requirement: Funcionalidad de Páginas y Redirecciones
La migración SHALL migrar 1:1 las páginas (`pages`) y actualizar las redirecciones (`redirects`), asignando `series_id` cuando el patrón lo requiere, y mantener la funcionalidad de búsqueda FTS5.

#### Scenario: Páginas migran 1:1
- **GIVEN** 3 páginas (contacto, sobre-mi, 404)
- **WHEN** se ejecuta la migración
- **THEN** 3 filas en `pages` con el mismo slug, contenido y SEO
- **AND** las redirecciones se actualizan con `series_id` donde aplica

#### Scenario: FTS5 sincronización
- **GIVEN** la migración UP ha completado
- **WHEN** se realiza INSERT/UPDATE/DELETE en `episodes`
- **THEN** `episodes_fts` se sincroniza automáticamente
- **AND** la búsqueda FTS5 funciona inmediatamente

### Requirement: Idempotencia de la Migración
La migración SHALL ser idempotente, permitiendo re-ejecuciones seguras sin duplicar datos o generar errores.

#### Scenario: Idempotencia
- **GIVEN** la migración UP ya fue aplicada
- **WHEN** se intenta ejecutar UP de nuevo
- **THEN** no hay errores (gracias a `IF NOT EXISTS` / `OR IGNORE`)
- **AND** los datos no se duplican
