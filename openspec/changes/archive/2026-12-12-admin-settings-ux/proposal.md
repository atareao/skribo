# Proposal: Configuración en pestañas verticales, ordenada y con ayuda contextual

## Why
La página `/admin/settings` organiza las categorías en un `Collapse` y muestra cada campo con su **clave técnica** (p. ej. `general.site_url`), sin orden definido ni ayuda contextual. Es difícil de recorrer y poco autoexplicativa para quien administra el sitio.

## What Changes
- Sustituir el `Collapse` por **pestañas verticales** (`Tabs` con `tabPosition="left"`), una por categoría, con comportamiento responsive (pestañas horizontales desplazables por debajo de 768px).
- Ordenar **alfabéticamente** las categorías (pestañas) y los campos dentro de cada una.
- Mostrar por cada campo una **etiqueta amigable** en español en lugar de la clave técnica, con **fallback** a la clave cuando no esté catalogada.
- Añadir por campo un **icono de ayuda con tooltip** que explique qué es y qué formato espera.
- Nombres legibles para las categorías (pestañas).

## Capabilities

### Modified Capabilities
- `admin-settings`: se añade organización en pestañas verticales, orden alfabético y presentación con etiquetas amigables + tooltips. Se preservan los requisitos vigentes de guardado, enmascarado de secretos y prueba de integraciones.

## Impact
- `admin-ui/src/pages/Settings.tsx` (estructura de `Tabs`, orden, etiquetas/tooltips).
- `admin-ui/src/settings/catalog.ts` (nuevo: catálogo frontend clave → { categoría legible, etiqueta, tooltip }).
- `admin-ui/src/pages/Settings.test.tsx` (tests).
- Sin cambios en backend/API (solo presentación).
- `docs/admin-panel.md` (documentar el catálogo de etiquetas/tooltips).
