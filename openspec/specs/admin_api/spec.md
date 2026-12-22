# admin_api Specification

## Purpose
Define la API REST JSON para la gestión de series, episodios, páginas, comentarios, redirecciones y configuraciones en Skribo, asegurando la integridad de los datos y la seguridad mediante OIDC.

## Requirements

### Requirement: Gestión de Series
La API admin SHALL exponer CRUD completo para series (`/series`), incluyendo endpoints para listar, crear, obtener, actualizar y eliminar series, soportando paginación y filtros (tipo, estado). La creación requiere un `slug` único y un tipo (`SeriesType`) definido, y la eliminación es suave (`status=archived`) a menos que existan episodios.
#### Scenario: Creación de serie valida slug único
- **GIVEN** no hay series con el slug "blog"
- **WHEN** se llama a POST `/api/admin/series` con `slug="blog"`
- **THEN** 201 Created, serie devuelta
- **WHEN** se llama a POST nuevamente con el mismo slug
- **THEN** 409 Conflict

### Requirement: Gestión de Episodios
La API admin SHALL gestionar episodios (`/series/:series_id/episodes`), incluyendo CRUD, publicación (`/episodes/:id/publish`), reordenamiento (`/episodes/reorder`) y edición completa vía PUT. La creación de episodios requiere metadatos específicos según el tipo de serie (`podcast` o `show`). PUT `/episodes/{id}` SHALL respetar y persistir `published_at`, `scheduled_at` y `series_id` cuando vienen en el payload, SHALL aplicar la máquina de estados de episodios (`draft`, `published`, `scheduled`, `archived`) y SHALL rechazar con 4xx las transiciones inválidas y los datos inconsistentes.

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
