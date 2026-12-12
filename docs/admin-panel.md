# Panel de administración (`/admin`)

## Qué es

SPA de administración de Skribo (React 19 + Ant Design v6 + react-router-dom v7),
incrustada en el binario Rust vía `rust-embed` (`admin-ui/dist`). Sustituye al panel
WordPress. Protegida por Pocket ID (OIDC PKCE) mediante la cookie firmada `skribo_session`.

Capabilities de la Fase 4 (`openspec/changes/admin-panel/`):

- **admin-shell** — enrutado, layout responsivo (Drawer < 768px / Sider ≥ md), guard de
  sesión y cliente API tipado con propagación de 401/403.
- **admin-posts** — listado, editor y metadatos 1:1.
- **admin-settings** — formulario de configuración con secretos enmascarados y pruebas
  de integración.

## Ficheros implicados

Frontend (`admin-ui/src/`):

- `api/client.ts` — `apiGet`/`apiSend`/`apiRequest` + `setUnauthorizedHandler` (propaga
  401/403 al logout). Acepta `init` (incl. `AbortSignal`).
- `components/AdminLayout.tsx` — shell (Drawer/Sider, menú, logout, `Outlet`).
- `components/FormField.tsx` — campo de formulario compartido (etiqueta + tooltip de ayuda opcional + control) con espaciado por tokens del tema.
- `pages/Posts.tsx` — listado: filtros `post_type`/`status`, búsqueda, paginación.
- `pages/PostEditor.tsx` (+ `PostNew.tsx`, `PostEdit.tsx`) — editor crear/editar:
  layout dos columnas (contenido + sidebar de ajustes) en escritorio y pestañas
  «Escribir / Ajustes» en <768px (`Grid.useBreakpoint`, default escritorio sin flicker).
  Toolbar Markdown (H1/H2/H3, negrita, cursiva, enlace, lista, cita, código, imagen)
  sobre la selección, atajos `Ctrl/Cmd+B|I|K`, vistas Editar/Previa/Dividido, barra
  sticky (guardar, indicador de cambios sin guardar, recuento de palabras) y
  autoguardado local (`skribo-post-draft:<id|new>`, restauración/descartar, limpieza
  tras guardar, aviso al salir con cambios). Metadatos 1:1 y términos en el sidebar.
- `components/MarkdownToolbar.tsx` + `utils/markdownFormat.ts` — toolbar y formato.
- `hooks/useDraftAutosave.ts` — borrador local en `localStorage` (try/catch).
- `pages/Settings.tsx` — formulario con **pestañas verticales** por categoría (orden alfabético), etiquetas amigables + tooltips, secretos enmascarados y botones «Probar».
- `settings/catalog.ts` — catálogo frontend de categorías y campos (etiqueta amigable + tooltip), con fallback a la clave.
- `pages/Media.tsx` — biblioteca de medios: subida drag & drop, rejilla, editar alt/caption, borrar, copiar URL.
- `components/MediaPicker.tsx` — selector de medios (modal) reutilizado por el editor.
- `types/content.ts` — tipos de dominio (`Post`, `NewPost`, `SettingValue`, etc.).

Backend (`src/`):

- `api.rs` — `admin_routes()` (montaje de `/api/admin/*`), `get_settings`/`put_settings`,
  handlers `test_*`.
- `api/posts.rs` — CRUD admin de posts + búsqueda.
- `api/media.rs` — subida (`POST /api/admin/media`) y CRUD admin de media.
- `media.rs` — almacenamiento, miniaturas, dedup y servido de ficheros (ver `docs/media.md`).
- `content/models.rs` — `Post`, `NewPost`, `PodcastMeta`, `SoftwareMeta`, `AdminPostResponse`.
- `content/db.rs` — persistencia (read_pool/write_pool), metadatos 1:1, sync de términos.
- `config/settings.rs` — `SettingValue`, `MASKED_SECRET`, validadores.

## Cómo funciona

### Enrutado y sesión
Rutas: `/admin`, `/admin/posts[/new|/:id]`, `/admin/settings`, `/admin/media`; `/admin/setup` fuera del shell.
`AdminLayout` actúa de guard: sin sesión redirige al login OIDC. El cliente API centraliza
el manejo de 401/403 (logout automático) y errores.

### Tema y apariencia
- **Marca verde/teal** centralizada en `theme/tokens.ts` (`BRAND_COLOR = #0d9488`) y aplicada vía
  `ConfigProvider theme` de antd (tokens globales + `components`), con `theme.darkAlgorithm` para
  el modo oscuro.
- **Modo oscuro por defecto**: el modo inicial es la preferencia guardada en `localStorage`
  (clave `skribo-admin-theme`) si es válida; si no hay preferencia o es inválida, se usa
  **oscuro**. El conmutador del header alterna claro/oscuro y persiste la elección.
- **Shell con identidad**: header con `<Brand/>` (wordmark «Skribo» + icono) y conmutador de tema;
  menú con iconos y sección activa según la ruta; dropdown de usuario (email + cerrar sesión);
  breadcrumbs; footer.
- `PageHeader` común (título + acciones) en las páginas, con estados de vacío/carga consistentes y
  **espaciados por token** (`theme.useToken()`: `marginLG`/`marginSM`/`margin`/`marginXXS`/`marginXS`);
  sin `rem` *hardcoded* (issue #53).
- **Espaciado de campos**: `components/FormField.tsx` centraliza etiqueta + control con separación etiqueta↔control y entre campos tomadas de `theme.useToken()`. `Settings`, el editor y `Media` lo usan; sin colores ni márgenes *hardcodeados*, y el icono de ayuda (accesible por teclado) va **fuera** del `<label>` para no activar el control al clic.
- **Padding de página y ritmo**: las páginas se apoyan en el padding del `Content` del shell
  (`AdminLayout`, `1.5rem`) y **no** añaden padding de página propio. La vista de lista de posts
  (`Posts.tsx`) migró sus separaciones internas (cabecera, filtros, alertas y paginación) a tokens
  del tema (`theme.useToken()`), como `Media`/`Settings`/`Dashboard`; sin valores sueltos por página
  (issue #51).
- **Accesibilidad/responsive**: `aria` (menú, breadcrumb, conmutador con `aria-label` dinámico),
  contraste ligado a tokens de tema, Drawer < 768px / Sider ≥ md.

### Posts
- **Listado**: `GET /api/admin/posts?post_type&status&limit&offset` → `{items,total,limit,offset}`.
  Con búsqueda usa `GET /api/admin/search?q&post_type&status&limit&offset` (filtros validados
  en backend; inválidos → 400). Los filtros se combinan vía `URLSearchParams`; la búsqueda
  va con debounce; fetch con `AbortController` y guarda de cancelación.
- **Editor**: crea con `POST /api/admin/posts` (201) y edita con `PUT /api/admin/posts/{id}`.
  El `content_html` lo precompila el backend al guardar (comrak + syntect + ammonia); el
  editor solo envía `content_md`. Errores: 409 → error de campo `slug`, 400 → alerta con el
  mensaje del backend, 404 → «Post no encontrado» con vuelta al listado.
- **Espaciado de la vista**: la lista no impone padding propio (lo da el shell); cabecera,
  buscador, filtros, alertas y paginación usan márgenes/gaps por token (`marginLG`/`margin`/
  `marginXS`). Cubierto por un test que renderiza bajo `ConfigProvider` con tokens sobrescritos
  y por tanto falla ante píxeles *hardcodeados*.
- **Metadatos 1:1**: `GET /api/admin/posts/{id}` devuelve `AdminPostResponse`
  (`#[serde(flatten)] Post` + `podcast`/`software`/`term_slugs`). El editor muestra la sección
  condicionada por `post_type` (podcast/software) y pre-rellena en edición. Al actualizar,
  `term_slugs` se **sincroniza** (se eliminan los ausentes); slugs inexistentes se ignoran.

### Settings
- `GET /api/admin/settings` → `{categories: {"<cat>": [SettingValue]}}`. `SettingValue`:
  `{key, value?, is_secret, category, description?, has_value?, masked?}`.
- **Organización**: pestañas **verticales** (`Tabs`) por categoría, ordenadas alfabéticamente por su nombre legible; por debajo de 768px pasan a horizontales desplazables. Dentro de cada categoría los campos se ordenan por su etiqueta amigable, que se muestra en lugar de la clave técnica (con **fallback** a la clave). Cada campo lleva un icono de ayuda con **tooltip** explicativo cuando está catalogado.
- **Secretos**: nunca se devuelve ni se muestra el valor real. Con valor → `{has_value:true,
  masked:"••••••••••••"}`; sin valor → `{has_value:false}`. Al guardar (`PUT`), un secreto
  no tocado se envía con la máscara literal y el backend lo ignora (conserva el valor previo);
  un secreto modificado envía el valor nuevo. Tras guardar OK, el estado `has_value` local se
  resincroniza.
- **Probar integraciones**: `POST /api/admin/settings/test/{matrix|valet|mastodon|opengist|
  umami|mail}` con los valores actuales del formulario. El backend hace una **verificación
  real con timeout (~10 s)** y la UI muestra el resultado (`ok:true` / `error`). El correo se
  envía vía la API de **apimail** (`mail.api_url` + `mail.api_key`); «Probar» verifica la auth
  con `GET {api_url}/api/whoami`.

### Media
- **Biblioteca** (`/admin/media`): `GET /api/admin/media?limit&offset` → `{items,total,limit,offset}`.
  Subida con `POST /api/admin/media` (multipart `file` + `alt_text`/`caption`), edición de
  `alt_text`/`caption` con `PATCH`, borrado con `DELETE`, copiar URL del original. Ver
  `docs/media.md` para el detalle (almacenamiento, miniaturas, dedup, servido `/media/*`).
- **Editor**: botón «Insertar imagen» (usa `MediaPicker`; añade `![alt](/media/…)` en la posición
  del cursor) y selector de **imagen destacada** (`featured_media_id`).

## Variables / configuración

No hay ficheros de configuración: solo las env de arranque `SKRIBO_*` (`HOST`, `PORT`,
`DB_PATH`, `MEDIA_DIR`, `LOG_LEVEL`, `LOG_FORMAT`, `TRUST_PROXY`). El resto de la config vive
en la tabla `settings` y se recarga en caliente vía `ArcSwap<RuntimeConfig>`.

Categorías de settings: `general`, `auth`, `mcp`, `matrix`, `valet`, `mastodon`, `opengist`,
`umami`, `mail`, `media`.

## Cómo habilitar / desplegar

**El panel se incrusta en el binario**: construir `admin-ui` ANTES del build Rust.

```bash
cd admin-ui && npm ci && npm run build   # genera admin-ui/dist
cd .. && cargo build --release           # rust-embed incrusta dist
```

Sin el `dist`, el binario sirve el panel vacío. Oráculo de compilación del frontend =
`npm run build` (`tsc -b && vite build`); `npx tsc --noEmit` NO valida la app.

Setup inicial: con BD vacía, `/admin/setup` (Setup Wizard). `skribo reset-auth` lo reactiva.

## Decisiones

- **react-router-dom v7** para el enrutado (compatible React 19).
- **Cliente API único** con propagación de 401/403 a la sesión.
- **Metadatos 1:1**: se expusieron en la respuesta admin (`AdminPostResponse`) sin alterar la
  serialización pública de `Post`.
- **Sync de términos** en transacción atómica; errores propagados.
- **Contraseñas de post**: el campo se retiró del editor (fuera del alcance del spec); la
  gestión real se difiere.
- **Settings**: secretos enmascarados por contrato de máscara exacta. El `Collapse` por categoría se sustituyó por **`Tabs` verticales** con catálogo frontend de etiquetas/tooltips (fallback a la clave).
- **Tema**: tokens de marca teal en módulo único (`theme/tokens.ts`) + `ConfigProvider theme`; **oscuro por defecto**, con preferencia persistida en `localStorage`.

## Follow-ups (no bloqueantes)

- **Envío real de correo**: hoy `mail.*` solo se configura y el botón «Probar» verifica auth
  (`GET /api/whoami`); el envío vía `POST {mail.api_url}/api/messages` (apimail) queda pendiente.
- **Integraciones reales**: implementadas (`settings-integrations`, issue #17): los seis
  endpoints `/settings/test/*` hacen verificación real con timeout y resuelven secretos
  enmascarados desde la BD (`resolve_secret`).
- **Contraseñas de post**: hash + preservar-en-ausencia en backend (hoy `password_hash` se
  persiste tal cual y el UPDATE lo sobreescribiría). UI ya bloquea `visibility=password`.
- **Heurística numérica** de settings por sufijo (`*.port`, `*_per_page`): preferir metadato de
  tipo desde backend al añadir nuevos numéricos.
- **Búsqueda**: test combinado (tipo+estado) y happy-path HTTP con filtro válido; normalizar el
  eco de `limit`/`offset` en `/api/admin/search` como hace `list_posts`.
- **Editor**: `PostEditor.tsx` (~700 líneas, ~30 `useState`) → extraer `PodcastFields`/
  `SoftwareFields` y/o migrar a Ant `Form`.
- **Listado**: `defaultValue` del input de búsqueda no se resincroniza con la URL en
  back/forward.
- **Rendimiento**: `lazy()` por ruta (chunk único > 500 kB, preexistente).
- **`PageHeader`**: encabezado compartido con rems *hardcoded* (`marginBottom: '1.5rem'` y gaps) →
  alinear a tokens del tema en una pasada de consistencia (afecta a todo el panel; detectado en la
  auditoría de #51).

