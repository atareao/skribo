# contact_page Specification

## Purpose
Definir la lógica de negocio, las rutas y los contratos de datos para la página de contacto, asegurando la validación de entrada, la gestión de la tasa de peticiones por IP y la precedencia de métodos de envío (webhook > SMTP).

## Requirements

### Requirement: Rutas y Contratos de Formulario
El sistema SHALL exponer las rutas `GET /contacto/` y `POST /contacto/`, utilizando el contrato `ContactForm` con validaciones estrictas (nombre, email, asunto, mensaje) y el contrato `ContactQuery` para manejar estados de respuesta (`sent`, `error`).
#### Scenario: GET contact page muestra formulario
- **GIVEN** se realiza GET `/contacto/`
- **WHEN** se accede a la página
- **THEN** se devuelve 200 OK con `text/html`
- **AND** el formulario incluye campos: nombre, email, asunto, mensaje, y el campo oculto `website`
- **AND** el método del formulario es `post` a `/contacto/`
- **AND** NO se incluyen atributos HTMX (no se usa HTMX)

#### Scenario: GET contact page con ?sent=1 muestra alerta de éxito
- **GIVEN** se realiza GET `/contacto/?sent=1`
- **WHEN** se accede a la página
- **THEN** se devuelve 200 OK
- **AND** la página renderiza la alerta de éxito: "¡Mensaje enviado! Te responderé pronto."

### Requirement: Precedencia de Envío de Contacto
El sistema SHALL priorizar los métodos de envío en el siguiente orden: 1) Webhook (si `webhook_url` está configurado), 2) SMTP (si `smtp_host` y credenciales completas están configuradas), 3) Error 500 si no hay configuración.
#### Scenario: Envío exitoso vía Webhook
- **GIVEN** `settings.contact_webhook_url` está configurado
- **AND** se realiza POST `/contacto/` con formulario válido y `website=""`
- **THEN** el webhook recibe un POST JSON con nombre, email, asunto, mensaje e `ip_hash`
- **AND** la respuesta es 303 Redirigir a `/contacto/?sent=1`

#### Scenario: Envío exitoso vía SMTP
- **GIVEN** `settings.smtp_host` y credenciales SMTP completas están configuradas
- **AND** NO está configurado `contact_webhook_url`
- **WHEN** se realiza POST `/contacto/` con formulario válido
- **THEN** se envía un correo vía `lettre` a `contact_email_to`
- **AND** el asunto es `[Contacto] {asunto}`
- **AND** el cuerpo incluye nombre, email, mensaje e `ip_hash`
- **AND** la respuesta es 303 Redirigir a `/contacto/?sent=1`

#### Scenario: Error de configuración
- **GIVEN** NO está configurado `contact_webhook_url` Y NO hay configuración SMTP
- **WHEN** se realiza POST `/contacto/`
- **THEN** se devuelve 500 Internal Server Error (log: "Contacto: no hay configuración")
- **AND** el usuario ve el error genérico: "Servicio no disponible temporalmente"

### Requirement: Seguridad y Validación de Entrada
El sistema SHALL aplicar validaciones de formulario (longitud, email) y seguridad (Honeypot, Rate Limiter por `ip_hash`), respetando la resolución de IP (`X-Forwarded-For`) y la precedencia de `TRUST_PROXY`.
#### Scenario: Rechazo silencioso por Honeypot
- **WHEN** se realiza POST `/contacto/` con `website="http://spam.com"`
- **THEN** se devuelve **303 Redirigir a `/contacto/?sent=1`** (éxito silencioso)
- **AND** NO se llama al webhook/SMTP
- **AND** NO se incrementa el contador de limitación de tasa

#### Scenario: Limitación de tasa por IP
- **GIVEN** 5 envíos exitosos desde la IP `192.168.1.1` en la última hora
- **WHEN** se realiza el 6º POST desde la misma IP
- **THEN** se devuelve 429 Too Many Requests
- **AND** el cuerpo de la respuesta (texto): "Demasiados intentos. Inténtalo de nuevo más tarde."
- **AND** NO se llama al webhook/SMTP

#### Scenario: Errores de validación
- **WHEN** se realiza POST con email inválido o mensaje incompleto
- **THEN**
    - **Formulario nativo**: 303 Redirigir a `/contacto/?error=validation` → la plantilla muestra la alerta de error
    - **Fetch (Accept: application/json)**: 400 JSON `{ "ok": false, "errors": { "email": "Email inválido", "message": "El mensaje debe tener entre 10 y 5000 caracteres" } }`

### Requirement: Contratos de Datos y Configuración
El sistema SHALL utilizar `RuntimeConfig` para la configuración de contacto (SMTP, webhook), y el `ContactForm` debe incluir el `ip_hash` derivado de la IP resuelta (usando `client_ip` y respetando `TRUST_PROXY`).
#### Scenario: Validación de configuración de seguridad
- **GIVEN** la configuración de contacto
- **WHEN** se intenta guardar la configuración
- **THEN** el validador rechaza esquemas no-HTTPS, `localhost` e IPs privadas/link-local/ULA
- **AND** la validación se realiza tanto en el validador de settings como en `WebhookSender`

#### Scenario: Payload JSON de Webhook
- **GIVEN** un formulario válido
- **WHEN** se envía vía webhook
- **THEN** el payload JSON incluye: nombre, email, asunto, mensaje e `ip_hash` (hash SHA256 de 64 caracteres)
