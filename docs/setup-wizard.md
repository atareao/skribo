# Setup Wizard — primer arranque

## Qué es y por qué

Asistente de configuración inicial que se activa **solo** cuando la instancia aún no
está configurada (`auth.setup_completed` es `false`). Evita arrancar con una
instalación sin identidad de sitio ni proveedor de autenticación: en el primer acceso
al panel obliga a declarar la URL/título/autor del sitio y la conexión OIDC (Pocket
ID), genera el secreto de sesión y, al completar, cede el control al flujo OIDC
(Grupo 3). Mientras no se completa, cualquier ruta `/admin*` (salvo el propio wizard
y los assets) redirige al wizard.

Fuera de alcance en este grupo: la autenticación OIDC en sí y la protección de
`/api/admin/*` (Grupo 3, tareas 3.1–3.7). El 302 final apunta a `/auth/oidc/login`,
que implementa el Grupo 3.

## Ficheros implicados

| Fichero | Rol |
|---|---|
| `src/web.rs` | `setup_wizard_middleware` (redirige `/admin*` → `/admin/setup` si no completado); `AdminUiAssets` (`rust-embed` de `admin-ui/dist/`); `serve_embedded_index()` (sirve `index.html` embebido con `Content-Type` y fallback 500); `create_router()` monta rutas `/admin/setup` (GET/POST) y SPA bajo `/admin`, y aplica el middleware con estado |
| `src/api.rs` | `SetupPayload` (7 campos, `deny_unknown_fields`); `get_admin_setup()` (200 HTML embebido o 404 si ya completado); `post_admin_setup()` (valida, genera secreto, persiste en transacción, 302) |
| `src/config/settings.rs` | `RuntimeConfig.auth.setup_completed` / `session_secret` / campos OIDC y `general.author_name` (leídos por `populate_config()`); `SettingsStore::set_many()` (upsert transaccional + un solo `reload()`); `SettingsStore::delete_keys()` (borra claves + `reload()`); `SettingsStore::get_key()` (lectura puntual desde BD) |
| `src/main.rs` | Subcomando `Commands::ResetAuth` (`skribo reset-auth`): migra BD, carga `SettingsStore` y borra `auth.setup_completed` + `auth.session_secret` |
| `admin-ui/src/pages/SetupWizard.tsx` | Formulario React + Ant Design (`SetupFormValues`), validación en vivo, `POST /admin/setup` con `fetch` y manejo del 302 (ver contrato) |
| `admin-ui/vite.config.ts` | `base: '/admin/'` para que la SPA se sirva correctamente bajo `/admin` |
| `src/error.rs` | `AppError::NotFound` usado por `GET /admin/setup` cuando ya está completado |

## Cómo funciona

### Activación condicional

- `RuntimeConfig.auth.setup_completed` (bool, default `false`, persistido como
  `auth.setup_completed` en `settings`) es la bandera de estado. Se lee en memoria
  vía `SettingsStore::get()` (`ArcSwap`, sin tocar BD por request).
- `SettingsStore::populate_config()` mapea `general.author_name` y todas las claves
  `auth.*` (incl. `auth.setup_completed`, `auth.session_secret`).

### Middleware (`setup_wizard_middleware`, `src/web.rs`)

Aplicado con `from_fn_with_state` sobre el router admin (`/admin*` y
`/api/admin/*` montados bajo ese router). Lógica:

1. Excluye siempre `/admin/setup` y `/admin/assets/*` (sirve el wizard y sus assets).
2. Solo actúa si el path empieza por `/admin` (nota: `/api/admin/*` empieza por
   `/api`, por lo que **no** lo intercepta; la protección auth de `/api/admin/*` queda
   diferida al Grupo 3, tarea 3.7).
3. Si `!config.auth.setup_completed` → responde **302 Found** con
   `Location: /admin/setup` (body vacío).
4. Si está completado → pasa la request (el middleware OIDC se añadirá en Grupo 3;
   hay un `TODO Grupo 3` en el código).

### SPA embebida bajo `/admin`

- `AdminUiAssets` embebe `admin-ui/dist/` con `rust-embed` en tiempo de compilación
  (el build de `admin-ui` debe preceder a `cargo build --release`).
- `serve_embedded_index()` sirve `index.html` embebido con
  `Content-Type: text/html; charset=utf-8` (o 500 «Admin UI no disponible» si falta).
  Lo reutilizan `serve_admin_spa()` (`/admin`) y `get_admin_setup()`.
- `serve_admin_asset()` sirve `/admin/assets/{*file}` mapeando a `assets/...` con
  MIME inferido (`mime_guess`).
- El router registra `GET /admin/setup` → `get_admin_setup`, `POST /admin/setup` →
  `post_admin_setup`, `GET /admin` → SPA, `/admin/assets/*` y fallback
  `/admin/{*path}` → SPA. La SPA se construye con `base: '/admin/'` (Vite).

## Contrato de `POST /admin/setup`

### Request

- `Content-Type: application/json`. Body JSON con **7 campos sin prefijo** (el
  struct `SetupPayload` lleva `#[serde(deny_unknown_fields)]`; campos desconocidos o
  JSON malformado → 400):

| Campo | Validación |
|---|---|
| `site_url` | no vacío (trim) y URL válida (`url::Url::parse`) |
| `site_title` | no vacío (trim) |
| `author_name` | no vacío (trim) |
| `oidc_issuer` | no vacío (trim) y URL válida |
| `oidc_client_id` | no vacío (trim) |
| `oidc_client_secret` | no vacío (trim) |
| `admin_email` | no vacío (trim) y email básico (contiene `@`, no al inicio/fin) |

### Respuestas

- **Éxito:** `302 Found` con cabecera `Location: /auth/oidc/login` y body vacío.
  (El flujo OIDC del destino es Grupo 3.)
- **400 Bad Request:** `{"error":"..."}` (`Content-Type` JSON) para JSON inválido,
  campos faltantes/desconocidos, valores vacíos o URL/email inválidos. El rechazo de
  deserialización se mapea a 400 (no 422) para preservar el contrato.
- **409 Conflict:** `{"error":"setup already completed"}` si el setup ya estaba
  completado (re-verificado en BD bajo lock).
- **500 Internal Server Error:** `{"error":"..."}` ante fallo generando el secreto o
  persistiendo.

### Detección del 302 en el frontend

El navegador seguiría un 302 de `fetch` de forma opaca y el SPA perdería el control.
Por eso `SetupWizard.tsx` envía `fetch('/admin/setup', { method: 'POST', redirect: 'manual', ... })`
y considera éxito cuando `response.type === 'opaqueredirect'` (o `status === 0`);
entonces navega con `window.location.href = '/auth/oidc/login'`. Los errores se leen
como JSON `{ error }` y se muestran en un `Alert` + `message.error`.

## Mapeo de campos a settings

| Campo del payload | Clave en `settings` | categoría | secreto |
|---|---|---|---|
| `site_url` | `general.site_url` | `general` | no |
| `site_title` | `general.site_title` | `general` | no |
| `author_name` | `general.author_name` | `general` | no |
| `oidc_issuer` | `auth.oidc_issuer` | `auth` | no |
| `oidc_client_id` | `auth.oidc_client_id` | `auth` | no |
| `oidc_client_secret` | `auth.oidc_client_secret` | `auth` | sí (`is_secret=1`) |
| *(derivado de `site_url`)* | `auth.oidc_redirect_uri` | `auth` | no |
| `admin_email` | `auth.admin_email` | `auth` | no |
| *(generado)* | `auth.session_secret` | `auth` | sí (`is_secret=1`) |
| *(constante)* | `auth.setup_completed` | `auth` | no (valor `"true"`) |

- `auth.session_secret`: 64 bytes aleatorios de `rand::rngs::OsRng` (`try_fill_bytes`),
  codificados en base64 `URL_SAFE_NO_PAD` (`base64::engine::general_purpose::URL_SAFE_NO_PAD`).
- `auth.oidc_redirect_uri`: se **deriva y persiste** como
  `"{site_url canónico}/auth/oidc/callback"` (categoría `auth`, no secreto). La
  normalización de `site_url` es única para todo el handler: `trim()` + quitar barra
  final; si queda vacía, o el derivado no parsea como URL http/https, el wizard
  responde **400** (no se persiste nada). Sin este setting,
  `GET /auth/oidc/login` fallaba con 500 (`oidc_redirect_uri vacío`).
- Todo se persiste en **una sola transacción** mediante `SettingsStore::set_many()`,
  que hace upsert por clave y un único `reload()` tras el commit (config en caliente).

## Concurrencia y TOCTOU

`AppState` guarda un `setup_lock: Arc<Mutex<()>>`. `post_admin_setup` adquiere el
lock antes de persistir y, **dentro del lock**, re-lee `auth.setup_completed` desde
BD con `SettingsStore::get_key()` (fuente de verdad, no solo el `ArcSwap`) para
evitar que dos requests concurrentes completen el wizard a la vez. Si ya está
completado devuelve 409.

## `GET /admin/setup`

- Si `auth.setup_completed` es `true` → `404 Not Found` (`AppError::NotFound("Setup ya completado")`).
- Si no → sirve el `index.html` embebido de la SPA (200, `text/html; charset=utf-8`),
  que monta `SetupWizard.tsx` en la ruta `/admin/setup` del router cliente.

## `skribo reset-auth`

Subcomando CLI (`src/main.rs`, `Commands::ResetAuth`): abre BD, ejecuta migraciones,
construye `SettingsStore` y llama a
`delete_keys(&["auth.setup_completed", "auth.session_secret"])`. Esto elimina ambas
claves (transacción + `reload()`); al quedar `setup_completed` ausente, la config
vuelve a su default `false` y el siguiente acceso a `/admin` muestra de nuevo el
wizard. El resto de settings (site/OIDC) se conservan.

```bash
skribo reset-auth
```

### Efecto en caliente (sin reiniciar)

`reset-auth` corre en **otro proceso** y solo toca la BD (fuente de verdad). Para que
surta efecto en el **siguiente acceso** sin reiniciar el server, las rutas protegidas
leen el estado vivo de auth en cada request vía `read_pool` (no el `ArcSwap` cacheado):

- `setup_wizard_middleware` y `auth_middleware` (`src/web.rs`) y
  `GET /admin/setup` (`get_admin_setup` en `src/api.rs`) leen
  `SettingsStore::live_auth_state()` (`auth.setup_completed`, `auth.session_secret`,
  `auth.admin_email`).
- Comportamiento **fail-closed** ante error de BD: `setup_wizard_middleware` trata el
  fallo como no-completado (302 a `/admin/setup`); `auth_middleware` deniega (401 JSON
  en `/api/*`, 500 en SPA) sin caer a la caché; `GET /admin/setup` propaga el error
  (500). Nunca se asume "completado" desde la caché.
- Las rutas públicas siguen usando el `ArcSwap` (sin degradación). No se añaden
  env/ficheros nuevos; no hay TTL de caché interpuesto (lectura directa por request,
  bajo volumen, solo admin).

## Decisiones y notas

- El 302 (en vez de un 200 JSON con URL) desacopla al backend del router del cliente;
  el SPA lo resuelve con `redirect: 'manual'` para no perder el control de navegación.
- `GET /admin/setup` devuelve 404 cuando ya está completado para no exponer el wizard
  en una instancia configurada.
- La validación de `admin_email` es deliberadamente básica (contiene `@`, no en
  extremos); la verificación fuerte la hace el IdP OIDC (Grupo 3).
- Los secretos (`oidc_client_secret`, `session_secret`) se guardan con
  `is_secret=1` y la API de settings los enmascara (`MASKED_SECRET`) en lecturas.

## Follow-ups

- **Grupo 3 (oidc-auth):** implementar `/auth/oidc/login` y `/auth/oidc/callback`
  (PKCE, Pocket ID), cookie de sesión firmada con `auth.session_secret`, middleware
  de auth que proteja `/admin*` y `/api/admin/*` (tarea 3.7) y logout. El 302 del
  wizard y el `TODO Grupo 3` en `web.rs` son los puntos de enganche.
- **React Router:** cuando el SPA crezca más allá del wizard, introducir routing
  cliente formal; hoy la SPA sirve el mismo `index.html` como fallback bajo `/admin`.
