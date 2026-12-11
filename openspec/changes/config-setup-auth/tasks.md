# Tasks

## 1. Config dinámica (dynamic-config)

- [x] 1.1 Crear `src/config/settings.rs` con `RuntimeConfig` (todos los settings tipados), `ArcSwap<RuntimeConfig>`, carga inicial desde `settings` table, y método `reload()` que recarga atómicamente; verificar con test unitario que `load()` devuelve config por defecto y `reload()` actualiza tras cambio en BD
- [x] 1.2 Implementar `GET /api/admin/settings` en `src/api/admin.rs`: devuelve todos los settings agrupados por `category`, secretos enmascarados (`{"has_value":true,"masked":"•••"}`); test: setting no secreto en claro, secreto enmascarado
- [x] 1.3 Implementar `PUT /api/admin/settings` en `src/api/admin.rs`: actualiza `settings` en transacción, si campo secreto viene igual a máscara conserva valor previo, llama `RuntimeConfig::reload()`; test: actualización se aplica sin reiniciar, secreto no se sobrescribe con máscara
- [x] 1.4 Añadir endpoints "Probar conexión" `POST /api/admin/settings/test/{category}` para `matrix`, `valet`, `mastodon`, `opengist`, `umami`, `smtp`; cada uno valida credenciales recibidas en body y devuelve éxito/fallo sin persistir; test unitario por categoría
- [x] 1.5 Documentar config dinámica en `docs/dynamic-config.md` (tabla settings, ArcSwap, API, secretos, categorías, test conexión) y verificar rutas/comandos

## 2. Setup Wizard (setup-wizard)

- [x] 2.1 Implementar middleware `setup_wizard_middleware` en `src/web/mod.rs`: intercepta `/admin*`, chequea `auth.setup_completed` en BD; si no existe y BD vacía → redirige a `/admin/setup`; si existe → pasa a auth OIDC; test: BD vacía redirige, BD configurada pasa
- [x] 2.2 Crear `GET /admin/setup` en `src/api/admin.rs`: sirve página HTML (o JSON para SPA) con formulario inicial; test: devuelve 200 solo si BD vacía sin setup_completed
- [x] 2.3 Crear `POST /admin/setup` en `src/api/admin.rs`: valida campos obligatorios, genera `session_secret` 64 bytes (`OsRng`), persiste todos los settings en categorías `general` y `auth`, escribe `auth.setup_completed=true`, redirige a `/auth/oidc/login`; test: wizard completa y redirige, settings persistidos con secretos
- [x] 2.4 Implementar `skribo reset-auth` en `src/main.rs`: borra `auth.setup_completed` y `session_secret` de `settings`; test: tras reset, siguiente acceso a `/admin` muestra wizard
- [x] 2.5 `admin-ui/src/pages/SetupWizard.tsx`: formulario React + Ant Design con validación en vivo (URL, email, campos requeridos), envío a `POST /admin/setup`, manejo errores, loading; test: build `npm run build` genera `dist/`

## 3. Auth OIDC Pocket ID (oidc-auth)

- [x] 3.1 Crear `src/api/auth.rs` con `OidcClient` (inicializa `openidconnect::Client` con issuer, client_id, client_secret, redirect_uri, JWKS cache TTL 1h); test: cliente se construye con config válida
- [x] 3.2 Implementar `GET /auth/oidc/login`: genera PKCE `code_verifier`/`code_challenge` (S256), `state` aleatorio, guarda ambos en cookie firmada temporal `oidc_pkce` (Max-Age=600), redirige a `authorize_url` con `code_challenge_method=S256`; test: redirección con parámetros correctos
- [x] 3.3 Implementar `GET /auth/oidc/callback`: verifica `state` contra cookie, recupera `code_verifier`, intercambia `code` por tokens, valida `id_token` (firma JWKS, `aud`, `iss`, `exp`, `email_verified`), comprueba `email == admin_email`; test: login exitoso emite cookie sesión, email errado → 403, email no verificado → 403
- [x] 3.4 Implementar cookie `skribo_session` firmada (HMAC-SHA256 con `session_secret`): contiene `sub` (email), `iat`, `exp` (24h), atributos `HttpOnly; Secure; SameSite=Lax; Path=/`; test: cookie presente tras login, atributos correctos
- [x] 3.5 Implementar middleware `auth_middleware` en `src/web/mod.rs`: extrae y valida `skribo_session` en cada request a `/admin*` y `/api/admin*`; si válida → inyecta `admin_email` en extensions; si inválida/expirada → 401 (API) o redirect `/auth/oidc/login` (SPA); test: request autenticado pasa, sin cookie → 401/redirect
- [x] 3.6 Implementar `GET /auth/oidc/logout`: borra cookie `skribo_session`, redirige a `/`; test: cookie eliminada
- [x] 3.7 Aplicar middleware auth al router: `/admin*` y `/api/admin*` protegidos, `/health` público; test: `/health` sin auth → 200, `/api/admin/settings` sin auth → 401
- [x] 3.8 `admin-ui/src/pages/Login.tsx`: botón "Iniciar sesión con Pocket ID" → `window.location.href = '/auth/oidc/login'`; test: build OK
- [x] 3.9 `admin-ui/src/context/AuthContext.tsx`: `useAuth` hook con `userEmail`, `loading`, `logout()`, `checkAuth()` (llama `GET /api/admin/me` o similar); `AdminLayout` usa `AuthContext` para mostrar `Login` o `Dashboard`+`Sidebar`; test: build OK

## 4. Verificación de integración

- [x] 4.1 `cargo clippy -- -D warnings` y `cargo fmt --check` limpios
- [x] 4.2 `cargo test` completa (nuevos tests + regresión Fase 0)
- [x] 4.3 `npm run build` en `admin-ui/` genera `dist/` sin errores
- [ ] 4.4 E2E manual: BD vacía → `cargo run -- serve` → `/admin` redirige a `/admin/setup` → completa wizard → redirige a Pocket ID → login → `/admin/dashboard` accesible → cambia setting en `/admin/settings` → aplica sin reiniciar → `skribo reset-auth` → wizard reactivado
- [x] 4.5 Fix wizard `auth.oidc_redirect_uri`: persistir en `post_admin_setup` el redirect_uri derivado de `site_url` (`{site_url sin barra final}/auth/oidc/callback`, categoría `auth`, no secreto) para que el 302 a `/auth/oidc/login` no devuelva 500 por redirect_uri vacío
  - [x] 4.5.1 Test de integración: `POST /admin/setup` válido con `site_url="http://localhost:8799"` persiste `auth.oidc_redirect_uri = "http://localhost:8799/auth/oidc/callback"`; y con `site_url` con barra final no duplica la barra (RED antes de GREEN en `tests/setup_wizard_test.rs`)
  - [x] 4.5.2 Normalización canónica única de `site_url` en `post_admin_setup` (`trim()` + sin barra final) usada tanto para persistir `general.site_url` como para derivar `auth.oidc_redirect_uri`, con validación de que el derivado parsea como URL http/https (400 si no); test: `site_url="  http://localhost:8799/  "` persiste `general.site_url="http://localhost:8799"` y `auth.oidc_redirect_uri="http://localhost:8799/auth/oidc/callback"` parseable (RED antes de GREEN, auditoría `@rust-reviewer`)
- [x] 4.6 Fix `reset-auth` en caliente: las rutas protegidas (`/admin*`, `/api/admin*`, `GET /admin/setup`) leen el estado vivo de `settings` (`auth.setup_completed`, `auth.session_secret`, `auth.admin_email`) vía `read_pool` en cada request, sin reiniciar el server; las públicas siguen en `ArcSwap`
  - [x] 4.6.1 Spec delta en `specs/setup-wizard/spec.md`: requirement "Reactivación manual (reset-auth)" reforzado con efecto en caliente + scenario GIVEN server con sesión válida / WHEN `skribo reset-auth` / THEN `GET /admin` 302 `/admin/setup`, `/api/admin/me` 401, `/admin/setup` 200 sin reinicio
  - [x] 4.6.2 RED: test de integración en `tests/setup_wizard_test.rs` con sesión válida, DELETE directo en BD sin `reload()` (simula otro proceso), aserciones 302/401/200; confirmar fallo por la razón correcta y resto verde
  - [x] 4.6.3 GREEN: `SettingsStore::live_auth_state()` (lectura puntual en `read_pool`) usado por `setup_wizard_middleware`, `auth_middleware` y `get_admin_setup`; fallback a caché solo ante error de BD (con `warn!`)
  - [x] 4.6.4 Gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` en verde
  - [x] 4.6.5 Re-E2E con `harness.sh` (Pocket ID `localhost:1411`): tras wizard+login, `./target/debug/skribo reset-auth` SIN reiniciar → `GET /admin` 302, `/api/admin/me` 401, `/admin/setup` 200
