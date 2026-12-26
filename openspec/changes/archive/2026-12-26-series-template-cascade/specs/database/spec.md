# Spec Delta: database

## ADDED Requirements

### Requirement: Plantillas en series y episodios
El esquema SHALL incluir `series.template TEXT NOT NULL DEFAULT 'series.html'` (plantilla de la landing de la serie), `series.episode_template TEXT` nullable (plantilla por defecto de los episodios de esa serie; NULL = automático) y `episodes.template TEXT` nullable sin default, que sustituye a `episodes.template_name` (hoy `NOT NULL DEFAULT 'episode.html'`). La columna `pages.template` SHALL permanecer sin cambios.

#### Scenario: Defaults de las columnas de series
- **GIVEN** una BD con el esquema migrado
- **WHEN** se crea una serie sin indicar plantillas (`POST /api/admin/series` con `{slug, type, title}`)
- **THEN** la fila resultante tiene `template = 'series.html'`
- **AND** `episode_template IS NULL`

#### Scenario: Episodio nuevo sin plantilla explícita
- **GIVEN** una serie existente y el esquema migrado
- **WHEN** se inserta un episodio sin indicar plantilla
- **THEN** `episodes.template IS NULL` (automático)
- **AND** la columna `template_name` ya no existe en `episodes`

### Requirement: Migración de plantillas con reconstrucción de episodes
La migración `20261226000000_template_cascade` SHALL renombrar `episodes.template_name` a `episodes.template` haciéndola nullable y sin default, lo que exige reconstruir la tabla en SQLite (crear `episodes_new`, copiar datos, `DROP TABLE episodes`, `RENAME TO episodes`). Durante la copia SHALL convertir los valores `'episode.html'` existentes a NULL y SHALL conservar cualquier otro valor (overrides como `'detail.html'` o plantillas ad-hoc). La migración SHALL recrear los índices `idx_episodes_series_status_pub` y `idx_episodes_season` y los triggers FTS `episodes_fts_insert`, `episodes_fts_delete` y `episodes_fts_update`. La down migration SHALL revertir el renombrado (mapeando NULL → `'episode.html'`) y eliminar las columnas de plantilla de `series`.

#### Scenario: Migración convierte episode.html a NULL y conserva detail.html
- **GIVEN** una BD con episodios cuyos `template_name` son `'episode.html'`, `'detail.html'` y `'landing.html'` (ad-hoc)
- **WHEN** se aplica la migración `20261226000000_template_cascade`
- **THEN** los episodios que tenían `'episode.html'` quedan con `template IS NULL`
- **AND** el episodio con `'detail.html'` conserva `template = 'detail.html'`
- **AND** el episodio ad-hoc conserva `template = 'landing.html'`
- **AND** el número total de episodios y sus `id`, `slug`, `number`, `season`, `series_id`, `status`, `meta` y fechas son idénticos a los previos

#### Scenario: Índices y triggers FTS sobreviven a la migración
- **GIVEN** una BD migrada con la tabla `episodes` reconstruida
- **WHEN** se inspecciona el esquema (`sqlite_master`)
- **THEN** existen los índices `idx_episodes_series_status_pub` y `idx_episodes_season`
- **AND** existen los triggers `episodes_fts_insert`, `episodes_fts_delete` y `episodes_fts_update`
- **WHEN** se inserta, actualiza y borra un episodio
- **THEN** `episodes_fts` queda sincronizado en las tres operaciones

#### Scenario: Down migration revierte sin pérdida
- **GIVEN** una BD migrada con episodios de plantilla NULL y overrides conservados
- **WHEN** se aplica la down migration
- **THEN** `episodes.template_name` vuelve a ser `NOT NULL DEFAULT 'episode.html'` con los valores NULL convertidos a `'episode.html'`
- **AND** los overrides no-`'episode.html'` se conservan
- **AND** `series` deja de tener las columnas `template` y `episode_template`