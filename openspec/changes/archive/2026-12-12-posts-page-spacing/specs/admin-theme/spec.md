# Spec Delta

## Purpose
Cerrar la excepción que dejó abierta `admin-spacing`: la vista de lista de posts debe compartir el mismo ritmo de padding y espaciado que el resto del panel.

## MODIFIED Requirements

### Requirement: Padding de página coherente
Las páginas del panel SHALL aplicar un padding coherente con el shell, sin duplicarlo, y las secciones/cards SHALL compartir el mismo ritmo de espaciado. La vista de lista de posts SHALL apoyarse en el padding del `Content` del shell y NO añadir un padding de página propio, y sus separaciones internas (cabecera, filtros, paginación) SHALL tomarse de los tokens del tema.

#### Scenario: Sin doble padding
- **GIVEN** una página dentro del shell
- **WHEN** se renderiza
- **THEN** el contenido no acumula dos paddings externos

#### Scenario: La vista de posts no añade padding de página propio
- **GIVEN** el usuario en `/admin/posts`
- **WHEN** la vista de lista renderiza dentro del shell
- **THEN** no aplica un padding de página propio (el ritmo externo lo marca el `Content`)

#### Scenario: Espaciados de la vista desde tokens
- **GIVEN** la vista de lista de posts con su cabecera, filtros y paginación
- **WHEN** se renderiza
- **THEN** las separaciones verticales/horizontales se derivan de los tokens del tema, no de valores sueltos por página
