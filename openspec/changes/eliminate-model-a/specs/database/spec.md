# Spec Delta

## REMOVED Requirements

### Requirement: Esquema inicial del dominio

## ADDED Requirements

### Requirement: Esquema del Modelo B
Las migraciones embebidas SHALL crear el esquema del Modelo B: `settings`, `series`, `episodes`, `pages`, `terms`, `episode_terms`, `comments`, `contact_messages`, `opengist_cache`, `redirects`, `media_files` y la tabla virtual `episodes_fts`. El esquema NO incluye `posts`, `podcast_episodes`, `software_profiles` ni `posts_fts`.

#### Scenario: Tablas presentes tras migrar
- **WHEN** se aplican todas las migraciones embebidas sobre una base vacía
- **THEN** existen `series`, `episodes`, `pages`, `episode_terms` y `episodes_fts`
- **AND** no existen `posts`, `podcast_episodes`, `software_profiles`, `posts_fts` ni tablas `_legacy_*`

### Requirement: Retirada de las tablas del Modelo A
Una migración dedicada SHALL eliminar las tablas del Modelo A (`posts`, `posts_fts` y sus triggers, `podcast_episodes`, `software_profiles`, `comments_legacy`, `_legacy_podcast_episodes`, `_legacy_redirects`, `redirects_new` si existe) y SHALL sustituir la relación `post_terms` por `episode_terms` con FK a `episodes(id)` y `terms(id)`.

#### Scenario: Base migrada sin Modelo A
- **GIVEN** una base que aplicó previamente el refactor aditivo (con `posts` viva)
- **WHEN** se aplica la migración de retirada
- **THEN** ninguna tabla del Modelo A permanece
- **AND** `episode_terms` existe con las FK correctas

#### Scenario: Migración inversa
- **WHEN** se ejecuta el `down` de la migración de retirada
- **THEN** el runner sqlx completa sin error
