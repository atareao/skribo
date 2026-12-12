# PLAN-005: Panel admin completo (SPA React 19 + Ant Design v6)

**Issue:** #14 (https://github.com/atareao/skribo/issues/14)
**Status:** Pendiente de aprobación de la spec
**Objetivo:** Materializar el Panel admin completo (SPA React 19 + Ant Design v6) para Skribo, reemplazando el enrutamiento temporal basado en `window.location.pathname`.
**Alcance:** Implementar las 3 capacidades principales: `admin-shell`, `admin-posts`, y `admin-settings` siguiendo las convenciones de Skribo (Mobile-First, TS estricto, Vitest).
**No-goals:** No implementar integraciones externas (Matrix, Valet, etc.) en esta fase; solo la funcionalidad del panel.
**Artefactos:** `openspec/changes/admin-panel/proposal.md`, `openspec/changes/admin-panel/specs/.../spec.md`, `openspec/changes/admin-panel/tasks.md`, `docs/admin-panel.md` (decisiones de diseño).
**Tareas (Resumen):** Migrar a react-router, implementar lógica de sesión/autenticación, CRUD de posts con validaciones, y gestión de settings con enmascaramiento de secretos.
**Verificación de cierre:** `openspec validate admin-panel --strict` pasa; todas las tareas en `tasks.md` completadas; E2E check exitoso.
**Roadmap posterior:** Integraciones (MCP, media), migrador, despliegue en producción.