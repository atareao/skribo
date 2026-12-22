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

### Requirement: Página de redirecciones en el panel
El panel admin SHALL incluir una página `/admin/redirects` accesible desde el menú lateral (icono, label "Redirecciones") con: tabla paginada (from → to, status, creado), botón "Nueva redirección", formulario crear/editar (modal o página) con campos `from_path`, `to_path`, `status_code` (select 301/302/307/308), validación cliente (path absoluto, same-site), feedback de errores del backend (400 path inseguro, self-loop, duplicado), botón eliminar con confirmación.

#### Scenario: Acceso desde el menú
- **GIVEN** el usuario en `/admin`
- **WHEN** hace clic en "Redirecciones" en el menú
- **THEN** navega a `/admin/redirects` y ve la tabla

#### Scenario: Crear redirección
- **GIVEN** el usuario en `/admin/redirects`
- **WHEN** pulsa "Nueva", rellena `from_path="/old/"`, `to_path="/new/"`, `status_code=301` y guarda
- **THEN** la tabla muestra la nueva fila y el backend responde 201

#### Scenario: Error de validación mostrado
- **GIVEN** el usuario introduce `to_path="https://evil.com"`
- **WHEN** intenta guardar
- **THEN** ve el error "Destino no seguro: debe ser path relativo same-site" (o similar) sin recargar

#### Scenario: Eliminar con confirmación
- **GIVEN** una fila en la tabla
- **WHEN** pulsa el botón eliminar y confirma
- **THEN** la fila desaparece y el backend responde 204
