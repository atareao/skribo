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
La API admin SHALL gestionar episodios (`/series/:series_id/episodes`), incluyendo CRUD, publicación (`/episodes/:id/publish`) y reordenamiento (`/episodes/reorder`). La creación de episodios requiere metadatos específicos según el tipo de serie (`podcast` o `show`).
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
La API admin SHALL gestionar redirecciones (`/redirects`), incluyendo CRUD, con soporte para patrones dinámicos (`pattern`) que resuelven placeholders como `{number}` o `{slug}`.
#### Scenario: Patrón de redirección resuelve placeholders
- **GIVEN** redirección con `series_id=1`, `pattern="episodio/{number}"`, `to_path="/blog/{slug}/"`
- **WHEN** la solicitud coincide con serie 1 y ruta `/podcast/atareao/episodio/42/`
- **THEN** el middleware extrae `number=42`, encuentra el episodio, redirige a `/blog/episodio-42-slug/`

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
