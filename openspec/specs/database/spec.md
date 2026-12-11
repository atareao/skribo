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
