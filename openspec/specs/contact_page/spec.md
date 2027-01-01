# contact_page Specification

## Purpose
Definir la lógica de negocio, las rutas y los contratos de datos para la página de contacto pública (`/contactar/`, paridad con atareao.es), asegurando la validación de entrada, la captcha aritmética firmada, la gestión de la tasa de peticiones por IP y el envío de los mensajes vía Valet (notificaciones).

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
- **AND** NO se llama a Valet

#### Scenario: Firma adulterada
- **GIVEN** se realiza POST `/contactar/` con `atareao_captcha_sig` que no coincide con la HMAC esperada
- **WHEN** se procesa el envío
- **THEN** se devuelve 303 Redirigir a `/contactar/?error=captcha`
- **AND** NO se llama a Valet

### Requirement: Envío de Contacto vía Valet
El sistema SHALL enviar los mensajes del formulario de contacto a través de **Valet** (`POST {valet.endpoint}/api/notifications` con `Authorization: Bearer {valet.api_key}`), reutilizando la configuración de Valet (`valet.enabled`, `valet.endpoint`, `valet.api_key`). El payload incluye `title` ("Contacto: {contact_name_email}"), `message` (contenido, truncado defensivamente a 4096 bytes en un límite de carácter UTF-8), `origin`/`author` ("skribo"), `level` ("info") y `metadata` (`name_email`, `ip_hash`). Skribo NO persiste los mensajes: quedan en el inbox de Valet.

#### Scenario: Envío exitoso vía Valet
- **GIVEN** `valet.enabled` es true y `valet.endpoint` + `valet.api_key` están configurados
- **AND** se realiza POST `/contactar/` con captcha válida, formulario válido y `atareao_website=""`
- **THEN** Valet recibe un POST a `/api/notifications` con el payload y el header `Authorization: Bearer {api_key}`
- **AND** la respuesta es 303 Redirigir a `/contactar/?sent=1`

#### Scenario: Valet no configurado
- **GIVEN** `valet.enabled` es false o faltan `valet.endpoint`/`valet.api_key`
- **WHEN** se realiza POST `/contactar/`
- **THEN** se devuelve 500 Internal Server Error (log: "Contacto: Valet no configurado")
- **AND** el usuario ve el error genérico: "Servicio no disponible temporalmente"

### Requirement: Seguridad y Validación de Entrada
El sistema SHALL aplicar, en este orden: (1) honeypot `atareao_website`, (2) captcha, (3) validaciones de formulario (`contact_name_email` 1–254, `contact_content` 10–5000), (4) rate limiter por `ip_hash` (5/hr), respetando la resolución de IP (`X-Forwarded-For`) y la precedencia de `TRUST_PROXY`.

#### Scenario: Rechazo silencioso por Honeypot
- **WHEN** se realiza POST `/contactar/` con `atareao_website="http://spam.com"`
- **THEN** se devuelve **303 Redirigir a `/contactar/?sent=1`** (éxito silencioso)
- **AND** NO se llama a Valet
- **AND** NO se incrementa el contador de limitación de tasa

#### Scenario: Limitación de tasa por IP
- **GIVEN** 5 envíos exitosos desde la IP `192.168.1.1` en la última hora
- **WHEN** se realiza el 6º POST desde la misma IP
- **THEN** se devuelve 429 Too Many Requests
- **AND** el cuerpo de la respuesta (texto): "Demasiados intentos. Inténtalo de nuevo más tarde."
- **AND** NO se llama a Valet

#### Scenario: Errores de validación
- **WHEN** se realiza POST con captcha válida pero `contact_content` incompleto (< 10 caracteres)
- **THEN**
    - **Formulario nativo**: 303 Redirigir a `/contactar/?error=validation` → la plantilla muestra el feedback de error
    - **Fetch (Accept: application/json)**: 400 JSON `{ "ok": false, "errors": { "contact_content": "El contenido debe tener entre 10 y 5000 caracteres" } }`

### Requirement: Contratos de Datos y Configuración
El sistema SHALL utilizar `RuntimeConfig.valet` (endpoint + api_key) para el envío y `RuntimeConfig.auth.session_secret` como secreto de la firma de la captcha. El `ContactForm` debe incluir el `ip_hash` derivado de la IP resuelta (usando `client_ip` y respetando `TRUST_PROXY`). NO existe configuración dedicada de contacto (ni SMTP ni webhook): el envío usa exclusivamente la configuración de Valet.

#### Scenario: Payload de notificación Valet
- **GIVEN** un formulario válido con captcha correcta y Valet configurado
- **WHEN** se envía la notificación
- **THEN** el payload JSON incluye `title`, `message`, `origin`, `author`, `level` y `metadata` (con `name_email` e `ip_hash`, hash SHA256 de 64 caracteres)