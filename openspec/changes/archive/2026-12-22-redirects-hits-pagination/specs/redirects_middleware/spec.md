# Spec Delta — redirects_middleware

## ADDED Requirements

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
