# Spec Delta

## ADDED Requirements

### Requirement: Bloqueo de navegación SPA con cambios sin guardar
El editor de posts SHALL bloquear la navegación SPA (cambio de ruta dentro de `/admin`) cuando existan cambios sin guardar (`isDirty`), mostrando una confirmación que permita **quedarse** o **salir** (descartar). SHALL mantener el aviso `beforeunload` para recarga/cierre de pestaña.

#### Scenario: Navegación SPA con cambios sucios pide confirmación
- **GIVEN** el usuario ha modificado un post y `isDirty` es true
- **WHEN** pulsa un enlace del menú u otra ruta SPA
- **THEN** se muestra confirmación y la navegación queda bloqueada hasta elegir
- **AND** si elige quedarse, permanece en el editor con los cambios
- **AND** si elige salir, navega y se descartan los cambios no guardados

#### Scenario: Navegación sin cambios fluye normal
- **GIVEN** `isDirty` es false
- **WHEN** el usuario navega a otra ruta
- **THEN** la navegación ocurre sin confirmación

#### Scenario: beforeunload se mantiene
- **GIVEN** `isDirty` es true
- **WHEN** el usuario intenta recargar/cerrar
- **THEN** el navegador muestra su aviso nativo (comportamiento actual preservado)
