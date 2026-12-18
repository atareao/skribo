# PLAN-029 — Fase 6: Contact Page (Issue #85)

**Repo:** skribo · **Rama:** feature/phase0-legacy-char-tests (base: development, PR #84)
**Change OpenSpec:** series-episodes-refactor · **Specs:** specs/contact_page.md, specs/admin_api.md (settings)
**Issue:** #85 · **Fecha:** 2026-12-17

## Objetivo

Página de contacto pública `/contacto/`: formulario (nombre, email, asunto, mensaje + honeypot `website`), rate-limit in-memory (5 envíos/hora por hash de IP), envío por webhook o SMTP (lettre), config 100% en la tabla `settings`. Los 8 escenarios BDD del spec cubiertos por tests.

## No-objetivos

- CAPTCHA, cola de mensajería, bandeja de administración de mensajes (deuda futura si se pide).
- Cambios en admin-ui (solo lado público SSR; el delta de settings de admin_api.md pertenece a otra fase).
- Entrega AP directa (decidido en Fase 5: REST de Mastodon).

## Decisiones técnicas

1. **Sin HTMX en el público.** El contrato del spec menciona `hx-post`, pero el invariante arquitectónico del repo es «JS propio < 3 KB» en el público SSR. Se implementa con form POST nativo → 303 a `/contacto/?sent=1` (flujo central sin JS), conservando la rama de respuesta JSON para llamadas fetch. **Tarea asociada: enmendar el delta contact_page.md** eliminando el requisito HTMX (comportamiento idéntico).
2. **Dependencias nuevas:** `lettre` (SMTP async, features rustls para alinearse con reqwest) y `validator` (`#[derive(Validate)]` del contrato del spec). Ya existentes: reqwest 0.12 (webhook), dashmap 6.1, sha2 0.10. Añadidas además `async-trait` (trait `ContactSender` dyn-compatible con métodos async) y `hex` (codificación hex del ip_hash).
3. **Sender tras trait** (`ContactSender`): WebhookSender (reqwest JSON) y SmtpSender (lettre); los tests usan un mock del trait y verifican la forma del payload; lettre real se verifica manualmente.
4. **RateLimiter:** `DashMap<String, (u32, Instant)>` clave = sha256 de la IP de cliente (resolución existente vía TRUST_PROXY), máx. 5/hora, reinicio de ventana + purga de entradas expiradas (TTL). Los hits de honeypot NO consumen cuota. Deuda conocida: fallback «0.0.0.0» bajo proxy no confiable (Fase 5).
5. **Honeypot:** `website` no vacío → éxito silencioso (misma respuesta que un envío válido), sin llamada a webhook/SMTP y sin incremento de rate-limit (el spec admite 400 o silencio; se elige silencio para no entrenar al bot).
6. **Precedencia de configuración:** webhook > SMTP; ninguno → 500 + log «Contact not configured» + mensaje genérico al usuario («Servicio no disponible temporalmente»).
7. **Settings:** ampliar `RuntimeConfig` con `contact_webhook_url`, `contact_email_to`, `smtp_host`, `smtp_port`, `smtp_user`, `smtp_pass`, `smtp_from`; añadirlos a la allowlist de settings (src/api.rs); `smtp_pass` es secreto (`is_secret` → respuestas `has_value`/`masked`, write-only, nunca en logs). Las claves no están sembradas (verificado en src/): se leen de la tabla con default None; sin migración de esquema si la tabla es key-value genérica (confirmar en backend).
8. **Ruta** `/contacto/` con trailing slash (middleware 301 ya normaliza); template `templates/contact.html` (convención del repo: `.html`, no `.j2`; MiniJinja, Mobile-First, honeypot oculto con display:none + tabindex=-1 + autocomplete=off); alert de éxito al llegar `?sent=1`.

## Tareas (SDD+TDD)

- [x] 0. Baseline: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --no-fail-fast` verde en la rama.
- [x] 1. RED: `tests/contact_handler.rs` con los 8 escenarios del spec (GET renderiza form, webhook válido 303, SMTP válido, honeypot silencioso, rate-limit 429, validación 400, `?sent=1`, sin config 500) → deben fallar.
- [x] 2. GREEN backend: añadir deps (lettre, validator); ampliar RuntimeConfig + allowlist de settings + secreto smtp_pass; ContactForm; RateLimiter; handlers contact_get/contact_post; WebhookSender/SmtpSender + trait; registro de rutas. Tests en verde.
- [x] 3. GREEN template: `templates/contact.html` + CSS mínimo; verificar flujo de redirects y 301.
- [x] 4. Enmendar el delta de spec contact_page.md (eliminar requisito HTMX según decisión 1).
- [x] 5. REFACTOR: clippy `-D warnings` + fmt; suite completa verde; sin validaciones duplicadas.
- [x] 6. Audit @rust-reviewer: 0 bloqueantes; corregir si detecta algo.
- [x] 7. Docs `docs/contact-page.md` (qué es, ficheros, configuración, cómo habilitar, decisiones, follow-ups); marcar T6.1–T6.6 en openspec/changes/series-episodes-refactor/tasks.md; acta de Fase 6 en el PLAN.md raíz.
- [x] 8. Commit `✨ feat(contact): página de contacto con honeypot, rate-limit y webhook/SMTP (T6.1–T6.6, #85)` + push a la rama actual (entra en PR #84).
- [x] 9. Cierre: renombrar este plan a `plans/PLAN-029-ARCHIVED.md` y actualizar HANDOFF.md.

## Criterios de aceptación (gate final)

- `cargo fmt --check` OK; `cargo clippy --all-targets -- -D warnings` limpio; `cargo test --no-fail-fast` con 0 fallos, incluidos los 8 nuevos escenarios.
- `smtp_pass` nunca en claro en respuestas ni logs; el honeypot no consume cuota ni dispara envíos; cero env/flags/ficheros de configuración nuevos.
- Sin cambios en admin-ui (no hace falta rebuild del embed).

## Riesgos

- lettre arrastra dependencias de red/TLS al binario: verificar que el build de release y el embed no se rompen.
- Rate-limit por IP bajo TRUST_PROXY: reutilizar la resolución de IP del middleware de la app; si cae al fallback «0.0.0.0» todo el tráfico comparte bucket (deuda conocida, documentar en docs).
- Versiones de validator/lettre: elegir la estable más reciente y fijar en Cargo.lock (el subagente backend lo verifica con Context7).
