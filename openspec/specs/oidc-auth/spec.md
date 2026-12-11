# oidc-auth Specification

## Purpose
Implementa autenticación robusta para el panel de administración usando Pocket
ID (OIDC Authorization Code + PKCE), validando el `id_token` via JWKS,
exigiendo que el email coincida con el admin configurado y emitiendo una cookie
de sesión firmada.

## Requirements

### Requirement: Flujo OIDC Authorization Code + PKCE
El backend SHALL implementar el flujo completo:
1. `GET /auth/oidc/login` → genera `code_verifier`/`code_challenge` (S256),
   guarda `state` y `code_verifier` en sesión temporal, redirige a
   `oidc_issuer/authorize` con `response_type=code`, `scope=openid email`,
   `code_challenge_method=S256`.
2. Callback `GET /auth/oidc/callback?code=...&state=...` → verifica `state`,
   intercambia `code` por tokens en `token_endpoint` usando `code_verifier`,
   valida `id_token` (firma JWKS, `aud`, `exp`, `iss`, `nonce` si aplica),
   extrae `email` y `email_verified`.
3. Si `email == admin_email` y `email_verified == true` → emite cookie
   `skribo_session` firmada, redirige a `/admin/dashboard`.
4. `GET /auth/oidc/logout` → borra cookie, redirige a `/`.

#### Scenario: Login exitoso con email verificado
- **WHEN** usuario completa flujo OIDC y `email == admin_email` con `email_verified = true`
- **THEN** se emite cookie `skribo_session` firmada y redirige a `/admin/dashboard`

#### Scenario: Login rechazado por email no autorizado
- **WHEN** flujo OIDC completa pero `email != admin_email`
- **THEN** se devuelve error 403 "No autorizado" y no se emite cookie

#### Scenario: Login rechazado por email no verificado
- **WHEN** flujo OIDC completa pero `email_verified = false`
- **THEN** se devuelve error 403 "Email no verificado" y no se emite cookie

### Requirement: Validación de id_token via JWKS
El backend SHALL obtener las claves públicas desde `oidc_issuer/.well-known/jwks.json`
(caché con TTL razonable) y validar la firma del `id_token` (RS256/ES256),
`aud == oidc_client_id`, `iss == oidc_issuer`, `exp` futuro, `nonce` si se usó.

#### Scenario: id_token con firma inválida
- **WHEN** `id_token` no valida contra JWKS
- **THEN** flujo aborta con error 401 "Token inválido"

#### Scenario: id_token expirado
- **WHEN** `exp` del `id_token` es anterior a ahora
- **THEN** flujo aborta con error 401 "Token expirado"

### Requirement: Cookie de sesión firmada
La cookie `skribo_session` SHALL contener `sub` (email), `iat`, `exp` (ej. 24h),
firmada con `session_secret` (HMAC-SHA256), atributos:
`HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=86400`.

#### Scenario: Cookie emitida con atributos seguros
- **WHEN** login exitoso
- **THEN** `Set-Cookie` incluye `HttpOnly`, `Secure`, `SameSite=Lax`, `Path=/`

#### Scenario: Middleware valida cookie en cada request a /admin*
- **WHEN** request a `/admin/*` o `/api/admin/*` con cookie válida
- **THEN** request prosigue, `request.extensions` incluye `admin_email`

#### Scenario: Request sin cookie o cookie inválida
- **WHEN** request a `/admin/*` sin cookie o con firma inválida/expirada
- **THEN** redirige a `/auth/oidc/login` (HTML) o devuelve 401 (API)

### Requirement: Protección de rutas admin
Todas las rutas bajo `/admin` (SPA) y `/api/admin/*` (API) SHALL requerir
autenticación OIDC válida. El endpoint `GET /health` SHALL permanecer público.

#### Scenario: /health público sin auth
- **WHEN** `GET /health` sin cookie
- **THEN** devuelve 200 `{"status":"ok"}`

#### Scenario: /api/admin/settings requiere auth
- **WHEN** `GET /api/admin/settings` sin cookie válida
- **THEN** devuelve 401 `{"error":"unauthorized"}`
