# Spec Delta

## Purpose
Mejorar la usabilidad del panel de configuración: pestañas verticales por categoría, orden alfabético y etiquetas amigables con ayuda contextual, sin alterar el guardado ni el manejo de secretos.

## ADDED Requirements

### Requirement: Pestañas verticales por categoría
El panel de configuración SHALL organizar las categorías en pestañas verticales (`Tabs` con `tabPosition="left"`), mostrando una categoría por pestaña; por debajo de 768px SHALL usar pestañas horizontales desplazables.

#### Scenario: Cambio de categoría
- **GIVEN** el usuario en `/admin/settings`
- **WHEN** selecciona una pestaña de categoría
- **THEN** se muestran los campos de esa categoría y solo esos

#### Scenario: Responsive en móvil
- **GIVEN** una pantalla de menos de 768px
- **WHEN** se renderiza la configuración
- **THEN** las pestañas se muestran en orientación horizontal desplazable

### Requirement: Orden alfabético
Las categorías (pestañas) y los campos dentro de cada categoría SHALL mostrarse en orden alfabético según su etiqueta amigable.

#### Scenario: Categorías ordenadas
- **GIVEN** las categorías disponibles
- **WHEN** se renderiza la configuración
- **THEN** las pestañas aparecen ordenadas alfabéticamente por su nombre legible

#### Scenario: Campos ordenados
- **GIVEN** una categoría con varios campos
- **WHEN** se muestra su pestaña
- **THEN** los campos aparecen ordenados alfabéticamente por su etiqueta amigable

### Requirement: Etiquetas amigables y tooltips
Cada campo SHALL mostrar una etiqueta amigable en español en lugar de su clave técnica, y un icono de ayuda con tooltip que explique qué es el campo. SHALL existir una etiqueta y un tooltip para cada clave conocida; para claves no catalogadas SHALL usarse la clave como fallback.

#### Scenario: Etiqueta amigable
- **GIVEN** el campo `general.site_url`
- **WHEN** se renderiza
- **THEN** se muestra su etiqueta legible (p. ej. «URL del sitio») en lugar de la clave técnica

#### Scenario: Tooltip explicativo
- **GIVEN** un campo con tooltip catalogado
- **WHEN** el usuario enfoca o pasa el cursor por el icono de ayuda
- **THEN** se muestra una descripción de qué es el campo

#### Scenario: Clave no catalogada
- **GIVEN** una clave sin entrada en el catálogo
- **WHEN** se renderiza el campo
- **THEN** se usa la clave técnica como etiqueta, sin romper la vista
