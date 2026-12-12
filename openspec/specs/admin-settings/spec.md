# admin-settings Specification

## Purpose
Implementar la interfaz de configuración del panel, asegurando el manejo seguro de secretos y la funcionalidad de prueba de integraciones.

## Requirements

### Requirement: Settings Form and Persistence
El formulario de settings SHALL cargar datos vía `GET /api/admin/settings` y persistir cambios vía `PUT /api/admin/settings`.

#### Scenario: Persistencia de cambio no secreto
- **GIVEN** El usuario carga los settings
- **WHEN** El usuario modifica un campo no secreto y guarda
- **THEN** El cambio se persiste en la base de datos.

### Requirement: Secret Masking
El cliente SHALL NO enviar valores de campos secretos en claro si el campo no ha sido tocado, respetando la respuesta de la API `{has_value:true,masked:"•••"}`.

#### Scenario: Campo secreto sin tocar
- **GIVEN** Un campo es marcado como secreto
- **WHEN** El usuario guarda el formulario sin modificar ese campo
- **THEN** La solicitud PUT NO incluye el valor en claro del campo secreto.

### Requirement: Integration Testing
El panel SHALL exponer botones de prueba para cada integración (`/settings/test/*`), mostrando el resultado (OK/Error) de la llamada API.

#### Scenario: Prueba de integración exitosa
- **GIVEN** Una integración está configurada
- **WHEN** El usuario presiona el botón de prueba
- **THEN** El panel muestra un resultado de éxito (OK).
