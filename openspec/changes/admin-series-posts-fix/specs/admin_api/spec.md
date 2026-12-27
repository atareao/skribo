# admin_api — Delta

## MODIFIED Requirements

### Requirement: Gestión de Series

El sistema SHALL proveer CRUD completo de Series vía `/api/admin/series`:

- `GET /api/admin/series` — listado con paginación real en SQL (`limit`,
  `offset`) y filtros por `type` y `status`. La respuesta SHALL incluir
  `items`, `total` (recuento real con los mismos filtros, no `items.len()`),
  `limit` y `offset`.
- `POST /api/admin/series` — creación.
- `GET /api/admin/series/:id` — detalle.
- `PUT /api/admin/series/:id` — actualización.
- `DELETE /api/admin/series/:id` — eliminación (hard DELETE, como hoy).

Filtros:

- `type`: uno de `post`, `podcast`, `show` (los únicos del schema). Valor
  desconocido → fallback silencioso a `post` (comportamiento actual tolerante).
- `status`: uno de `draft`, `published`, `archived`. Valor desconocido →
  fallback silencioso a `draft` (comportamiento actual tolerante).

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