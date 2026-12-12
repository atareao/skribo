# Dynamic config — configuración en caliente desde tabla `settings`

## Qué es

Configuración de runtime editable sin reiniciar el proceso. Los valores viven en
la tabla SQLite `settings` (clave–valor con flag de secreto) y en memoria como
`RuntimeConfig` tipado publicado atómicamente vía `ArcSwap`. El panel admin lee y
escribe por `GET/PUT /api/admin/settings`; los cambios se aplican en caliente con
un solo `reload()` tras commit. Botón «Probar conexión» por integración en
`POST /api/admin/settings/test/{category}` (sin persistir).

Fuera de alcance: la **protección auth** de `/api/admin/*` (Grupo 3, tarea 3.7) y
el Setup Wizard (Grupo 2). Hoy las rutas admin existen sin middleware de auth.

## Ficheros implicados

| Fichero | Rol |
|---|---|
| `src/config/settings.rs` | `RuntimeConfig` + 10 structs por categoría, `SettingsStore` (`ArcSwap`, `load`/`reload`/`get`, `set_key`, `set_many` transaccional), `SettingValue` (contrato de máscara), `MASKED_SECRET`, `populate_config()`, tests unitarios |
| `src/api.rs` | Handlers `get_settings`/`put_settings`, allowlist `all_settings_meta()` + validadores, endpoints `test/{matrix,valet,mastodon,opengist,umami,mail}`, `admin_routes()` |
| `src/web.rs` | `AppState { db, config, settings }`; monta `admin_routes()` en `/api/admin` (`nest("/api/admin", …)`) |
| `src/main.rs` | `serve`: `Database::new` → `migrate()` → `SettingsStore::new(&db)` → router |
| `src/db/mod.rs` | `Database { read_pool, write_pool }` |
| `src/config.rs` | Config de arranque `AppConfig` (solo env `SKRIBO_*`, no dinámica) |
| `migrations/0001_init.sql` | Tabla `settings` + índice `idx_settings_category` |
| `tests/api_settings_test.rs`, `tests/api_settings_contract_test.rs`, `tests/api_settings_test_category.rs` | Tests de integración (GET agrupado, máscara, PUT transaccional/allowlist, no-persistencia de test) |

## Cómo funciona

### Arranque y carga (`load`)

`SettingsStore::new(&db)` arranca con `RuntimeConfig::default()` en el `ArcSwap`
y ejecuta `load()`: `SELECT key, value, is_secret, category FROM settings`
vía **read_pool**, puebla un `RuntimeConfig` nuevo con `populate_config()` y lo
publica con un único `config.store(Arc::new(config))`. Sin filas en BD se usan
los defaults de cada struct (p. ej. `general.site_title = "Mi sitio Skribo"`,
`mail.enabled = false`). Parseo defensivo en `populate_config()`: bool/u32/u16
inválidos → `warn!` + default (nunca `unwrap_or` silencioso).

### Lectura en caliente

`get()` devuelve `Arc<RuntimeConfig>` con `load_full()` (lectura atómica sin
locks). Consumidores cortan el `Arc` por request; nunca ven una config a medias.

### Pools (read/write)

- **read_pool** (16 conexiones, read-only, `src/db/mod.rs`): `load()`/`get_key()`.
- **write_pool** (1 conexión, serializa escrituras): `set_key` y la transacción
  de `set_many`. Toda escritura de settings pasa por aquí.

### Escritura transaccional (`set_many` + PUT)

`PUT` valida **todas** las claves antes de tocar BD (fail-fast) y luego llama a
`SettingsStore::set_many()`: abre **una** transacción en write_pool, hace upsert
(`INSERT … ON CONFLICT(key) DO UPDATE … updated_at = datetime('now')`) por clave
saltando los secretos enmascarados, `commit`, y **una sola** `reload()` tras el
commit. Todo-o-nada: si algo falla no se persiste nada y la config en memoria no
cambia. `set_key()` es la variante unitaria (upsert + reload) usada por tests.

## Categorías y claves (allowlist)

Fuente única de verdad: `all_settings_meta()` en `src/api.rs` (44 claves).
Cada clave es `<categoria>.<campo>`; el cliente no puede inventar claves ni
falsear `category`/`is_secret`/`description`: se derivan del meta server-side.

| Categoría | Claves | Secretas |
|---|---|---|
| `general` | `site_title`, `site_description`, `site_url`, `language`, `timezone`, `posts_per_page`, `log_level` | — |
| `auth` | `oidc_issuer`, `oidc_client_id`, `oidc_redirect_uri`, `admin_email`, `setup_completed` | `oidc_client_secret`, `session_secret` |
| `mcp` | `enabled`, `transport`, `http_path` | `bearer_token` |
| `matrix` | `enabled`, `homeserver`, `room_id` | `access_token` |
| `valet` | `enabled`, `endpoint` | `api_key` |
| `mastodon` | `enabled`, `instance_url`, `client_id` | `client_secret`, `access_token` |
| `opengist` | `enabled`, `instance_url` | `api_token` |
| `umami` | `enabled`, `script_url`, `website_id` | — |
| `mail` | `enabled`, `api_url`, `from_email`, `from_name` | `api_key` |
| `media` | `max_size_mb`, `allowed_mime_types`, `thumbnail_widths` | — |

Total: 9 secretos marcados `is_secret = 1` en BD.

## Contratos de la API

Todas bajo `/api/admin` (montaje en `src/web.rs`, rutas en `admin_routes()`).

### `GET /api/admin/settings`

200 con `{"categories": { "<categoria>": [SettingValue, …], … }}` construido
desde el `RuntimeConfig` en memoria (no consulta BD por request) iterando la
allowlist; por eso claves sin fila muestran su default. `SettingValue`:
`{ key, value?, is_secret, category, description?, has_value?, masked? }`
(`?` = omitido si `None`).

No secreto — valor en claro:

```json
{ "key": "general.site_title", "value": "Mi sitio", "is_secret": false, "category": "general" }
```

Secreto con valor — nunca el real, solo máscara:

```json
{ "key": "matrix.access_token", "is_secret": true, "category": "matrix", "has_value": true, "masked": "••••••••••••" }
```

Secreto sin valor en BD:

```json
{ "key": "mail.api_key", "is_secret": true, "category": "mail", "has_value": false }
```

(`masked` se omite; `value` nunca se emite para secretos.)

### `PUT /api/admin/settings`

Request: objeto plano clave→valor (strings; numéricos/booleanos como texto).

```json
{ "general.site_title": "Mi sitio", "general.posts_per_page": "20", "mail.api_key": "••••••••••••" }
```

- 200 → `{"ok": true}` (recarga ya aplicada, sin reiniciar).
- 400 → clave desconocida o valor inválido sobre su validador:
  `{"ok": false, "error": "Clave de setting desconocida: '…'"}` /
  `{"ok": false, "error": "Valor inválido para '…': …"}`. Nada se persiste.
- 500 → error de persistencia: `{"ok": false, "error": "Error persistiendo settings: …"}`.
- Secreto con valor `== MASKED_SECRET` → se salta (conserva el previo, ver abajo).
- `general.log_level` se acepta pero su recarga en caliente es TODO (solo `info!`).

### `POST /api/admin/settings/test/{matrix|valet|mastodon|opengist|umami|mail}`

Verifica credenciales del body **sin persistir nada** (200 siempre, cuerpo
`{"ok": bool, "error"?: string}`). Los seis endpoints hacen una **llamada real
con timeout (~10 s)** vía `reqwest`; `ok:true` solo si la verificación responde
2xx, si no `ok:false` con el status o el motivo del error de red/timeout.
Formato inválido (validación previa, sin tocar la red) →
`{"ok": false, "error": "Credenciales <X> inválidas o incompletas"}`.

| Endpoint | Campos del body | Verificación real |
|---|---|---|
| `…/test/matrix` | `homeserver`, `room_id`, `access_token` | `POST {homeserver}/_matrix/client/v3/rooms/{room_id}/send/m.room.message` (bearer; `room_id` percent-encoded) |
| `…/test/valet` | `endpoint`, `api_key` | `POST {endpoint}` (bearer) |
| `…/test/mastodon` | `instance_url`, `client_id`, `client_secret`, `access_token` | `GET {instance_url}/api/v1/accounts/verify_credentials` (bearer) |
| `…/test/opengist` | `instance_url`, `api_token` | `GET {instance_url}/api/v1/gists` (bearer) |
| `…/test/umami` | `script_url`, `website_id` | `GET {script_url}` (alcanzabilidad) |
| `…/test/mail` | `api_url`, `api_key` | `GET {api_url}/api/whoami` (bearer) contra **apimail** |

Campos secretos (`access_token`, `api_key`, `client_secret`, `api_token`): si
llegan con la máscara exacta (`MASKED_SECRET`), el backend usa el valor
persistido en la BD (`resolve_secret`) en lugar de la máscara.

## Manejo de secretos y máscara

- `MASKED_SECRET = "••••••••••••"` (12 bullets U+2022) en `src/config/settings.rs`.
  Comparación por **igualdad exacta** (`is_masked_value_exact`): cualquier otra
  cadena de bullets es un valor real, no una petición de «no tocar».
- GET: `SettingValue::for_response` — con valor: `{"has_value":true,"masked":MASKED_SECRET}`;
  sin valor: `{"has_value":false}` (sin `masked`); jamás emite `value`.
- PUT/`set_many`: secreto `== MASKED_SECRET` → se omite del upsert (en `PUT`
  se filtra antes de la transacción y de nuevo dentro de `set_many`, defensa en
  profundidad). Guardar el formulario sin tocar el campo enmascarado conserva
  el secreto previo en BD.
- `Debug` manual en `RuntimeConfig`/`SettingValue`: secretos como `<REDACTED>`
  para no filtrarlos a logs/traces.

## Validación / allowlist (PUT)

En orden, fail-fast antes de abrir transacción: (1) clave en
`all_settings_meta()` o 400; (2) validador por clave si lo hay o 400;
(3) salto de máscara. Validadores: `log_level ∈ {trace,debug,info,warn,error}`,
`u32` (`posts_per_page`), `bool`
(`true`/`false`), URL parseable (`*.site_url`, `auth.oidc_*` URL,
`matrix.homeserver`, `valet.endpoint`, `mastodon/opengist.instance_url`,
`umami.script_url`, `mail.api_url`), email simple con `@` no extremos
(`auth.admin_email`, `mail.from_email`). Sin validador → texto libre (incluye vacío).

## Variables / config

- **Arranque (no dinámica):** solo `SKRIBO_HOST`, `SKRIBO_PORT`, `SKRIBO_DB_PATH`,
  `SKRIBO_MEDIA_DIR`, `SKRIBO_LOG_LEVEL`, `SKRIBO_LOG_FORMAT`, `SKRIBO_TRUST_PROXY`
  vía `AppConfig` (`src/config.rs`). Ningún flag/env/fichero nuevo para el resto.
- **Dinámica:** tabla `settings` (`key TEXT PK`, `value TEXT NOT NULL DEFAULT ''`,
  `is_secret INTEGER 0|1`, `category TEXT`, `updated_at`, `description`).
  Defaults en los `Default` de cada struct de categoría en `settings.rs`.

## Verificación

```bash
cargo test            # incluye tests/api_settings_*.rs y unitarios de settings.rs
cargo clippy -- -D warnings
cargo fmt --check
```

## Follow-ups

- **Grupo 2 (setup-wizard):** implementado (ver `docs/setup-wizard.md`); incluye
  `skribo reset-auth`, que borra `auth.setup_completed` y `session_secret` y surte
  efecto **en caliente** (rutas protegidas leen estado vivo de BD; fail-closed; sin
  reiniciar).
- **Grupo 3 (oidc-auth, tarea 3.7):** proteger `/api/admin/*` — hoy abierto.
- **Envío real de correo** vía `POST {mail.api_url}/api/messages` (apimail): hoy
  `mail.*` solo se configura y el botón «Probar» verifica auth con `/api/whoami`.
- **Recarga de `log_level`** en caliente vía `tracing_subscriber::reload::Handle`
  (hoy solo se loguea; TODO en `reload_log_level_if_changed`).
