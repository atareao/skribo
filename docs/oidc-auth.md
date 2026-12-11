# Auth OIDC Pocket ID — Autenticación con Pocket ID
## Qué es
Implementación de autenticación OIDC utilizando el flujo PKCE S256 con Pocket ID. La sesión se mantiene mediante una cookie firmada `skribo_session` (HMAC-SHA256) con un tiempo de vida de 24 horas. La autenticación está protegida por un middleware (`auth_middleware` en `src/web.rs`) que valida la cookie en cada request a `/admin*` y `/api/admin*`. La validación de identidad es estricta: el email del usuario debe coincidir con `auth.admin_email` configurado en settings, y el `id_token` debe confirmar `email_verified` y `nonce`.

## Ficheros implicados
- `src/api/auth.rs`: Contiene la lógica OIDC (`OidcClient`), endpoints (`/auth/oidc/login`, `/auth/oidc/callback`, `/auth/oidc/logout`), y la gestión de PKCE (generación/intercambio de códigos).
- `src/web.rs`: Contiene `auth_middleware` que aplica la validación de `skribo_session` en el router admin.
- `src/config/settings.rs`: Almacena `auth.oidc_issuer`, `auth.oidc_client_id`, `auth.oidc_client_secret`, `auth.admin_email`, y `auth.session_secret`.
- `admin-ui/src/pages/Login.tsx`: Componente de UI para iniciar sesión.

## Cómo funciona
1. **Login:** `GET /auth/oidc/login` genera PKCE (S256), guarda `code_verifier` en cookie temporal `oidc_pkce`, y redirige al IdP (`authorize_url`).
2. **Callback:** `GET /auth/oidc/callback` recibe el `code`, intercambia por tokens, valida `id_token` (firma JWKS, `aud`, `iss`, `exp`, `email_verified`), y si es exitoso y el email coincide con `auth.admin_email`, emite la cookie `skribo_session`.
3. **Sesión:** `auth_middleware` lee `skribo_session` en cada request, extrae el email, y si es válido, inyecta `AdminEmail` en extensions.
4. **Logout:** `GET /auth/oidc/logout` borra la cookie `skribo_session`.

## Config/Variables
La configuración se gestiona vía `settings` (Grupo 1):
- `auth.oidc_issuer`: URL del IdP (ej. `http://localhost:1411`).
- `auth.oidc_client_id`: ID del cliente OIDC.
- `auth.oidc_client_secret`: Secreto del cliente (se guarda enmascarado).
- `auth.admin_email`: Email de administrador esperado para la validación.
- `auth.session_secret`: Secreto de sesión (64 bytes aleatorios, base64 URL-safe, se genera en el Setup Wizard).

## Habilitar/Desplegar
1. Completar el Setup Wizard (`/admin/setup`) para generar `auth.session_secret` y `auth.oidc_redirect_uri`.
2. Asegurar que `auth.oidc_issuer` y credenciales estén configurados en `settings`.
3. El middleware `auth_middleware` se aplica automáticamente a `/admin*` y `/api/admin*`.

## Decisiones clave
- **Cookie:** 24h de expiración, sin mecanismo de refresh automático.
- **Rate Limiting:** No implementado en esta fase; diferido a la fase de hardening.
- **Session Secret:** Se requiere un secreto de al menos 32 bytes (500 bits) para seguridad robusta.
- **Fail-Closed:** La autenticación es estricta; cualquier fallo en la lectura de BD (`read_pool`) deniega acceso (401/500), sin caer a caché `ArcSwap`.

## Follow-ups
- Implementar rate limiting en rutas `/auth/oidc/*`.
- Automatizar E2E testing contra Pocket ID local (`localhost:1411`) en el CI.
- Refinar la validación de email (ej. RFC 5322) en lugar de solo la presencia de `@`.

## Related
[[setup-wizard]]
[[dynamic-config]]