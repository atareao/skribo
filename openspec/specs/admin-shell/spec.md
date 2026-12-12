# admin-shell Specification

## Purpose
Implementar el enrutamiento SPA robusto y el guard de sesión para el panel de administración, migrando de enrutamiento temporal a react-router-dom.

## Requirements

### Requirement: React Router Integration
El panel de administración SHALL migrar su enrutamiento de `window.location.pathname` a `react-router-dom` (versión compatible con React 19, investigada y justificada en docs/admin-panel.md).

#### Scenario: Navegación SPA
- **GIVEN** El usuario está en `/admin`
- **WHEN** El usuario navega a `/admin/posts`
- **THEN** La vista se renderiza sin recarga de página.

### Requirement: Session Guard
El shell SHALL integrar `AuthContext` para proteger las rutas, redirigiendo a `/admin/login` si la sesión es inválida o inexistente.

#### Scenario: Acceso sin sesión
- **GIVEN** El usuario intenta acceder a `/admin/posts` sin `skribo_session`
- **WHEN** El componente de shell intenta renderizar
- **THEN** El usuario es redirigido a `/admin/login`.

### Requirement: Typed API Client
El cliente API SHALL ser tipado y manejar de forma segura los estados de carga, error (401/403/5xx) y parseo JSON.

#### Scenario: 401 durante uso
- **GIVEN** El usuario está en el shell con sesión válida
- **WHEN** Una llamada API retorna 401
- **THEN** El usuario es redirigido a `/admin/login` y se maneja el reintento si es apropiado.
