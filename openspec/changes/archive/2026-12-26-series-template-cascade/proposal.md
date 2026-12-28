# Proposal: series-template-cascade

Issue: #116 — https://github.com/atareao/skribo/issues/116

## Why

Hoy el render público de un episodio está atado a una única plantilla seleccionable (`episode.html`, con `detail.html` como override puntual): `episodes.template_name` es `NOT NULL DEFAULT 'episode.html'` y la allowlist `SELECTABLE_DETAIL_TEMPLATES` solo admite `detail.html`. El resultado es que todas las series —blog, podcast y show— renderizan sus episodios idénticamente, y la landing de una serie siempre usa `series.html` sin posibilidad de elección.

Con 7 tipos de contenido conviviendo en la tabla `posts`, el modelo de series ya discrimina por `series.type` (`post` | `podcast` | `show`) y cada tipo tiene una maquetación natural distinta (artículo, episodio de podcast con audio, programa con vídeo). Forzar una sola plantilla de detalle impide que el SSR público refleje ese modelo sin duplicar series ni crear plantillas ad-hoc por mano.

Además el nombre `template_name` en JSON del admin es ambiguo: la API responde un `String` obligatorio cuando el concepto correcto es «plantilla opcional, NULL = automático». Renombrar a `template: Option<String>` alinea el contrato con `pages.template` y permite que «auto» sea representable.

## What Changes

- **Schema**: `series.template TEXT NOT NULL DEFAULT 'series.html'` (landing de serie) y `series.episode_template TEXT` nullable (plantilla por defecto de los episodios de esa serie; NULL = automático). `episodes.template_name` se renombra a `episodes.template TEXT` nullable sin default (NULL = automático), lo que exige reconstruir la tabla en SQLite.
- **Migración** `20261226000000_template_cascade`: crea las dos columnas nuevas en `series`, reconstruye `episodes` copiando `template_name` → `template`, convierte los valores `'episode.html'` existentes a NULL (los 3.156 episodios de la BD real) conservando overrides como `'detail.html'`, y recrea índices (`idx_episodes_series_status_pub`, `idx_episodes_season`) y triggers FTS (`episodes_fts_insert/delete/update`). Down migration revierte todo.
- **Cascada en render público** (`render_episode_detail`): 1) `episode.template`; 2) `series.episode_template`; 3) default por `series.type` (`post.html` | `podcast.html` | `show.html`). Si la plantilla pedida no existe o falla el render: default del tipo → `episode.html`. Episodio sin serie (`series_id` NULL): `episode.html`.
- **Landing de serie** (`render_series_landing`): usa `series.template`; si falla, fallback a `series.html`.
- **Plantillas embebidas nuevas**: `templates/post.html`, `templates/podcast.html`, `templates/show.html`, derivadas de `templates/episode.html` actual. `episode.html` se conserva como único fallback de render pero deja de ser seleccionable; `detail.html` sigue siéndolo.
- **Seleccionables por campo**: `series.template` ∈ {`series.html`} ∪ ad-hoc existentes; `series.episode_template` y `episode.template` ∈ {`post.html`, `podcast.html`, `show.html`, `detail.html`} ∪ ad-hoc, o NULL. El resto de embebidas (`base`, `home`, `search`, `series`, `page`, `contact`, `404`) no son seleccionables para episodio.
- **API admin**: `Series` pasa a exponer `template: String` y `episode_template: Option<String>`, aceptándolos en create/update con validación (`AppError::Validation`). `Episode` serializa `template: Option<String>` (antes `template_name: String`) y el payload de create/update acepta null/"" → NULL; en update, si el campo falta conserva el valor actual. `GET /api/admin/templates` añade `selectable_series: bool` junto al `selectable` existente (que pasa a significar «seleccionable como plantilla de episodio»).
- **Admin UI** (fase aparte, frontend-dev): selects acotados en editor de episodio (`TemplateSection`) y editor/lista/detalle de serie; tipos en `admin-ui/src/types/` y `admin-ui/src/api/`.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `database` — nuevas columnas `series.template`, `series.episode_template` y renombrado/nullability de `episodes.template_name` → `episodes.template`; migración con reconstrucción de tabla, conservación de índices y triggers FTS.
- `public_handlers` — cascada de plantilla al renderizar un episodio (nivel por nivel + fallbacks) y uso de `series.template` en la landing con fallback a `series.html`.
- `templates` — tres plantillas embebidas nuevas (`post.html`, `podcast.html`, `show.html`), conjuntos seleccionables distintos por campo y flag `selectable_series` en la API admin de plantillas.
- `custom-templates` — las plantillas ad-hoc son seleccionables como `episode.template`, `series.episode_template` y `series.template`; al borrarlas, los contenidos vuelven a la cascada.
- `admin_api` — contrato de Series y Episodios: campos de plantilla en respuesta y payload, validación de seleccionabilidad y semántica NULL = automático.

## Impact

**Código afectado (backend)**
- `migrations/20261226000000_template_cascade.{up,down}.sql` (nuevo)
- `src/models/series.rs`, `src/models/episode.rs` (campos de plantilla; `template_name` → `template: Option<String>`)
- `src/content/series_repo.rs`, `src/content/episode_repo.rs` (SELECT/INSERT/UPDATE y bindings)
- `src/public/templates.rs` (`SELECTABLE_DETAIL_TEMPLATES` → conjunto de episodio; helpers por campo)
- `src/content/templates.rs` (`TemplateStore::is_selectable`, nuevo `is_selectable_series`, `TemplateSummary`/`TemplateDetail` con `selectable_series`)
- `src/api/templates.rs` (flag nuevo en lista/detalle)
- `src/api/series.rs` (`NewSeriesPayload`/update: `template`, `episode_template` + validación)
- `src/api/episodes.rs` (payload `template: Option<String>`, validación, respuesta)
- `src/public/handlers.rs` (`render_episode_detail`, `render_series_landing`)
- `templates/{post,podcast,show}.html` (nuevas embebidas)

**Código afectado (frontend, fase aparte)**
- `admin-ui/src/types/`, `admin-ui/src/api/`, editor de episodio y editor/lista/detalle de serie.

**Contratos rotos**
- JSON de `Episode`: `template_name: String` → `template: Option<String>`. El admin debe actualizarse en el mismo release (mismo binario, `rust-embed`).

**Sin cambios previstos**
- Import WXR: no asigna plantilla; tras la migración los episodios importados quedan con `template` NULL (automático). Solo bindings si los hubiera.
- `pages.template`, rutas públicas, SEO/JSON-LD, sitemap/feeds, MCP.

**Riesgos** ver `design.md` (sección Consecuencias y riesgos).