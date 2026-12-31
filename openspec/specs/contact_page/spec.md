# contact_page Specification

## Purpose
Definir la lógica de negocio, las rutas y los contratos de datos para la página de contacto pública (`/contactar/`, paridad con atareao.es), asegurando la validación de entrada, la captcha aritmética firmada, la gestión de la tasa de peticiones por IP y la precedencia de métodos de envío (webhook > SMTP).

## Requirements

### Requirement: Rutas y Contratos de Formulario
El sistema SHALL exponer `GET /contactar/` y `POST /contactar/` utilizando el contrato `ContactForm` con los campos del formulario real (`contact_name_email`, `contact_content`, honeypot `atareao_website` y campos de captcha `atareao_captcha_a/b/sig/answer`) y el contrato `ContactQuery` para manejar estados de respuesta (`sent`, `error`). La ruta legacy `GET/POST /contacto/` SHALL redirendir 301 (Moved Permanently) a `/contactar/` para preservar URLs y SEO.

#### Scenario: GET /contactar/ muestra el formulario real
- **GIVEN** se realiza GET `/contactar/`
- **WHEN** se accede a la página
- **THEN** se devuelve 200 OK con `text/html`
- **AND** el formulario (`class="atareao-contact-form"`, action `/contactar/`, method `post`) incluye el campo combinado `contact_name_email` (label "Nombre o Email"), el textarea `contact_content` (label "Contenido"), el honeypot oculto `atareao_website` y la captcha aritmética (pregunta "¿Cuanto es A + B?" + campo `atareao_captcha_answer`)
- **AND** el captcha incluye los campos ocultos firmados `atareao_captcha_a`, `atareao_captcha_b` y `atareao_captcha_sig` (HMAC-SHA256 hex, 64 caracteres)
- **AND** NO se incluyen atributos HTMX (no se usa HTMX)

#### Scenario: GET /contacto/ redirige 301 a /contactar/
- **GIVEN** se realiza GET (o POST) `/contacto/`
- **WHEN** se accede a la ruta legacy
- **THEN** se devuelve 301 Moved Permanently con `location: /contactar/`

#### Scenario: GET /contactar/ con ?sent=1 muestra feedback de éxito
- **GIVEN** se realiza GET `/contactar/?sent=1`
- **WHEN** se accede a la página
- **THEN** se devuelve 200 OK
- **AND** la página renderiza el feedback de éxito (`class="atareao-feedback-success"`): "¡Mensaje enviado! Te responderé pronto."

#### Scenario: GET /contactar/ con ?error=captcha muestra feedback de error
- **GIVEN** se realiza GET `/contactar/?error=captcha`
- **WHEN** se accede a la página
- **THEN** se devuelve 200 OK
- **AND** la página renderiza el feedback de error (`class="atareao-feedback-error"`) indicando que la respuesta aritmética no es correcta

### Requirement: Captcha Aritmética Firmada
El sistema SHALL proteger el formulario con una captcha aritmética stateless: dos operandos aleatorios (1..=10) emitidos en el GET junto a una firma HMAC-SHA256 (clave: `auth.session_secret`) sobre `"{a}|{b}"`. En el POST, el sistema SHALL verificar la firma en tiempo constante y que `atareao_captcha_answer == a + b`.

#### Scenario: Respuesta aritmética incorrecta
- **GIVEN** se realiza POST `/contactar/` con una firma válida pero `atareao_captcha_answer != a + b`
- **WHEN** se procesa el envío
- **THEN** se devuelve 303 Redirigir a `/contactar/?error=captcha`
- **AND** NO se llama al webhook/SMTP

#### Scenario: Firma adulterada
- **GIVEN** se realiza POST `/contactar/` con `atareao_captcha_sig` que no coincide con la HMAC esperada
- **WHEN** se procesa el envío
- **THEN** se devuelve 303 Redirigir a `/contactar/?error=captcha`
- **AND** NO se llama al webhook/SMTP

### Requirement: Precedencia de Envío de Contacto
El sistema SHALL priorizar los métodos de envío en el siguiente orden: 1) Webhook (si `webhook_url` está configurado), 2) SMTP (si `smtp_host` y credenciales completas están configuradas), 3) Error 500 si no hay configuración.

#### Scenario: Envío exitoso vía Webhook
- **GIVEN** `settings.contact_webhook_url` está configurado
- **AND** se realiza POST `/contactar/` con captcha válida, formulario válido y `atareao_website=""`
- **THEN** el webhook recibe un POST JSON con `name_email`, `content` e `ip_hash`
- **AND** la respuesta es 303 Redirigir a `/contactar/?sent=1`

#### Scenario: Envío exitoso vía SMTP
- **GIVEN** `settings.smtp_host` y credenciales SMTP completas están configuradas
- **AND** NO está configurado `contact_webhook_url`
- **WHEN** se realiza POST `/contactar/` con captcha válida y formulario válido
- **THEN** se envía un correo vía `lettre` a `contact_email_to`
- **AND** el asunto es `[Contacto] Mensaje web`
- **AND** el cuerpo incluye `De: {contact_name_email}` seguido del `contact_content`
- **AND** si `contact_name_email` es un email válido, se establece `Reply-To` con ese email
- **AND** la respuesta es 303 Redirigir a `/contactar/?sent=1`

#### Scenario: Error de configuración
- **GIVEN** NO está configurado `contact_webhook_url` Y NO hay configuración SMTP
- **WHEN** se realiza POST `/contactar/`
- **THEN** se devuelve 500 Internal Server Error (log: "Contacto: no hay configuración")
- **AND** el usuario ve el error genérico: "Servicio no disponible temporalmente"

### Requirement: Seguridad y Validación de Entrada
El sistema SHALL aplicar, en este orden: (1) honeypot `atareao_website`, (2) captcha, (3) validaciones de formulario (`contact_name_email` 1–254, `contact_content` 10–5000), (4) rate limiter por `ip_hash` (5/hr), respetando la resolución de IP (`X-Forwarded-For`) y la precedencia de `TRUST_PROXY`.

#### Scenario: Rechazo silencioso por Honeypot
- **WHEN** se realiza POST `/contactar/` con `atareao_website="http://spam.com"`
- **THEN** se devuelve **303 Redirigir a `/contactar/?sent=1`** (éxito silencioso)
- **AND** NO se llama al webhook/SMTP
- **AND** NO se incrementa el contador de limitación de tasa

#### Scenario: Limitación de tasa por IP
- **GIVEN** 5 envíos exitosos desde la IP `192.168.1.1` en la última hora
- **WHEN** se realiza el 6º POST desde la misma IP
- **THEN** se devuelve 429 Too Many Requests
- **AND** el cuerpo de la respuesta (texto): "Demasiados intentos. Inténtalo de nuevo más tarde."
- **AND** NO se llama al webhook/SMTP

#### Scenario: Errores de validación
- **WHEN** se realiza POST con captcha válida pero `contact_content` incompleto (< 10 caracteres)
- **THEN**
    - **Formulario nativo**: 303 Redirigir a `/contactar/?error=validation` → la plantilla muestra el feedback de error
    - **Fetch (Accept: application/json)**: 400 JSON `{ "ok": false, "errors": { "contact_content": "El contenido debe tener entre 10 y 5000 caracteres" } }`

### Requirement: Contratos de Datos y Configuración
El sistema SHALL utilizar `RuntimeConfig` para la configuración de contacto (SMTP, webhook) y el secreto de la captcha (`auth.session_secret`), y el `ContactForm` debe incluir el `ip_hash` derivado de la IP resuelta (usando `client_ip` y respetando `TRUST_PROXY`).

#### Scenario: Validación de configuración de seguridad
- **GIVEN** la configuración de contacto
- **WHEN** se intenta guardar la configuración
- **THEN** el validador rechaza esquemas no-HTTPS, `localhost` e IPs privadas/link-local/ULA
- **AND** la validación se realiza tanto en el validador de settings como en `WebhookSender`

#### Scenario: Payload JSON de Webhook
- **GIVEN** un formulario válido con captcha correcta
- **WHEN** se envía vía webhook
- **THEN** el payload JSON incluye: `name_email`, `content` e `ip_hash` (hash SHA256 de 64 caracteres)