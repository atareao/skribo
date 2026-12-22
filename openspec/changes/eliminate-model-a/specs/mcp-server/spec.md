# Spec Delta

## REMOVED Requirements

### Requirement: Content Tools

## ADDED Requirements

### Requirement: Content Tools (Modelo B)
Las herramientas MCP de contenido SHALL operar sobre el Modelo B: listar/leer/crear/actualizar/borrar series, episodios y páginas, y buscar vía `episodes_fts`. Las herramientas `list_posts`/`get_post`/`search_posts`/`create_post`/`update_post`/`delete_post` SHALL retirarse.

#### Scenario: Listar episodios
- **GIVEN** episodios existentes en la BD
- **WHEN** se invoca la herramienta de listado de episodios
- **THEN** devuelve `{items, total, limit, offset}` sobre `episodes`

#### Scenario: Búsqueda vía MCP
- **WHEN** un cliente MCP invoca la búsqueda de contenido
- **THEN** usa `episodes_fts` y devuelve series/episodios

#### Scenario: Error de dominio como tool error
- **GIVEN** parámetros inválidos
- **WHEN** se invoca una herramienta de contenido
- **THEN** devuelve un tool error de dominio
