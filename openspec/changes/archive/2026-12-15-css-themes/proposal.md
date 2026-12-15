# Proporción: Sistema de Temas CSS Versionados para Skribo

## Why

El CMS Skribo actualmente no tiene un mecanismo estructurado para gestionar estilos CSS globales en la parte pública. Los estilos vienen embedinados en el binary o se servirían inline, lo que dificulta:
- El cacheo HTTP adecuado (no hay ficheros CSS cacheables)
- La edición de estilos por parte del admin sin tocar código
- La posibilidad de tener múltiples temas (light/dark/custom) coexistiendo

Esta característica es necesaria para permitir que el admin del sitio pueda cambiar el estilo visual del blog desde la interfaz administrativa, manteniendo un cacheo adecuado y un versionado controlado.

## What Changes

### Nuevas Capacidades

- **Tabla `css_versions` en la BD**: Nueva tabla para almacenar versiones de CSS con nombre, contenido, estado activo/default y metadatos.
- **Endpoints API `/api/css/*`**: Nuevos endpoints para servir CSS versionados con cabeceras HTTP de cacheo apropiadas.
  - `GET /api/css/active` - Devuelve el CSS actualmente activo
  - `GET /api/css/{nombre}` - Devuelve CSS por nombre ('global', 'dark', 'light', 'custom')
  - `PUT /api/css/{nombre}` - Admin actualiza el CSS de ese nombre
  - `POST /api/css` - Crea nueva versión de CSS
  - `DELETE /api/css/{nombre}` - Desactiva/borra versión
  - `GET /api/css` - Lista todas las versiones con metadatos
- **UI en panel de admin**: Nueva sección en Ajustes → Temas CSS para crear/editar/eliminar versiones
- **Integración en plantillas públicas**: Las plantillas incluyen `<link rel="stylesheet" href="/api/css/active">` en lugar de estilos inline o ficheros estáticos

### Modified Capabilities

- Sin modifications a specs existentes (este es un feature nuevo, no un cambio de requerimientos en specs ya definidos).

### Capabilities New:

1. **css-themes/versions**: Gestión de versiones de CSS en la base de datos SQLite
2. **api/css-endpoints**: Nuevos endpoints bajo la API pública del CMS
3. **admin/css-ui**: Interfaz administrativa para gestionar temas CSS

## Impact

- **Base de datos**: Nueva tabla `css_versions` en SQLite (migración adicionable)
- **Backend Rust**: 6 nuevos endpoints API bajo la ruta `/api/css/`
- **Frontend Admin**: Nueva sección en el panel de administración
- **Frontend Público**: Las plantillas incluyen `<link rel="stylesheet" href="/api/css/active">`
- **Performance**: CSS ahora es cacheable por el navegador con cabeceras `Cache-Control: max-age=31536000`
- **Futuro**: Fácil añadir `/api/css/dark`, `/api/css/print`, `/api/css/rtl` etc.

---
