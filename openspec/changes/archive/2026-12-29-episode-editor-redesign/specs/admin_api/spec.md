# admin_api delta — episode-editor-redesign

## MODIFIED Requirements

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
