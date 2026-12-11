# PLAN-002 — Config dinámica + Setup Wizard + Auth OIDC
## Cierre de la Fase 1
**ESTADO: ARCHIVADO**
Esta fase ha completado la implementación de la configuración dinámica, el Setup Wizard de primer arranque y la autenticación OIDC con Pocket ID.
- **Issue:** #3
- **Commits finales:** `1ea9b7a`, `fcf34da`, `d83ff96`, `2f1bff2`
- **Validación:** E2E headless contra Pocket ID local PASÓ. Hot-effect de `reset-auth` (revocación en caliente) validado (302/401/200) sin reiniciar el servidor.

## Objetivo
Implementar configuración 100% dinámica en caliente (sin reiniciar), el Setup Wizard de primer arranque y la autenticación OIDC con Pocket ID para proteger `/admin` y `/api/admin/*`.

## Alcance de esta fase
- **Config dinámica** (`dynamic-config`): Tabla `settings` operativa, `ArcSwap<RuntimeConfig>`, API `GET/PUT /api/admin/settings` (secretos enmascarados), recarga atómica, categorías, endpoints "Probar conexión".
- **Setup Wizard** (`setup-wizard`): Condicional a BD vacía, formulario URL base + Pocket ID + admin, genera `session_secret` 64 bytes, marca `auth.setup_completed`, redirige a OIDC, `skribo reset-auth` reactiva.
- **Auth OIDC** (`oidc-auth`): Flujo Authorization Code + PKCE, JWKS, validación `id_token` (email == admin_email, email_verified), cookie firmada `skribo_session`, middleware protege `/admin*` y `/api/admin/*`, logout.
- **Panel admin React**: `SetupWizard.tsx`, `SiteSettings.tsx` (pestañas + test conexión), `Login.tsx`, `AdminLayout` con `AuthContext`.

## No-goals
- Contenidos, SSR público, SEO, MCP, integraciones (Matrix/Valet, Mastodon, OpenGist, Umami), CLI migrate/check/backup/reindex, despliegue definitivo.

## Artefactos de planificación (OpenSpec)
- `proposal.md` — motivación y capacidades nuevas (`dynamic-config`, `setup-wizard`, `oidc-auth`).
- `specs/dynamic-config/spec.md`, `specs/setup-wizard/spec.md`, `specs/oidc-auth/spec.md`.
- `design.md` — decisiones (ArcSwap, PKCE, JWKS cache, cookie HMAC, AuthContext).
- `tasks.md` — checklist en 4 grupos (config, wizard, auth, integración).

## Tareas (resumen; detalle en tasks.md)
1. Config dinámica (RuntimeConfig, ArcSwap, API settings, test conexión).
2. Setup Wizard (middleware, GET/POST /admin/setup, reset-auth CLI, SetupWizard React).
3. Auth OIDC (OidcClient, PKCE login/callback, JWKS, cookie sesión, middleware, Login/Logout React, AuthContext).
4. Verificación (clippy, fmt, tests, build admin-ui, E2E manual).

## Roadmap posterior (fases futuras)
Contenidos + Markdown/FTS5 · SSR público + SEO · Panel admin CRUD completo · Integraciones (Matrix/Valet, Mastodon, OpenGist, Umami) · MCP · CLI migrate/check/backup/reindex · Despliegue definitivo.