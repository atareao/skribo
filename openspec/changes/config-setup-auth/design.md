# Design

## Context

Ver `proposal.md - Why`. Fase 0 ya entrega: `Cargo.toml`, estructura `src/`, BD
SQLite con tabla `settings`, HTTP server con `/health`, `admin-ui` esqueleto. En
esta fase añadimos: config dinámica (`ArcSwap`), Setup Wizard, Auth OIDC Pocket
ID, y las páginas React correspondientes.

## Goals / Non-Goals

**Goals:**
- Config 100% dinámica en caliente (`ArcSwap<RuntimeConfig>`), secretos
  enmascarados en API, categorías, "Probar conexión".
- Setup Wizard en `/admin/setup` condicional a BD vacía, genera
  `session_secret` 64 bytes, marca `auth.setup_completed`.
- Auth OIDC Pocket ID (PKCE + JWKS), cookie firmada `skribo_session`,
  middleware protege `/admin*` y `/api/admin*`.
- Panel React: `SetupWizard`, `SiteSettings` (pestañas + test conexión),
  `Login` (inicia flujo OIDC), `AdminLayout` con auth context.

**Non-Goals:**
- Contenidos, SSR público, SEO, MCP, integraciones Matrix/Valet/Mastodon/OpenGist/Umami,
  CLI migrate/check/backup/reindex, despliegue definitivo.

## Decisions

- **`ArcSwap<RuntimeConfig>` para config en caliente**: Lecturas sin lock
  (`load()`), escrituras atómicas (`store()`). Alternativa descartada:
  `RwLock<Config>` (bloquea lecturas en escritura; `ArcSwap` es lock-free
  para lecturas, crítico en servidor web).
- **Tabla `settings` única con `is_secret`**: Simplifica esquema vs tablas
  separadas por categoría. Secretos nunca en logs ni respuestas API.
- **OIDC PKCE obligatorio**: Mitiga ataques de interceptación de `code`.
  Pocket ID soporta PKCE; `openidconnect` crate lo maneja nativamente.
- **JWKS caché en memoria con TTL**: Evita request HTTP en cada validación.
  TTL configurable (ej. 1h), refresco background si `kid` no encontrado.
- **Cookie firmada HMAC-SHA256 con `session_secret`**: `axum-extra`
  `CookieJar` + `Key` deriva de `session_secret`. No JWT en cookie (evita
  tamaño y revocación); revocación via expiración + rotación de secreto.
- **Middleware auth en router Axum**: `tower::ServiceBuilder` +
  `from_fn(auth_middleware)` aplicado a `/admin*` y `/api/admin*`. `/health`
  queda fuera.
- **Setup Wizard condicional**: Middleware que chequea
  `settings.get("auth.setup_completed") != "true"` y BD vacía → redirige a
  `/admin/setup`. Una vez completado, middleware deja pasar a auth OIDC.
- **React: `AuthContext` + `useAuth` hook**: Estado global de sesión
  (`userEmail`, `loading`, `logout()`). `AdminLayout` muestra `Login` si no
  autenticado, `Dashboard` + `Sidebar` si autenticado.
- **"Probar conexión" sin persistir**: Endpoints `POST /api/admin/settings/test/:category`
  reciben credenciales en body, intentan conexión, devuelven resultado, no
  tocan `settings`.

## Risks / Trade-offs

- **[`ArcSwap` requiere `RuntimeConfig: Clone + Send + Sync`]** → usar
  `Arc<RuntimeConfig>` interno, derivar `Clone` manual o con `#[derive]`.
  Mitigación: `RuntimeConfig` contiene solo tipos `Clone` (String, u16,
  Option<String>, etc.).
- **[Secretos en `settings` podrían filtrarse en backups/BD]** → `is_secret=1`
  nunca en `SELECT *`; API enmascara; `pg_dump`/`sqlite3 .dump` incluirá
  valores reales. Mitigación: documentar que backups BD contienen secretos;
  cifrado en reposo a nivel de volumen/host.
- **[Rotación de `session_secret` invalida sesiones]** → aceptable; admin
  vuelve a loguear. `skribo reset-auth` rota secreto y reactiva wizard.
- **[JWKS `kid` no encontrado]** → refrescar caché una vez y reintentar;
  fallar si persiste.
- **[PKCE `code_verifier` en memoria (no BD)]** → si proceso reinicia entre
  `/login` y `/callback`, falla. Mitigación: `code_verifier` en cookie
  firmada temporal (`oidc_pkce`) con `Max-Age=600` (10 min).
- **[Setup Wizard expuesto si BD vacía en red pública]** → riesgo bajo
  (instancia nueva); mitigar con firewall/VPN o completar wizard
  inmediatamente tras deploy.

## Migration Plan

- Migración `0002_settings_defaults.sql` (opcional): insertar filas por
  defecto para settings no secretos (`site_url`, `site_title`, `author_name`,
  `log_level`, `log_format`, `trust_proxy`).
- `skribo reset-auth` implementado como subcomando CLI que borra
  `auth.setup_completed` y `session_secret`.

## Open Questions

- **TTL JWKS**: ¿1h es suficiente? ¿Configurable via setting?
- **Duración cookie `skribo_session`**: ¿24h fija o configurable?
- **Rate limiting en `/auth/oidc/login` y `/callback`**: ¿añadir en esta fase o en hardening posterior?
