# Contact Page (Fase 6)

Página de contacto pública de Skribo. Issue #85 · Plan `plans/PLAN-029.md` · Spec `openspec/changes/series-episodes-refactor/specs/contact_page.md`.

## Qué es

Formulario público en `/contacto/` (nombre, email, asunto, mensaje) con honeypot `website`, rate-limit in-memory (5 envíos/hora por hash SHA256 de la IP) y envío por webhook o SMTP. SSR público con MiniJinja: el flujo central funciona sin JavaScript (form POST nativo + 303).

## Ficheros implicados

- `src/public/contact.rs` — `ContactForm` (validator derive), trait `ContactSender` con `WebhookSender`/`SmtpSender`, `ContactRateLimiter` (DashMap + purga TTL throttled), handlers `contact_get`/`contact_post`, `validate_webhook_url_runtime`.
- `src/web.rs` — registro de rutas `/contacto/` ANTES de `/{slug}/`; `AppState.contact_sender_override` (None en producción; inyección solo para tests).
- `src/config/settings.rs` — `ContactSettings`: webhook_url, email_to, smtp_host, smtp_port, smtp_user, smtp_pass, smtp_from.
- `src/api.rs` — allowlist de settings + `validate_webhook_url` (SSRF) + `smtp_pass` como secreto (has_value/masked, write-only).
- `templates/contact.html` — form nativo, honeypot oculto, alertas de éxito/error.
- `tests/contact_handler.rs` — 11 tests (8 escenarios BDD del spec + validador SSRF + purga del limiter); `tests/public_series_episode.rs` — regresión de shadowing.

## Cómo funciona

1. `GET /contacto/` renderiza el form; `?sent=1` muestra alerta de éxito; `?error=validation` muestra alerta de error.
2. `POST /contacto/`:
   - honeypot `website` lleno → 303 silencioso a `?sent=1` (sin envío, sin consumir cuota).
   - validación inválida → 303 a `?error=validation` (form); con `Accept: application/json` → 400 JSON `{ ok: false, errors }`.
   - rate-limit excedido (5/hora por hash de IP) → 429 «Demasiados intentos».
   - válido → sender según precedencia webhook > SMTP; sin configuración → 500 genérico «Servicio no disponible temporalmente» → 303 a `?sent=1` en éxito.
3. Webhook: POST JSON `{ name, email, subject, message, ip_hash }`. SMTP: asunto `[Contacto] {subject}`, cuerpo con nombre/mensaje/hash de IP.

## Configuración (tabla `settings`, cero env/ficheros)

| clave | tipo | notas |
|---|---|---|
| `contact_webhook_url` | URL https pública | validación SSRF en alta y runtime |
| `contact_email_to` | email | destinatario SMTP |
| `smtp_host`, `smtp_port`, `smtp_user`, `smtp_from` | texto | puerto default 587 |
| `smtp_pass` | **secreto** | `is_secret`: nunca en claro en respuestas ni logs |

Precedencia: webhook > SMTP > 500 genérico.

## Cómo habilitar

1. Configurar en admin (Settings) `contact_webhook_url` (HTTPS público) o el bloque SMTP completo.
2. Nada más: `/contacto/` queda activa. La ruta termina en `/` (middleware 301 normaliza `/contacto`).

## Decisiones

- **Sin HTMLE**: invariantes del público SSR («JS propio < 3 KB») mandan sobre el `hx-post` del borrador del spec; form nativo + 303 cubre los mismos escenarios. Spec enmendado.
- **SSRF**: solo HTTPS; se rechazan `localhost` e IPs loopback/privadas/link-local/no especificadas (IPv4 e IPv6, incl. `::1`, `169.254.169.254`, ULA `fc00::/7`) en validador de settings y en runtime.
- **Deps nuevas**: `lettre` 0.11 (rustls, mínimo), `validator` 0.21, `async-trait`, `hex`. Reutiliza reqwest/dashmap/sha2 existentes.
- **Sender tras trait**: tests con mock vía `contact_sender_override`; sin puertos fijos ni red en tests.
- **Rate-limit in-memory**: se reinicia con el proceso (aceptable en CMS monousuario); purga global throttled (60 s) evita fuga de memoria.
- **Honeypot silencioso**: no da pistas al bot (misma respuesta que envío válido).
- **Privacidad**: la IP viaja hasheada (SHA256 hex) en webhook/logs; nunca en claro.

## Follow-ups

- Sombra de slug: una page con slug `contacto` queda tapada por el handler (deuda: rechazar ese slug en la admin API).
- Rate-limit bajo `TRUST_PROXY` con fallback «0.0.0.0» si el proxy no es confiable (deuda Fase 5).
- Sin persistencia de mensajes: si se requiere bandeja de entrada, será una fase nueva.