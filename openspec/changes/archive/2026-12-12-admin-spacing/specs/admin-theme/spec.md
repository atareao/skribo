# Spec Delta

## Purpose
Unificar el espaciado de los campos del panel: una única separación etiqueta↔control y entre campos, un padding de página coherente y colores de ayuda tomados del tema, en claro y oscuro.

## ADDED Requirements

### Requirement: Espaciado consistente de los campos
Todo campo del panel SHALL mostrar su etiqueta separada de su control por una separación constante y cada campo SHALL distar de los demás una separación vertical constante, tomadas de los tokens del tema (`theme.useToken()`), en lugar de valores sueltos por página.

#### Scenario: Etiqueta separada del control
- **GIVEN** un campo con etiqueta y control
- **WHEN** se renderiza
- **THEN** la etiqueta queda por encima del control con una separación visible y constante

#### Scenario: Campos con separación uniforme
- **GIVEN** una sección con varios campos
- **WHEN** se renderiza
- **THEN** la separación vertical entre campos es la misma para todos

### Requirement: Componente de campo compartido
Los campos de `Settings`, `PostEditor` y `Media` SHALL componerse con un componente compartido `FormField` (etiqueta + tooltip de ayuda opcional + control) que preserve `htmlFor`/`id` y el nombre accesible de cada control.

#### Scenario: FormField preserva la asociación etiqueta-control
- **GIVEN** un `FormField` con `label` y `htmlFor`
- **WHEN** se renderiza un control con ese `id`
- **THEN** el control queda asociado a su etiqueta (nombre accesible derivado del `<label>`)

#### Scenario: Tooltip de ayuda opcional
- **GIVEN** un `FormField` con tooltip
- **WHEN** el usuario enfoca o pasa el cursor por el icono de ayuda
- **THEN** se muestra la ayuda, con color tomado del tema (contraste correcto en claro y oscuro)

### Requirement: Padding de página coherente
Las páginas del panel SHALL aplicar un padding coherente con el shell, sin duplicarlo, y las secciones/cards SHALL compartir el mismo ritmo de espaciado.

#### Scenario: Sin doble padding
- **GIVEN** una página dentro del shell
- **WHEN** se renderiza
- **THEN** el contenido no acumula dos paddings externos