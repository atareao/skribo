# Proposal: Padding y espaciado coherentes en la vista de posts

## Why
El change `admin-spacing` (PLAN-013 / #45) unificó el espaciado de `Settings`, `PostEditor` y `Media`, pero **omitió la vista de lista de posts**. `admin-ui/src/pages/Posts.tsx`:

- Añade su propio `<div style={{ padding: '2rem' }}>` sobre el `Content` del shell, que ya aplica `padding: '1.5rem'` (`AdminLayout.tsx`) → **doble padding**, contrario al requisito *"Padding de página coherente / Sin doble padding"*.
- Compone cabecera, filtros y paginación con valores sueltos (`'0.5rem'`, `'1rem'`, `'1.5rem'`, `'300px'`) en lugar de tokens del tema.

Dashboard, Media y Settings se apoyan solo en el padding del shell; Posts es el único outlier.

## What Changes
- **Eliminar el padding de página propio** de la vista de posts: el ritmo lo marca el `Content` del shell (sin doble padding).
- **Sustituir los valores sueltos por tokens** del tema (`theme.useToken()`) en cabecera, bloque de filtros y paginación de la vista de posts.
- Añadir cobertura de test que fije el comportamiento (sin padding de página duplicado; espaciados desde tokens).

## Capabilities

### Modified Capabilities
- `admin-theme`: se extiende el espaciado coherente ya definido a la **vista de lista de posts** (sin doble padding respecto al shell y con separaciones tomadas de los tokens del tema), cerrando la excepción que quedó abierta en `admin-spacing`.

## Impact
- `admin-ui/src/pages/Posts.tsx` — padding de página y espaciados por tokens.
- `admin-ui/src/pages/Posts.test.tsx` — cobertura del comportamiento.
- `docs/admin-panel.md` — nota de la vista de posts.
- Sin cambios en backend/API ni en el contrato de datos.
