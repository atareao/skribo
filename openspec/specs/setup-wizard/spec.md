# setup-wizard Specification

## Purpose
Proporciona un asistente de primer arranque que guía al administrador en la
configuración inicial obligatoria (URL base, Pocket ID, admin) y genera los
secretos criptográficos necesarios, deshabilitándose permanentemente tras
completarse.

## Requirements

### Requirement: Activación condicional
El Setup Wizard SHALL estar accesible en `/admin/setup` **solo si** la base de
datos está vacía y no existe el setting `auth.setup_completed = "true"`.

#### Scenario: BD vacía sin setup_completed
- **WHEN** se accede a `/admin` con BD recién creada
- **THEN** redirige a `/admin/setup` y muestra el formulario inicial

#### Scenario: BD ya configurada
- **WHEN** existe `auth.setup_completed = "true"` en `settings`
- **THEN** `/admin/setup` devuelve 404 y `/admin` redirige a login OIDC

### Requirement: Formulario de configuración inicial
El wizard SHALL presentar un formulario con campos obligatorios:
- `site_url` (URL base pública, ej. `https://atareao.es`)
- `site_title` (título del sitio)
- `author_name` (nombre del autor)
- `oidc_issuer` (URL del issuer Pocket ID, ej. `https://auth.example.com`)
- `oidc_client_id` (Client ID de Pocket ID)
- `oidc_client_secret` (Client Secret de Pocket ID)
- `admin_email` (email del administrador, debe coincidir con cuenta Pocket ID)

#### Scenario: Envío válido del wizard
- **WHEN** se envía el formulario con todos los campos válidos
- **THEN** se persisten en `settings` con sus categorías correspondientes

### Requirement: Generación de session_secret
Al completar el wizard, el backend SHALL generar un `session_secret` aleatorio
de 64 bytes usando `OsRng` y almacenarlo en `settings` con `is_secret = 1`
y `category = "auth"`.

#### Scenario: session_secret generado y persistido
- **WHEN** el wizard completa exitosamente
- **THEN** existe `session_secret` en `settings` con 64 bytes aleatorios, `is_secret = 1`

### Requirement: Marcado de setup completado
Tras guardar la configuración, el backend SHALL escribir
`auth.setup_completed = "true"` en `settings` y redirigir al login OIDC de
Pocket ID.

#### Scenario: Redirección a login OIDC tras wizard
- **WHEN** el formulario se procesa correctamente
- **THEN** respuesta HTTP 302 a `/auth/oidc/login` (inicio de flujo PKCE)

### Requirement: Persistencia de `auth.oidc_redirect_uri` al completar el wizard
Al completar el wizard, el backend SHALL persistir `auth.oidc_redirect_uri`
derivado de `site_url` como `"{site_url sin barra final}/auth/oidc/callback"`
(categoría `auth`, no secreto), normalizando cualquier barra final de
`site_url` para no producir doble barra. Sin este setting, el handler de
login OIDC falla con 500 (`oidc_redirect_uri vacío`) tras el wizard.

#### Scenario: redirect_uri derivado de site_url persistido tras el wizard
- **GIVEN** un `site_url = "http://localhost:8799"`
- **WHEN** se envía un payload válido a `POST /admin/setup`
- **THEN** existe en `settings` la clave `auth.oidc_redirect_uri` con valor `"http://localhost:8799/auth/oidc/callback"`, categoría `auth` e `is_secret = 0`
- **AND** el redirect 302 a `/auth/oidc/login` ya no produce un 500 por `oidc_redirect_uri` vacío

#### Scenario: site_url con barra final no duplica la barra
- **GIVEN** un `site_url = "https://misitio.com/"`
- **WHEN** se envía un payload válido a `POST /admin/setup`
- **THEN** `auth.oidc_redirect_uri = "https://misitio.com/auth/oidc/callback"` (sin doble barra)

### Requirement: Reactivación manual (reset-auth)
El comando CLI `skribo reset-auth` SHALL borrar `auth.setup_completed` y
`session_secret` de `settings`, reactivando el wizard en el siguiente acceso a
`/admin`.

El efecto SHALL ser **en caliente**, sin reiniciar el server: `reset-auth` corre
en otro proceso y solo toca la BD (fuente de verdad), así que las rutas
protegidas (`/admin*`, `/api/admin*` y `GET /admin/setup`) SHALL leer el estado
vivo de `settings` (`auth.setup_completed`, `auth.session_secret`,
`auth.admin_email`) en cada request vía `read_pool`, no solo el `ArcSwap`
cacheado. Las rutas públicas pueden seguir usando el `ArcSwap` (sin degradación).
Si hubiera caché con TTL, deberá ser ≤1s para cumplir "siguiente acceso".

#### Scenario: Reset de auth via CLI
- **WHEN** se ejecuta `skribo reset-auth`
- **THEN** se eliminan `auth.setup_completed` y `session_secret`; siguiente acceso a `/admin` muestra wizard

#### Scenario: Reset-auth surte efecto en caliente sin reiniciar
- **GIVEN** un server en marcha con sesión válida (`skribo_session`)
- **WHEN** se ejecuta `skribo reset-auth` en otro proceso (solo borra claves en BD)
- **THEN** el siguiente `GET /admin` con la cookie vieja responde `302 → /admin/setup`
- **AND** `GET /api/admin/me` con la cookie vieja responde `401`
- **AND** `GET /admin/setup` responde `200`
- **AND** todo ello sin reiniciar el server
