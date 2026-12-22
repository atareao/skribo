# Spec Delta — admin_api

## MODIFIED Requirements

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
