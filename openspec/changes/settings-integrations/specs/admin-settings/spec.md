# Spec Delta

## Purpose

Sustituir la validación de formato de los endpoints de prueba de integración por
verificaciones reales con timeout, con feedback honesto y manejo correcto de secretos.

## MODIFIED Requirements

### Requirement: Integration Testing
El panel SHALL exponer botones de prueba para cada integración (`/settings/test/*`) y el
backend SHALL realizar una verificación REAL con timeout (≈10 s) de las credenciales
recibidas, respondiendo `{ok:true}` cuando la verificación pase y `{ok:false, error}` con un
mensaje claro cuando falle o expire. Si un campo secreto llega con la máscara exacta
(`••••••••••••`), el backend SHALL usar el valor persistido en la BD en lugar de la máscara.

#### Scenario: Prueba de integración exitosa
- **GIVEN** Una integración está configurada con credenciales válidas y accesible
- **WHEN** El usuario presiona el botón de prueba
- **THEN** El backend realiza la llamada real y el panel muestra un resultado de éxito (`ok:true`).

#### Scenario: Prueba de integración fallida
- **GIVEN** Una integración con credenciales inválidas o un endpoint inaccesible
- **WHEN** El usuario presiona el botón de prueba
- **THEN** El backend responde `{ok:false, error:"..."}` con el motivo y el panel lo muestra.

#### Scenario: Timeout de la prueba
- **GIVEN** Una integración cuyo endpoint no responde
- **WHEN** El usuario presiona el botón de prueba
- **THEN** La verificación expira tras el timeout y responde `{ok:false, error:"..."}`.

#### Scenario: Secreto no tocado usa el valor guardado
- **GIVEN** Un campo secreto ya persistido que el usuario no modifica
- **WHEN** Se ejecuta la prueba y el campo llega con la máscara exacta
- **THEN** El backend usa el valor guardado en la BD, no la máscara.

## ADDED Requirements

### Requirement: SMTP Connectivity Check
El endpoint `POST /api/admin/settings/test/smtp` SHALL verificar la conexión SMTP real
(handshake/autenticación) usando `host`, `port`, `username`, `password`, `from_email` y los
flags TLS/STARTTLS, respetando el timeout.

#### Scenario: SMTP inaccesible
- **GIVEN** Un host/puerto SMTP inaccesible
- **WHEN** Se prueba la integración SMTP
- **THEN** Responde `{ok:false, error:"..."}` sin bloquear el servidor más allá del timeout.
