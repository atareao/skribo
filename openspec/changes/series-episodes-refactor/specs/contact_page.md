# Spec Delta: Contact Page (Option A - Simple)

## Contracts

### Routes
```rust
// GET /contacto/ → Contact form page
pub async fn contact_get(State(cfg): State<RuntimeConfig>) -> Html<String>

// POST /contacto/ → Process form
pub async fn contact_post(
    State(cfg): State<RuntimeConfig>,
    Form(form): Form<ContactForm>,
) -> Result<Response, ContactError>
```

### ContactForm
```rust
#[derive(Deserialize, Validate)]
pub struct ContactForm {
    #[validate(length(min = 2, max = 100))]
    pub name: String,
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 5, max = 200))]
    pub subject: String,
    #[validate(length(min = 10, max = 5000))]
    pub message: String,
    // Honeypot: debe venir VACÍO
    pub website: String,
}
```

### RuntimeConfig (Settings)
```rust
pub struct RuntimeConfig {
    // ... existing ...
    pub contact_webhook_url: Option<String>,
    pub contact_email_to: Option<String>,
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

struct RateLimiter {
    // ip_hash -> (count, window_start)
    buckets: DashMap<String, (u32, Instant)>,
    max_per_window: u32,      // 5
    window_duration: Duration, // 1 hour
}
```

### Response Types
```rust
// HTMX request (HX-Request header present)
Redirect::to("/contacto/?sent=1")  // 303 See Other

// Fetch/JSON request
Json(ContactResponse { ok: true, message: "Enviado correctamente" })

// Error
// HTMX: Html with error toast fragment
// JSON: 400 { ok: false, errors: { field: "msg" } }
```

## Scenarios (BDD)

### Scenario: GET contact page renders form
**When** GET `/contacto/`
**Then** 200 OK, content-type text/html
**And** form with fields: name, email, subject, message, website (hidden)
**And** form has `hx-post="/contacto/" hx-target="#form-result"`
**And** submit button disabled until required fields filled (optional JS)

### Scenario: Valid submission via webhook
**Given** `settings.contact_webhook_url = "https://hooks.example.com/contact"`
**When** POST `/contacto/` with valid form, `website=""`, HTMX request
**Then** webhook receives POST JSON:
```json
{
  "name": "Juan",
  "email": "juan@example.com",
  "subject": "Duda sobre Docker",
  "message": "Hola, ¿cómo hago...?",
  "ip_hash": "sha256_hash"
}
```
**And** response 303 Redirect to `/contacto/?sent=1`
**And** HTMX swaps `#form-result` with success toast

### Scenario: Valid submission via SMTP
**Given** `settings.smtp_host = "smtp.example.com"`, `contact_email_to = "me@example.com"`
**And** NO `contact_webhook_url`
**When** POST `/contacto/` with valid form
**Then** email sent via `lettre` to `contact_email_to`
**With** subject: `[Skribo Contacto] Duda sobre Docker`
**And** body includes name, email, message, IP hash
**And** response 303 Redirect to `/contacto/?sent=1`

### Scenario: Honeypot rejects spam
**When** POST `/contacto/` with `website="http://spam.com"`
**Then** 400 Bad Request (or silent 200 with no action)
**And** NO webhook/SMTP call
**And** NO rate-limit increment

### Scenario: Rate limit by IP hash
**Given** 5 successful submissions from IP `192.168.1.1` in last hour
**When** 6th POST from same IP
**Then** 429 Too Many Requests
**And** response body: `{ "error": "Demasiados intentos. Intenta más tarde." }`
**And** NO webhook/SMTP call

### Scenario: Validation errors returned
**When** POST with invalid email, empty message
**Then** 400 with JSON `{ ok: false, errors: { email: "Email inválido", message: "Requerido" } }`
**Or** HTMX: error toast with field-specific messages

### Scenario: GET with ?sent=1 shows success message
**When** GET `/contacto/?sent=1`
**Then** page renders with success alert: "¡Mensaje enviado! Te responderé pronto."

### Scenario: No config → graceful error
**Given** NO `contact_webhook_url` AND NO SMTP config
**When** POST `/contacto/`
**Then** 500 Internal Server Error (log: "Contact not configured")
**And** user sees generic error: "Servicio no disponible temporalmente"
