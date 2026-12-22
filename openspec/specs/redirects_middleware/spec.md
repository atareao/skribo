# redirects_middleware Specification

## Purpose
Estandarizar la lógica de redirección en Skribo, implementando un middleware que prioriza las redirecciones específicas de series sobre las globales, normaliza las barras inclinadas finales y resuelve patrones dinámicos (slug/número/temporada) para garantizar la coherencia SEO y la correcta migración de URLs.

## Requirements

### Requirement: Priorización de Redirecciones
El middleware SHALL buscar y aplicar redirecciones en orden estricto: 1) Específicas de serie (usando `series_id`), 2) Globales (sin `series_id`), 3) Normalización de barra inclinada final, y 4) Continuar al siguiente manejador. El modelo de redirección debe incluir `from_path`, `to_path`, `status_code` (301, 302, 307, 308), `series_id` (opcional) y `pattern` (opcional).

#### Scenario: Redirección específica de serie tiene prioridad
- **GIVEN** una redirección global: `from="/episodio/1/"`, `to="/blog/primero/"`
- **AND** una redirección específica de serie (series_id=1): `from="/episodio/1/"`, `to="/podcast/atareao/episodio/1/"`
- **WHEN** se llama a GET `/podcast/atareao/episodio/1/`
- **THEN** se aplica la redirección específica de serie (301) a `/podcast/atareao/episodio/1/`

#### Scenario: Redirección global funciona
- **GIVEN** una redirección global: `from="/viejo-post/"`, `to="/blog/nuevo-post/"`, `series_id=NULL`
- **WHEN** se llama a GET `/viejo-post/`
- **THEN** se aplica la redirección 301 a `/blog/nuevo-post/`

### Requirement: Resolución de Patrones Dinámicos
El sistema SHALL resolver patrones dinámicos (`episodio/{number}` → `/blog/{slug}/`) mediante la extracción de valores del `from_path` (ej. número) y la consulta a la base de datos para obtener el valor correspondiente en el `to_path` (ej. slug), respetando la precedencia de la serie.

#### Scenario: Redirección de número a slug
- **GIVEN** la serie "atareao" (id=1) tiene episodio número=42 con slug="episodio-42-docker"
- **AND** una redirección: `series_id=1`, `pattern="episodio/{number}"`, `to_path="/blog/{slug}/"`, `status_code=301`
- **WHEN** se llama a GET `/podcast/atareao/episodio/42/`
- **THEN** se redirige 301 a `/blog/episodio-42-docker/`

#### Scenario: Redirección de slug a número
- **GIVEN** una redirección: `series_id=1`, `pattern="episodio/{slug}"`, `to_path="/podcast/atareao/episodio/{number}/"`
- **WHEN** se llama a GET `/podcast/atareao/episodio/episodio-42-docker/`
- **THEN** se redirige 301 a `/podcast/atareao/episodio/42/`

#### Scenario: Redirección con placeholder de temporada
- **GIVEN** una redirección: `pattern="temporada/{season}/episodio/{number}"`, `to_path="/blog/{slug}/"`
- **WHEN** se llama a GET `/tutorial/docker/temporada/1/episodio/3/`
- **AND** el episodio tiene temporada=1, número=3, slug="03-volumenes"
- **THEN** se redirige 301 a `/blog/03-volumenes/`

#### Scenario: Resolución de patrón falla
- **GIVEN** una redirección con patrón `episodio/{number}` pero el número 999 no existe
- **WHEN** se llama a GET `/podcast/atareao/episodio/999/`
- **THEN** la resolución de patrón devuelve `None`
- **AND** el middleware continúa al siguiente manejador (404) sin bucle de redirección

### Requirement: Normalización de URLs y Exclusiones
El sistema SHALL normalizar las URLs para asegurar que las rutas públicas sin extensión y sin barra inclinada final (ej. `/blog/post-sin-slash`) reciban un 301 a la versión con barra (`/blog/post-sin-slash/`), excluyendo rutas API (`/api/*`) y admin (`/admin*`).

#### Scenario: Normalización de barra inclinada
- **GIVEN** no hay redirección que coincida con `/blog/post-sin-slash`
- **AND** no tiene extensión, no es `/api/`, ni `/admin`
- **WHEN** se llama a GET `/blog/post-sin-slash`
- **THEN** se redirige 301 a `/blog/post-sin-slash/`

#### Scenario: Exclusión de rutas API y Admin
- **WHEN** se llama a GET `/api/admin/series` (sin barra inclinada final)
- **THEN** NO se aplica redirección 301 (rutas API excluidas)
- **WHEN** se llama a GET `/admin/series` (sin barra inclinada final)
- **THEN** NO se aplica redirección 301 (rutas admin excluidas)

### Requirement: Manejo de Errores y Continuidad
El middleware SHALL garantizar que, si ninguna redirección coincide, el flujo continúe al siguiente manejador (ej. 404), y que la resolución de patrones falle de manera controlada sin causar bucles.

#### Scenario: Sin redirección → 404
- **GIVEN** no hay redirección que coincida con `/inexistente/`
- **WHEN** se llama a GET `/inexistente/`
- **THEN** se devuelve 404 Not Found
- **AND** se renderiza la plantilla de 404 (o `page_detail('404')`)

#### Scenario: Exclusión de bucle de redirección
- **GIVEN** una redirección con patrón `episodio/{number}` pero el número 999 no existe
- **WHEN** se llama a GET `/podcast/atareao/episodio/999/`
- **THEN** la resolución de patrón falla
- **AND** NO se produce un bucle de redirección

### Requirement: Contaje de hits en resolución
El sistema SHALL incrementar el contador `hits` de una redirección cada vez que sirva una redirección pública —ya sea por coincidencia exacta de `from_path` o por resolución de patrón— mediante una escritura en `write_pool`. Las lecturas de la API admin NO SHALL incrementar `hits`. Las redirecciones creadas SHALL empezar con `hits=0`.

#### Scenario: Coincidencia exacta incrementa hits
- **GIVEN** una redirección exacta con `hits=0`
- **WHEN** se llama a GET a su `from_path` por la ruta pública
- **THEN** se sirve la redirección configurada (301/302/307/308)
- **AND** `hits` pasa a 1

#### Scenario: Resolución de patrón incrementa hits
- **GIVEN** una redirección con patrón y `hits=2`
- **WHEN** se sirve su primera resolución de patrón
- **THEN** `hits` pasa a 3

#### Scenario: Lecturas admin no incrementan
- **GIVEN** una redirección con `hits=7`
- **WHEN** se llama a GET `/api/admin/redirects/{id}` o al listado admin
- **THEN** `hits` sigue en 7

#### Scenario: Creación empieza en cero
- **WHEN** se crea una redirección vía POST `/api/admin/redirects`
- **THEN** la entrada devuelta tiene `hits=0`
