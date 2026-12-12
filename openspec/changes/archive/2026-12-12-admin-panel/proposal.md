# Proposal: Admin Panel Implementation

**Intent:** Materializar el Panel admin completo (SPA React 19 + Ant Design v6) para Skribo, reemplazando el enrutamiento temporal basado en `window.location.pathname`.
**Scope:** Implementar las 3 capacidades principales: `admin-shell`, `admin-posts`, y `admin-settings` siguiendo las convenciones de Skribo (Mobile-First, TS estricto, Vitest).
**Impact:** Refactorización del frontend de administración, migración de enrutamiento a `react-router-dom`, y tipado de APIs. Esto impacta directamente la capa de presentación y la interacción con las APIs existentes (`/api/admin/*`).
