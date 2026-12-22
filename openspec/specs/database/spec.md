# database Specification

## Purpose
Define la persistencia embebida de Skribo: un fichero SQLite en modo WAL con pools
separados de lectura y escritura, PRAGMAs obligatorios, migraciones embebidas y el
esquema inicial del dominio.

## Requirements

### Requirement: Modo WAL y PRAGMAs obligatorios
La conexión a SQLite SHALL establecer `journal_mode = WAL`, `synchronous = NORMAL`,
`busy_timeout = 5000`, `foreign_keys = ON` y `temp_store = MEMORY` antes de atender trabajo.

#### Scenario: Apertura de la base de datos
- **WHEN** el proceso abre la base de datos al arrancar
- **THEN** `PRAGMA journal_mode` devuelve `wal` y `PRAGMA foreign_keys` devuelve `1`

### Requirement: Pools de lectura y escritura separados
La capa de datos SHALL mantener un pool de lectura marcado como solo-lectura y un pool de
escritura, de modo que todas las mutaciones se realicen exclusivamente a través del pool
de escritura.

#### Scenario: Lectura por el pool de lectura
- **WHEN** una consulta de solo lectura se ejecuta
- **THEN** utiliza el pool de lectura configurado como solo-lectura

#### Scenario: Escritura por el pool de escritura
- **WHEN** se persiste una mutación
- **THEN** se ejecuta a través del pool de escritura

#### Scenario: Intento de escritura en el pool de lectura
- **WHEN** se intenta una sentencia de escritura sobre el pool de lectura
- **THEN** la operación falla y no modifica el fichero de base de datos

### Requirement: Migraciones embebidas aplicadas al arrancar
El proceso SHALL aplicar las migraciones embebidas al iniciar, de forma idempotente.

#### Scenario: Base de datos vacía
- **WHEN** el proceso arranca apuntando a un fichero que no existe
- **THEN** crea el fichero y aplica todas las migraciones embebidas

#### Scenario: Base de datos ya migrada
- **WHEN** el proceso arranca sobre una base de datos que ya tiene el esquema aplicado
- **THEN** no reaplica migraciones ya registradas y arranca con normalidad

### Requirement: Esquema inicial del dominio
La migración inicial SHALL crear las tablas `settings`, `posts`, `podcast_episodes`,
`software_profiles`, `terms`, `post_terms`, `comments`, `contact_messages`,
`opengist_cache`, `redirects`, `media_files` y la tabla virtual `posts_fts`.

#### Scenario: Tablas presentes tras migrar
- **WHEN** la migración inicial se ha aplicado
- **THEN** todas las tablas del dominio existen y `posts` acepta únicamente los siete
  valores de `post_type` definidos por su restricción `CHECK`

#### Scenario: Índice de búsqueda disponible
- **WHEN** la migración inicial se ha aplicado
- **THEN** la tabla virtual `posts_fts` existe y admite consultas de coincidencia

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
