# Spec Delta

## Purpose

Sustituir la validación de formato de los endpoints de prueba de integración por
verificaciones reales con timeout, y reemplazar el correo SMTP directo por el envío vía la
API de apimail.

## MODIFIED Requirements

### Requirement: Integration Testing
El panel SHALL exponer botones de prueba para cada integración (`/settings/test/*`) y el
backend SHALL realizar una verificación REAL con timeout (≈10 s), respondiendo `{ok:true}`
cuando pase y `{ok:false, error}` con un mensaje claro cuando falle o expire. Si un campo
secreto llega con la máscara exacta (`••••••••••••`), el backend SHALL usar el valor
persistido en la BD en lugar de la máscara.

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

### Requirement: Mail Sending via apimail API
Skribo SHALL configurar el correo mediante el grupo de settings `mail.*`
(`mail.enabled`, `mail.api_url`, `mail.api_key` [secreto], `mail.from_email`, `mail.from_name`)
y SHALL enviar correo a través de la API de apimail (`POST {mail.api_url}/api/messages` con
`Authorization: Bearer {mail.api_key}`). NO SHALL usar SMTP directo.

#### Scenario: Prueba de correo verifica la API
- **GIVEN** `mail.api_url` y `mail.api_key` configurados
- **WHEN** El usuario presiona «Probar» en la categoría de correo
- **THEN** El backend llama a `GET {mail.api_url}/api/whoami` con `Authorization: Bearer {mail.api_key}`
  y responde `{ok:true}` si la verificación pasa.

#### Scenario: API de correo inaccesible
- **GIVEN** `mail.api_url` inaccesible o `mail.api_key` inválida
- **WHEN** Se prueba la categoría de correo
- **THEN** Responde `{ok:false, error:"..."}` sin bloquear el servidor más allá del timeout.
