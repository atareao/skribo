# Admin API + UI para Series/Episodios

Este feature implementa el panel de administración (SPA) y la API REST correspondiente para gestionar el nuevo modelo de contenido (Series, Episodios, Páginas, Comentarios, Redirects y Settings) en Skribo. La implementación se basa en el refactor WordPress $\rightarrow$ Series/Episodios (slice T7–T9), cubriendo la funcionalidad administrativa completa.

## 1. Qué es
El panel admin es una Single Page Application (SPA) construida con **React 19** y **Ant Design v6**. La API es un conjunto de endpoints REST en Rust (`src/api/*.rs`). El binario Rust incrusta el frontend (`admin-ui/dist`) mediante `rust-embed`, permitiendo que todo corra desde un único binario. La reactividad y la gestión de estado se manejan con **React Query v5**.

## 2. Ficheros implicados
**Backend (API):**
- `src/api/series.rs`: CRUD, reorder, slug validation.
- `src/api/episodes.rs`: CRUD, publish, reorder, validación de meta por tipo de serie.
- `src/api/pages.rs`: CRUD de páginas estáticas.
- `src/api/comments.rs`: CRUD, aprobación, respuesta, paginación.
- `src/api/redirects.rs`: CRUD de redirecciones, paginación en memoria.
- `src/api.rs`: Enrutamiento principal y lógica de configuración (`settings`).
**Frontend (UI):**
- `admin-ui/src/`: Contiene la estructura completa (api, hooks, pages, components, router).

## 3. Cómo funciona
**Endpoints Admin:** CRUD para Series, Episodes, Pages, Comments, Redirects y Settings (vía `src/api/admin/settings`).
**Autenticación:** Protegido por OIDC usando **Pocket ID** (`auth.oidc_issuer`), con cookie firmada `skribo_session`. El setup inicial se realiza vía `/admin/setup` (estricto, sin campos desconocidos).
**Contrato de Secretos:** Los secretos (`is_secret=1`) nunca se devuelven en claro; la API responde `{"has_value":true,"masked":"•••"}`. Los PUTs de settings solo aceptan claves presentes.
**UI Responsive:** Utiliza un layout Mobile-First: **Drawer** en pantallas < 768px y **Sider** en escritorio (hook `useIsMobile`).
**Paginas:** Comments usa paginación estándar (`page/per_page`); Redirects usa paginación en memoria (limit/offset) sin soporte nativo de SQL.

## 4. Variables/Config
Solo las variables de entorno de arranque (`SKRIBO_*`) son necesarias para el despliegue. El resto de la configuración (ej. `general.site_title`, `auth.oidc_issuer`) reside en la tabla `settings` de la BD y se recarga en caliente (`ArcSwap<RuntimeConfig>`).

## 5. Cómo habilitar/desplegar
**Orden de Release OBLIGATORIO:**
1. **Frontend Build:** `cd admin-ui && npm ci && npm run build` (genera `admin-ui/dist`).
2. **Backend Build:** `cargo build --release` (rust-embed incrusta `admin-ui/dist`).
**Desarrollo Local:** `cargo run -- serve` (backend) + `cd admin-ui && npm run dev` (frontend).

## 6. Decisiones Clave
- **Editores:** Uso de tabs por secciones en editores (Series/Episodes/Pages).
- **Secretos:** Nunca expuestos en claro.
- **Paginación:** Comments usa `page/per_page`; Redirects usa paginación en memoria.
- **Redirects:** `RedirectPatternBuilder` utiliza 4 tokens reales para la coincidencia de patrones.
- **Episodios:** Al actualizar, el PUT respeta `published_at`, `scheduled_at` y `series_id` del payload (issue #89); ver docs/episode-edit-semantics.md.

## 7. Deudas y Follow-ups (IMPORTANTE)
- **PUT Episodio:** Resuelta por issue #89 (feature/episode-edit-semantics): ahora respeta `published_at`/`scheduled_at`/`series_id` del payload, con máquina de estados y 4xx. Ver docs/episode-edit-semantics.md.
- **Despublicar:** Resuelta por issue #89: PUT status=draft preserva las fechas; `scheduled` exige fecha efectiva (400 si falta). Ver docs/episode-edit-semantics.md.
- **RedirectEntry:** No expone `hits`; paginación SQL de redirects resuelta en memoria.
- **Validación Redirects:** `from_path` relajada en redirects con pattern (deliberado: es plantilla).
- **Flakiness Tests:** Flakiness de tests Media/Posts/Redirects/SettingsForm/PostEditor bajo carga paralela (pasan en aislado); warning de chunk >500 kB en build.
- **Deudas fuera de alcance:** Firma HTTP ActivityPub inbox, Mastodon AP directo, fallback rate-limit "0.0.0.0", retired de tablas legacy, CI, token `{year}` en redirects.