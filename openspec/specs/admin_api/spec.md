# admin_api Specification

## Purpose
Define la API REST JSON para la gestión de series, episodios, páginas, comentarios, redirecciones y configuraciones en Skribo, asegurando la integridad de los datos y la seguridad mediante OIDC.

## Requirements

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

### Requirement: Gestión de Episodios
La API admin SHALL gestionar episodios (`/series/:series_id/episodes`), incluyendo CRUD, publicación (`/episodes/:id/publish`), reordenamiento (`/episodes/reorder`), edición completa vía PUT y resolución por slug (`/episodes/by-slug/:series_slug/:episode_slug`). La creación de episodios requiere metadatos específicos según el tipo de serie (`podcast` o `show`). GET `/episodes/by-slug/:series_slug/:episode_slug` SHALL resolver el episodio a partir del slug de su serie y del slug del episodio, devolviendo `{episode, prev, next}`: el episodio completo y sus vecinos por orden temporada→número dentro de la serie (`prev`/`next` = `{id, title, slug, season, number}` o `null` en los extremos, sin-envolver); 404 si la serie o el episodio no existen por slug. PUT `/episodes/{id}` SHALL respetar y persistir `published_at`, `scheduled_at` y `series_id` cuando vienen en el payload, SHALL aplicar la máquina de estados de episodios (`draft`, `published`, `scheduled`, `archived`) y SHALL rechazar con 4xx las transiciones inválidas y los datos inconsistentes.

#### Scenario: Creación de episodio genera número automáticamente
- **GIVEN** una serie con 3 episodios (números 1, 2, 3)
- **WHEN** se llama a POST `/api/admin/series/1/episodes` sin campo `number`
- **THEN** 201 Created, episodio con `number=4`
- **AND** `season=1` (por defecto)
- **AND** `slug` auto-generado desde el título si no se proporciona

#### Scenario: Creación de episodio podcast requiere meta de audio
- **GIVEN** tipo de serie = `podcast`
- **WHEN** se intenta POST episodio con `meta.audio = null`
- **THEN** 400 Bad Request: "meta de audio requerida para serie podcast"

#### Scenario: Creación de episodio show requiere meta de video
- **GIVEN** tipo de serie = `show`
- **WHEN** se intenta POST episodio con `meta.video = null`
- **THEN** 400 Bad Request: "meta de video requerida para serie show"

#### Scenario: Publicar episodio establece published_at
- **GIVEN** episodio en borrador
- **WHEN** se llama a POST `/episodes/1/publish` con `{published_at: "now"}`
- **THEN** estado del episodio = `published`, `published_at` = `now`
- **AND** índice FTS5 actualizado
- **AND** sitemap/feeds regenerados (eventualmente)

#### Scenario: Reordenar episodios actualiza sort_order
- **GIVEN** 3 episodios con `sort_order` [0, 1, 2]
- **WHEN** se llama a POST `/episodes/reorder` con `episode_orders=[{id:3,sort_order:0},{id:1,sort_order:1},{id:2,sort_order:2}]`
- **THEN** `sort_order` actualizado según lo indicado
- **AND** GET `/series/1/episodes` devuelve el nuevo orden

#### Scenario: PUT actualiza published_at y series_id
- **GIVEN** un episodio en la serie 1 con `published_at` NULL
- **WHEN** se llama a PUT `/api/admin/episodes/1` con `series_id=2` (serie existente) y `published_at="2026-01-15T10:00:00Z"`
- **THEN** 200 OK, episodio con `series_id=2` y `published_at` persistida
- **AND** la meta se revalida contra el tipo de la serie destino

#### Scenario: PUT rechaza fecha con formato inválido
- **WHEN** se llama a PUT `/episodes/1` con `published_at` o `scheduled_at` que no es RFC3339
- **THEN** 400 Bad Request

#### Scenario: Mover de serie valida integridad
- **GIVEN** un episodio en la serie 1
- **WHEN** se llama a PUT con `series_id=99` y la serie 99 no existe
- **THEN** 404 Not Found
- **WHEN** el episodio colisiona en `slug` o `number` con otro episodio de la serie destino
- **THEN** 409 Conflict
- **WHEN** la meta no cumple los requisitos del tipo de la serie destino (podcast→audio, show→video)
- **THEN** 400 Bad Request

#### Scenario: Despublicar episodio
- **GIVEN** un episodio en estado `published`
- **WHEN** se llama a PUT `/api/admin/episodes/1` con `status="draft"`
- **THEN** 200 OK, estado = `draft`, `published_at` se conserva (histórico)
- **AND** el episodio deja de aparecer en los listados públicos

#### Scenario: Programar episodio exige fecha
- **GIVEN** un episodio en `draft` sin `scheduled_at`
- **WHEN** se llama a PUT con `status="scheduled"` y sin `scheduled_at`
- **THEN** 400 Bad Request
- **WHEN** se llama a PUT con `status="scheduled"` y `scheduled_at="2026-02-01T09:00:00Z"`
- **THEN** 200 OK, estado = `scheduled`, `scheduled_at` persistida

#### Scenario: PUT status=published asegura fecha
- **GIVEN** un episodio `draft` nunca publicado (sin `published_at`)
- **WHEN** se llama a PUT con `status="published"` y sin `published_at`
- **THEN** 200 OK, estado = `published`, `published_at` = momento actual

#### Scenario: Transiciones inválidas desde archived
- **GIVEN** un episodio en estado `archived`
- **WHEN** se llama a PUT con `status="published"` o `status="scheduled"`
- **THEN** 400 Bad Request
- **WHEN** se llama a PUT con `status="draft"` (restaurar)
- **THEN** 200 OK, estado = `draft`

#### Scenario: Listado de episodios pagina en backend con total real

- **GIVEN** una serie con 25 episodios
- **WHEN** se llama a GET `/api/admin/series/1/episodes?limit=10&offset=0`
- **THEN** 200 OK, `items.length === 10`
- **AND** `total === 25` (conteo real, no tamaño de página)
- **AND** `limit === 10` y `offset === 0`

#### Scenario: Offset en segunda página de episodios

- **GIVEN** una serie con 25 episodios
- **WHEN** se llama a GET `/api/admin/series/1/episodes?limit=10&offset=20`
- **THEN** `items.length === 5`
- **AND** `total === 25`

#### Scenario: Filtros de episodios por temporada, número, estado y título

- **GIVEN** una serie con episodios en temporadas 1 y 2, estados mixed y títulos "Docker desde cero" y "Podcast semanal"
- **WHEN** se llama a GET con `?season=2`
- **THEN** solo episodios de temporada 2 y `total` correcto
- **WHEN** se llama a GET con `?number=3`
- **THEN** solo el episodio número 3
- **WHEN** se llama a GET con `?status=published`
- **THEN** solo episodios publicados
- **WHEN** se llama a GET con `?q=DOCKER`
- **THEN** solo "Docker desde cero" (búsqueda case-insensitive)

#### Scenario: Orden por defecto conserva el orden original

- **GIVEN** una serie con episodios de temporadas 1 y 2
- **WHEN** se llama a GET sin params de orden
- **THEN** el primer item conserva el orden original (`sort_order ASC, season ASC, number ASC`), preservando la paginación pública de la landing y el drag-drop

#### Scenario: Orden explícito por campo y dirección

- **GIVEN** una serie con varios episodios
- **WHEN** se llama a GET con `?sort=title&order=asc`
- **THEN** los items vienen ordenados por título ascendente
- **WHEN** se llama a GET con `?sort=season&order=desc`
- **THEN** los items vienen por temporada descendente, con `number DESC` como desempate
- **WHEN** se llama a GET con `sort` o `order` inválidos
- **THEN** se aplica el default (orden original) sin error

#### Scenario: Obtener episodio por slug de serie con vecinos
- **GIVEN** una serie con slug `mi-serie` y episodios (T1N1 `ep-uno`, T1N2 `ep-dos`, T2N1 `ep-tres`)
- **WHEN** se llama a GET `/api/admin/episodes/by-slug/mi-serie/ep-dos`
- **THEN** 200 OK con el campo `episode` completo
- **AND** `prev` = `{id, title, slug: "ep-uno", season: 1, number: 1}`
- **AND** `next` = `{id, title, slug: "ep-tres", season: 2, number: 1}`
- **WHEN** se pide `ep-uno` (primer episodio por season→number)
- **THEN** `prev` es `null`
- **WHEN** se pide `ep-tres` (último episodio)
- **THEN** `next` es `null`
- **WHEN** la serie o el episodio no existen por slug
- **THEN** 404 Not Found

### Requirement: Gestión de Páginas
La API admin SHALL gestionar páginas estáticas (`/pages`), incluyendo CRUD completo, con soporte para la selección de plantillas (ej. `page.html.j2`) y metadatos SEO.
#### Scenario: Gestión de páginas
- **GIVEN** páginas existen
- **WHEN** se realiza una operación CRUD (GET/POST/PUT/DELETE)
- **THEN** la API responde con el código de estado apropiado (200/201/204/400) y mantiene la integridad de los datos.

### Requirement: Gestión de Comentarios
La API admin SHALL gestionar comentarios (`/comments`), incluyendo listado, creación de respuestas (`/comments/:id/reply`), y acciones de moderación (aprobar/spam/eliminar), filtrando por estado y episodio.
#### Scenario: Listado de comentarios filtra por estado y episodio
- **WHEN** se llama a GET `/comments?status=pending&episode_id=5`
- **THEN** devuelve solo comentarios pendientes para el episodio 5
- **AND** paginado

### Requirement: Gestión de Redirecciones
La API admin SHALL gestionar redirecciones (`/redirects`), incluyendo CRUD, con soporte para patrones dinámicos (`pattern`) que resuelven placeholders como `{number}` o `{slug}`. El listado SHALL paginar en SQL (LIMIT/OFFSET con COUNT real) sin cargar la tabla completa, y cada entrada SHALL exponer el contador `hits` de solo lectura (número de veces que la redirección fue servida públicamente).

#### Scenario: Patrón de redirección resuelve placeholders
- **GIVEN** redirección con `series_id=1`, `pattern="episodio/{number}"`, `to_path="/blog/{slug}/"`
- **WHEN** la solicitud coincide con serie 1 y ruta `/podcast/atareao/episodio/42/`
- **THEN** el middleware extrae `number=42`, encuentra el episodio, redirige a `/blog/episodio-42-slug/`

#### Scenario: Listado pagina en SQL con total real
- **GIVEN** 25 redirecciones en la base de datos
- **WHEN** se llama a GET `/api/admin/redirects?limit=10&offset=10`
- **THEN** 200 OK con exactamente 10 items (la página pedida)
- **AND** `total` = 25 (recuento real de la tabla, no el tamaño de la página)
- **AND** la consulta SQL usa LIMIT/OFFSET (no se carga la tabla completa en memoria)

#### Scenario: Compat legacy de parámetros de paginación
- **GIVEN** 25 redirecciones en la base de datos
- **WHEN** se llama a GET `/api/admin/redirects` sin parámetros, o con `limit=0`, o con `limit=500`, o con `offset=-5`
- **THEN** se aplica limit=20, offset=0 (valores por defecto/normalizados de la compat legacy vigente)
- **AND** la forma de respuesta sigue siendo `{items, total, limit, offset}`

#### Scenario: hits expuesto de solo lectura
- **GIVEN** una redirección con `hits=5`
- **WHEN** se llama a GET `/api/admin/redirects` o GET `/api/admin/redirects/{id}`
- **THEN** la entrada incluye `hits: 5`
- **WHEN** se llama a PUT `/api/admin/redirects/{id}` con cualquier payload válido
- **THEN** `hits` no se modifica por la edición

### Requirement: Gestión de Configuración y Seguridad
La API admin SHALL exponer endpoints para obtener y actualizar configuraciones (`/settings`), y garantizar que los secretos (`smtp_pass`, `mastodon_access_token`) nunca se devuelvan en claro. La autenticación requiere OIDC (Pocket ID).
#### Scenario: Configuración nunca devuelve secretos
- **WHEN** se llama a GET `/settings`
- **THEN** `smtp_pass` y `mastodon_access_token` son `null` o enmascarados (`•••`)
- **AND** `has_value: true` si están configurados
#### Scenario: Autenticación
- **GIVEN** acceso a la API
- **WHEN** se realiza cualquier llamada
- **THEN** requiere `Authorization: Bearer <skribo_session>` (OIDC)

### Requirement: Plantillas en Series
La API admin SHALL aceptar en el payload de creación y actualización de serie los campos opcionales `template` (ausente o cadena vacía → `'series.html'`) y `episode_template` (null o cadena vacía → NULL). SHALL validar `template` contra `{series.html}` ∪ ad-hoc existentes y `episode_template` contra `{post.html, podcast.html, show.html, detail.html}` ∪ ad-hoc o NULL; un valor fuera de esos conjuntos SHALL devolver error de validación (`AppError::Validation`, 422/400) sin persistir cambios. La respuesta de serie SHALL incluir `template: String` y `episode_template: Option<String>`.

#### Scenario: Creación de serie con plantillas válidas
- **GIVEN** un admin autenticado y una ad-hoc `landing.html` vigente
- **WHEN** se llama a `POST /api/admin/series` con `{slug, type, title, template: "landing.html", episode_template: "podcast.html"}`
- **THEN** 201 Created y la respuesta incluye `template = "landing.html"` y `episode_template = "podcast.html"`

#### Scenario: Creación sin plantillas usa defaults
- **GIVEN** un admin autenticado
- **WHEN** se llama a `POST /api/admin/series` sin los campos `template` ni `episode_template`
- **THEN** 201 Created con `template = "series.html"` y `episode_template = null`

#### Scenario: Valor no seleccionable rechazado
- **GIVEN** un admin autenticado
- **WHEN** se crea o actualiza una serie con `template = "podcast.html"` o `episode_template = "home.html"`
- **THEN** la API responde error de validación (422/400) con mensaje descriptivo
- **AND** la serie no se crea ni se modifica

#### Scenario: Update sin el campo conserva el valor actual
- **GIVEN** una serie con `template = "landing.html"` y `episode_template = "show.html"`
- **WHEN** se llama a `PUT /api/admin/series/{id}` con un payload que no incluye esos campos
- **THEN** 200 OK y la serie conserva ambos valores

#### Scenario: Update a null vacía episode_template
- **GIVEN** una serie con `episode_template = "show.html"`
- **WHEN** se llama a `PUT /api/admin/series/{id}` con `episode_template: null` (o `""`)
- **THEN** 200 OK y `episode_template` queda NULL (automático)

### Requirement: Plantilla en Episodios
La API admin SHALL gestionar la plantilla del episodio bajo el campo `template: Option<String>`: null o cadena vacía significan automático (NULL en BD); si viene un valor, SHALL validarse contra `{post.html, podcast.html, show.html, detail.html}` ∪ ad-hoc existentes y un valor inválido —incluido `episode.html`— SHALL devolver error de validación sin persistir. En `PUT`, si el campo no viene en el payload SHALL conservarse el valor actual. La respuesta de episodio SHALL serializar `template: Option<String>` en lugar de `template_name: String`.

#### Scenario: Creación de episodio con plantilla válida
- **GIVEN** un admin autenticado y una serie existente
- **WHEN** se llama a `POST /api/admin/series/{id}/episodes` con `template = "detail.html"`
- **THEN** 201 Created y la respuesta incluye `template = "detail.html"`

#### Scenario: null o cadena vacía significan automático
- **GIVEN** un admin autenticado
- **WHEN** se crea un episodio con `template = null` o `template = ""`
- **THEN** 201 Created y en BD `episodes.template IS NULL`

#### Scenario: episode.html rechazado como valor explícito
- **GIVEN** un admin autenticado
- **WHEN** se crea o actualiza un episodio con `template = "episode.html"`
- **THEN** la API responde error de validación (422/400)
- **AND** el episodio no se crea ni se modifica

#### Scenario: Valor no seleccionable rechazado
- **GIVEN** un admin autenticado y una ad-hoc `landing.html` borrada
- **WHEN** se intenta asignar `template = "landing.html"` a un episodio
- **THEN** la API responde error de validación sin persistir

#### Scenario: Update sin el campo conserva la plantilla actual
- **GIVEN** un episodio con `template = "detail.html"`
- **WHEN** se llama a `PUT /api/admin/episodes/{id}` con un payload que no incluye `template`
- **THEN** 200 OK y el episodio conserva `template = "detail.html"`

#### Scenario: Respuesta serializa template opcional
- **GIVEN** un episodio con `template IS NULL`
- **WHEN** se hace `GET /api/admin/episodes/{id}` o se lista la serie
- **THEN** el JSON incluye `"template": null`
- **AND** no incluye la clave `template_name`
