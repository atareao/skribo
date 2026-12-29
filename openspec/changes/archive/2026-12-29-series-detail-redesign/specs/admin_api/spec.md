# admin_api delta — series-detail-redesign

## MODIFIED Requirements

### Requirement: Gestión de Series

El sistema SHALL proveer CRUD completo de Series vía `/api/admin/series`:

- `GET /api/admin/series` — listado con paginación real en SQL (`limit`,
  `offset`), filtros por `type`, `status` y búsqueda por título (`q`). La
  respuesta SHALL incluir `items`, `total` (recuento real con los mismos
  filtros, no `items.len()`), `limit` y `offset`. Cada item del listado SHALL
  incluir además `episodes_count` y `last_episode_at` (ver abaixo).
- `POST /api/admin/series` — creación.
- `GET /api/admin/series/:id` — detalle.
- `GET /api/admin/series/by-slug/:slug` — detalle por slug (respalda la ruta
  admin `/admin/series/:slug`). Devuelve la serie completa; 404 si el slug no
  existe. `series.slug` es globalmente `UNIQUE`, por lo que la búsqueda es
  inequívoca.
- `PUT /api/admin/series/:id` — actualización.
- `DELETE /api/admin/series/:id` — **borrado suave**: SHALL marcar la serie
  `status='archived'` sin eliminar la fila ni sus episodios, y responder
  `{"ok":true,"status":"archived"}`. La operación SHALL ser idempotente
  (archivar una serie ya archivada → 200) y 404 si la serie no existe.

Filtros:

- `type`: uno de `post`, `podcast`, `show` (los únicos del schema). Valor
  desconocido → fallback silencioso a `post` (comportamiento actual tolerante).
- `status`: uno de `draft`, `published`, `archived`. Valor desconocido →
  fallback silencioso a `draft` (comportamiento actual tolerante).
- `q`: substringo del título a buscar. Se aplica como `title LIKE '%q%'`
  (case-insensitive para ASCII). Ausente o en blanco → sin filtro de título.
  Se combina (AND) con `type` y `status`.

Cada item devuelto por `GET /api/admin/series` SHALL exponer, además de los
campos de la serie:

- `episodes_count`: recuento total de episodios de la serie (todos los
  estados). Entero (`0` si la serie no tiene episodios).
- `last_episode_at`: fecha del episodio más reciente =
  `MAX(COALESCE(published_at, created_at))` sobre los episodios de la serie;
  `null` si la serie no tiene episodios.

El detalle `GET /api/admin/series/:id` NO SHALL incluir estos campos agregados.

#### Scenario: Creación de serie valida slug único

- **GIVEN** no hay series con el slug "blog"
- **WHEN** se llama a POST `/api/admin/series` con `slug="blog"`
- **THEN** 201 Created, serie devuelta
- **WHEN** se llama a POST nuevamente con el mismo slug
- **THEN** 409 Conflict

#### Scenario: Paginación con total real

- **Given** 25 series en la BD
- **When** `GET /api/admin/series?limit=10&offset=0`
- **Then** `items.length === 10`
- **And** `total === 25`

#### Scenario: Paginación con filtro por tipo

- **Given** 10 series de tipo `podcast` y 15 de tipo `post`
- **When** `GET /api/admin/series?type=podcast&limit=5&offset=0`
- **Then** `items.length === 5`
- **And** `total === 10`
- **And** todos los items tienen `type === "podcast"`

#### Scenario: Filtro por estado

- **Given** series con status `draft`, `published` y `archived`
- **When** `GET /api/admin/series?status=published`
- **Then** solo se devuelven series con `status === "published"`
- **And** `total` coincide con el número de series publicadas

#### Scenario: Offset en segunda página

- **Given** 25 series
- **When** `GET /api/admin/series?limit=10&offset=20`
- **Then** `items.length === 5`
- **And** `total === 25`

#### Scenario: DELETE archiva la serie conservando episodios

- **GIVEN** una serie publicada con 3 episodios
- **WHEN** se llama a `DELETE /api/admin/series/:id`
- **THEN** 200 con `{"ok":true,"status":"archived"}`
- **AND** `GET /api/admin/series/:id` devuelve la serie con `status:"archived"`
- **AND** los 3 episodios siguen listados en `GET /api/admin/series/:id/episodes`

#### Scenario: Archivar es idempotente

- **GIVEN** una serie ya con `status='archived'`
- **WHEN** se llama a `DELETE /api/admin/series/:id`
- **THEN** 200 (sin error)

#### Scenario: DELETE sobre serie inexistente devuelve 404

- **GIVEN** no existe serie con id 999999
- **WHEN** se llama a `DELETE /api/admin/series/999999`
- **THEN** 404

#### Scenario: Filtro por título

- **GIVEN** las series «Mi serie», «Otra cosa» y «Mi serie de prueba»
- **WHEN** se llama a `GET /api/admin/series?q=mi serie`
- **THEN** se devuelven «Mi serie» y «Mi serie de prueba»
- **And** `total === 2`
- **WHEN** se llama a `GET /api/admin/series?q=` (vacío)
- **THEN** se devuelven las 3 series (sin filtro de título)

#### Scenario: Listado incluye conteo y fecha del último episodio

- **GIVEN** una serie con 3 episodios, el más reciente con fecha effective
  2026-12-15
- **WHEN** se llama a `GET /api/admin/series`
- **THEN** el item de esa serie tiene `episodes_count === 3`
- **And** `last_episode_at` corresponde al 2026-12-15

#### Scenario: Serie sin episodios

- **GIVEN** una serie sin episodios
- **WHEN** se llama a `GET /api/admin/series`
- **THEN** el item de esa serie tiene `episodes_count === 0`
- **And** `last_episode_at` es `null`

#### Scenario: Obtener serie por slug

- **GIVEN** una serie con slug `mi-serie` que tiene intro, SEO y plantilla
- **WHEN** se llama a `GET /api/admin/series/by-slug/mi-serie`
- **THEN** 200 con la serie completa (incluye `intro_content_md`, `seo_title`,
  `seo_description` y `template`)
- **WHEN** se llama a `GET /api/admin/series/by-slug/no-existe`
- **THEN** 404