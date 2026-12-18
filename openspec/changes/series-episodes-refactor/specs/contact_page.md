# Spec Delta: Contact Page (Option A - Simple)

## Contracts

### Routes
```rust
// GET /contacto/ → Contact form page
pub async fn contact_get(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ContactQuery>,
    MaybeConnectInfo(connect): MaybeConnectInfo,
    headers: HeaderMap,
) -> Response

// POST /contacto/ → Process form
pub async fn contact_post(
    State(state): State<Arc<AppState>>,
    MaybeConnectInfo(connect): MaybeConnectInfo,
    headers: HeaderMap,
    Form(form): Form<ContactForm>,
) -> Response
```

### ContactForm
```rust
#[derive(Deserialize, Validate)]
pub struct ContactForm {
    #[validate(length(min = 1, max = 100, message = "El nombre es obligatorio (máx. 100 caracteres)"))]
    pub name: String,

    #[validate(email(message = "Email inválido"))]
    #[validate(length(max = 254, message = "Email demasiado largo"))]
    pub email: String,

    #[validate(length(min = 1, max = 200, message = "El asunto es obligatorio (máx. 200 caracteres)"))]
    pub subject: String,

    #[validate(length(min = 10, max = 5000, message = "El mensaje debe tener entre 10 y 5000 caracteres"))]
    pub message: String,

    // Honeypot: debe venir VACÍO. Si tiene contenido → spam silencioso.
    pub website: String,
}
```

### ContactQuery (GET params)
```rust
#[derive(Deserialize)]
pub struct ContactQuery {
    pub sent: Option<String>,      // "1" → muestra alerta de éxito
    pub error: Option<String>,     // "validation" → muestra error de validación
}
```

### RuntimeConfig (Settings)
```rust
pub struct RuntimeConfig {
    // ... existing ...
    pub contact: ContactSettings,
}

pub struct ContactSettings {
    pub webhook_url: Option<String>,
    pub email_to: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,  // Secret, never logged
    pub smtp_from: Option<String>,
}
```

### Rate Limiter (In-Memory)
```rust
use dashmap::DashMap;
use std::time::Instant;

struct ContactRateLimiter {
    // ip_hash -> timestamps
    buckets: DashMap<String, Vec<Instant>>,
    max_per_hour: usize,      // 5
    window: Duration,         // 1 hour
}
```

### IP Resolution & Hashing
- Uses existing `client_ip(headers, connect, trust_proxy)` from middleware
- Respects `X-Forwarded-For` / `X-Real-IP` when `TRUST_PROXY=true`
- SHA256 hex hash of IP (64 chars) — never stores raw IP

### Response Behavior (NO HTMX — native form POST)

| Request Type | Success | Validation Error | Honeypot | Rate Limit | No Config |
|--------------|---------|------------------|----------|------------|-----------|
| Native form (no `Accept: application/json`) | 303 → `/contacto/?sent=1` | 303 → `/contacto/?error=validation` (template shows error) | **Silent 303 → `/contacto/?sent=1`** (no rate-limit, no send) | 429 + text "Demasiados intentos..." | 500 + "Servicio no disponible temporalmente" |
| Fetch (`Accept: application/json`) | 303 → `/contacto/?sent=1` | **400 JSON** `{ "ok": false, "errors": { field: "msg" } }` | **Silent 303 → `/contacto/?sent=1`** | 429 + text | 500 + text |

> **Nota**: El handler de formulario nativo **siempre redirige (303)**. La rama JSON es solo para clientes que envían `Accept: application/json`.

### Sender Precedence (webhook > SMTP > 500)
1. Si `contact_webhook_url` está configurado → POST JSON a webhook
2. Sino, si `smtp_host` + credenciales SMTP completas → email via `lettre`
3. Sino → 500 "Servicio no disponible temporalmente" (log: "Contacto: no hay configuración")

> **Seguridad (SSRF)**: `contact_webhook_url` debe ser **HTTPS público**. El validador de settings (al guardar) y la validación en runtime (`WebhookSender`) rechazan esquemas no-HTTPS, host `localhost` e IPs loopback/privadas/link-local/no especificadas (IPv4 e IPv6, incluido `::1`, `169.254.169.254` y ULA `fc00::/7`).

### Webhook Payload JSON
```json
{
  "name": "Juan",
  "email": "juan@example.com",
  "subject": "Duda sobre Docker",
  "message": "Hola, ¿cómo hago...?",
  "ip_hash": "sha256_hex_64_chars"
}
```

### SMTP Email
- To: `contact_email_to`
- From: `smtp_from`
- Subject: `[Contacto] {subject}`
- Body: plain text with name, email, message

### Template
- **File**: `templates/contact.html` (convención del repo: `.html`, no `.html.j2`)
- Mobile-First, honeypot oculto (`style="display:none;" aria-hidden="true"`)
- `?sent=1` → alerta éxito: "¡Mensaje enviado! Te responderé pronto."
- `?error=validation` → alerta error: "Error de validación: Revisa los campos marcados."

## Scenarios (BDD)

### Scenario: GET contact page renders form
**When** GET `/contacto/`
**Then** 200 OK, content-type text/html
**And** form with fields: name, email, subject, message, website (hidden)
**And** form method="post" action="/contacto/"
**And** NO `hx-post`, `hx-target`, ni atributos HTMX
**And** NO success alert (sin `?sent=1`)

### Scenario: GET contact page with ?sent=1 shows success alert
**When** GET `/contacto/?sent=1`
**Then** 200 OK
**And** page renders success alert: "¡Mensaje enviado! Te responderé pronto."

### Scenario: Valid submission via webhook
**Given** `settings.contact_webhook_url = "https://hooks.example.com/contact"`
**When** POST `/contacto/` with valid form, `website=""`
**Then** webhook receives POST JSON with name, email, subject, message, ip_hash
**And** response 303 Redirect to `/contacto/?sent=1`
**And** (si fetch: 303 igual; el cliente sigue el redirect)

### Scenario: Valid submission via SMTP
**Given** `settings.smtp_host = "smtp.example.com"`, `contact_email_to = "me@example.com"`
**And** NO `contact_webhook_url`
**When** POST `/contacto/` with valid form
**Then** email sent via `lettre` to `contact_email_to`
**With** subject: `[Contacto] Duda sobre Docker`
**And** body includes name, email, message, IP hash
**And** response 303 Redirect to `/contacto/?sent=1`

### Scenario: Honeypot rejects spam silently
**When** POST `/contacto/` with `website="http://spam.com"`
**Then** **303 Redirect to `/contacto/?sent=1`** (silent success)
**And** NO webhook/SMTP call
**And** NO rate-limit increment

### Scenario: Rate limit by IP hash
**Given** 5 successful submissions from IP `192.168.1.1` in last hour
**When** 6th POST from same IP
**Then** 429 Too Many Requests
**And** response body (text): "Demasiados intentos. Inténtalo de nuevo más tarde."
**And** NO webhook/SMTP call

### Scenario: Validation errors returned
**When** POST with invalid email, empty message
**Then** 
- **Native form**: 303 Redirect to `/contacto/?error=validation` → template renders error alert
- **Fetch (Accept: application/json)**: 400 JSON `{ "ok": false, "errors": { "email": "Email inválido", "message": "El mensaje debe tener entre 10 y 5000 caracteres" } }`

### Scenario: No config → graceful error
**Given** NO `contact_webhook_url` AND NO SMTP config
**When** POST `/contacto/`
**Then** 500 Internal Server Error (log: "Contacto: no hay configuración")
**And** user sees generic error: "Servicio no disponible temporalmente"