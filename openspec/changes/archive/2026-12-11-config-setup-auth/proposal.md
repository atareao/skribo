# Proposal

## Why

Skribo arranca con solo 7 variables de entorno de infraestructura, pero toda la
configuración operativa (credenciales, integraciones, comportamiento) debe
gestionarse en caliente desde el panel de administración sin reiniciar el
contenedor. Además, el primer arranque requiere un asistente guiado para
configurar Pocket ID (OIDC) y crear la sesión de admin, y el acceso a `/admin`
debe protegerse con autenticación robusta. Sin esto, no hay forma segura de
administrar el CMS ni de almacenar secretos.

## What Changes

- **Config dinámica en caliente**: Nueva tabla `settings` con `is_secret`,
  `category`, `updated_at`; API `GET/PUT /api/admin/settings` que enmascara
  secretos (`{"has_value":true,"masked":"•••"}`) y recarga atómica vía
  `ArcSwap<RuntimeConfig>` sin reiniciar proceso.
- **Setup Wizard** (`/admin/setup`): Se activa solo en BD vacía sin
  `auth.setup_completed`. Formulario para URL base, título, autor, parámetros
  Pocket ID (`oidc_issuer`, `oidc_client_id`, `oidc_client_secret`,
  `admin_email`). Genera `session_secret` 64 bytes aleatorio, marca
  `auth.setup_completed=true` y redirige a login OIDC. `skribo reset-auth`
  reactiva el wizard.
- **Auth OIDC Pocket ID**: Flujo Authorization Code + PKCE, validación
  `id_token` via JWKS, comprobación `email == admin_email` y
  `email_verified == true`. Cookie firmada `skribo_session`
  (`HttpOnly; Secure; SameSite=Lax; Path=/`). Protege `/admin/*` y
  `/api/admin/*`.
- **Panel admin React**: `SetupWizard.tsx` con validación en vivo,
  `SiteSettings.tsx` con pestañas por categoría + botón "Probar conexión",
  flujo login OIDC → `/admin/dashboard`.

## Capabilities

### New Capabilities
- `dynamic-config`: Configuración 100% en caliente desde UI, persistencia en
  `settings`, recarga `ArcSwap`, secretos enmascarados en API.
- `setup-wizard`: Asistente de primer arranque en `/admin/setup`, genera
  `session_secret`, habilita OIDC, deshabilita permanentemente tras completar.
- `oidc-auth`: Autenticación Pocket ID (Authorization Code + PKCE), JWKS,
  cookie firmada, protección `/admin` y API admin.

### Modified Capabilities
- `database`: Añade tabla `settings` con campos `is_secret`, `category`,
  `updated_at` (ya creada en Fase 0, ahora se usa operativamente).
- `http-service`: Añade middleware de autenticación OIDC en rutas `/admin*`
  y `/api/admin*`, y endpoint `GET /health` sigue público.

## Impact

- **Código nuevo**: `src/config/settings.rs` (RuntimeConfig, ArcSwap),
  `src/api/auth.rs` (OIDC middleware, login, callback, logout),
  `src/api/admin.rs` (settings CRUD), `admin-ui/src/pages/SetupWizard.tsx`,
  `SiteSettings.tsx`, `Login.tsx`, `AdminLayout.tsx` con auth context.
- **BD**: Tabla `settings` ya existe; se añaden filas por defecto en migración
  o al completar wizard.
- **Dependencias**: `openidconnect` (ya en Cargo.toml), `axum-extra` para
  cookies, `arc-swap` (ya en Cargo.toml).
- **Seguridad**: Secretos nunca en logs ni respuestas API; cookies `HttpOnly`
  `Secure` `SameSite=Lax`; PKCE obligatorio.
- **Operaciones**: `skribo reset-auth` para recuperación de acceso; cero
  reinicios para cambios de config.
