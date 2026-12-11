# Tasks

## 1. Config dinámica (dynamic-config)

- [ ] 1.1 Crear `src/config/settings.rs` con `RuntimeConfig` (todos los settings tipados), `ArcSwap<RuntimeConfig>`, carga inicial desde `settings` table, y método `reload()` que recarga atómicamente; verificar con test unitario que `load()` devuelve config por defecto y `reload()` actualiza tras cambio en BD
- [ ] 1.2 Implementar `GET /api/admin/settings` en `src/api/admin.rs`: devuelve todos los settings agrupados por `category`, secretos enmascarados (`{"has_value":true,"masked":"•••"}`); test: setting no secreto en claro, secreto enmascarado
- [ ] 1.3 Implementar `PUT /api/admin/settings` en `src/api/admin.rs`: actualiza `settings` en transacción, si campo secreto viene igual a máscara conserva valor previo, llama `RuntimeConfig::reload()`; test: actualización se aplica sin reiniciar, secreto no se sobrescribe con máscara
- [ ] 1.4 Añadir endpoints "Probar conexión" `POST /api/admin/settings/test/{category}` para `matrix`, `valet`, `mastodon`, `opengist`, `umami`, `smtp`; cada uno valida credenciales recibidas en body y devuelve éxito/fallo sin persistir; test unitario por categoría
- [ ] 1.5 Documentar config dinámica en `docs/dynamic-config.md` (tabla settings, ArcSwap, API, secretos, categorías, test conexión) y verificar rutas/comandos

## 2. Setup Wizard (setup-wizard)

- [ ] 2.1 Implementar middleware `setup_wizard_middleware` en `src/web/mod.rs`: intercepta `/admin*`, chequea `auth.setup_completed` en BD; si no existe y BD vacía → redirige a `/admin/setup`; si existe → pasa a auth OIDC; test: BD vacía redirige, BD configurada pasa
- [ ] 2.2 Crear `GET /admin/setup` en `src/api/admin.rs`: sirve página HTML (o JSON para SPA) con formulario inicial; test: devuelve 200 solo si BD vacía sin setup_completed
- [ ] 2.3 Crear `POST /admin/setup` en `src/api/admin.rs`: valida campos obligatorios, genera `session_secret` 64 bytes (`OsRng`), persiste todos los settings en categorías `general` y `auth`, escribe `auth.setup_completed=true`, redirige a `/auth/oidc/login`; test: wizard completa y redirige, settings persistidos con secretos
- [ ] 2.4 Implementar `skribo reset-auth` en `src/main.rs`: borra `auth.setup_completed` y `session_secret` de `settings`; test: tras reset, siguiente acceso a `/admin` muestra wizard
- [ ] 2.5 `admin-ui/src/pages/SetupWizard.tsx`: formulario React + Ant Design con validación en vivo (URL, email, campos requeridos), envío a `POST /admin/setup`, manejo errores, loading; test: build `npm run build` genera `dist/`

## 3. Auth OIDC Pocket ID (oidc-auth)

- [ ] 3.1 Crear `src/api/auth.rs` con `OidcClient` (inicializa `openidconnect::Client` con issuer, client_id, client_secret, redirect_uri, JWKS cache TTL 1h); test: cliente se construye con config válida
- [ ] 3.2 Implementar `GET /auth/oidc/login`: genera PKCE `code_verifier`/`code_challenge` (S256), `state` aleatorio, guarda ambos en cookie firmada temporal `oidc_pkce` (Max-Age=600), redirige a `authorize_url` con `code_challenge_method=S256`; test: redirección con parámetros correctos
- [ ] 3.3 Implementar `GET /auth/oidc/callback`: verifica `state` contra cookie, recupera `code_verifier`, intercambia `code` por tokens, valida `id_token` (firma JWKS, `aud`, `iss`, `exp`, `email_verified`), comprueba `email == admin_email`; test: login exitoso emite cookie sesión, email errado → 403, email no verificado → 403
- [ ] 3.4 Implementar cookie `skribo_session` firmada (HMAC-SHA256 con `session_secret`): contiene `sub` (email), `iat`, `exp` (24h), atributos `HttpOnly; Secure; SameSite=Lax; Path=/`; test: cookie presente tras login, atributos correctos
- [ ] 3.5 Implementar middleware `auth_middleware` en `src/web/mod.rs`: extrae y valida `skribo_session` en cada request a `/admin*` y `/api/admin*`; si válida → inyecta `admin_email` en extensions; si inválida/expirada → 401 (API) o redirect `/auth/oidc/login` (SPA); test: request autenticado pasa, sin cookie → 401/redirect
- [ ] 3.6 Implementar `GET /auth/oidc/logout`: borra cookie `skribo_session`, redirige a `/`; test: cookie eliminada
- [ ] 3.7 Aplicar middleware auth al router: `/admin*` y `/api/admin*` protegidos, `/health` público; test: `/health` sin auth → 200, `/api/admin/settings` sin auth → 401
- [ ] 3.8 `admin-ui/src/pages/Login.tsx`: botón "Iniciar sesión con Pocket ID" → `window.location.href = '/auth/oidc/login'`; test: build OK
- [ ] 3.9 `admin-ui/src/context/AuthContext.tsx`: `useAuth` hook con `userEmail`, `loading`, `logout()`, `checkAuth()` (llama `GET /api/admin/me` o similar); `AdminLayout` usa `AuthContext` para mostrar `Login` o `Dashboard`+`Sidebar`; test: build OK

## 4. Verificación de integración

- [ ] 4.1 `cargo clippy -- -D warnings` y `cargo fmt --check` limpios
- [ ] 4.2 `cargo test` completa (nuevos tests + regresión Fase 0)
- [ ] 4.3 `npm run build` en `admin-ui/` genera `dist/` sin errores
- [ ] 4.4 E2E manual: BD vacía → `cargo run -- serve` → `/admin` redirige a `/admin/setup` → completa wizard → redirige a Pocket ID → login → `/admin/dashboard` accesible → cambia setting en `/admin/settings` → aplica sin reiniciar → `skribo reset-auth` → wizard reactivado
