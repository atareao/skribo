# Plantillas por serie y por tipo: cascada de plantilla de episodio

Plantilla de landing por serie (`series.template`), plantilla por defecto de episodios por serie (`series.episode_template`) y defaults por tipo de serie (`post.html`, `podcast.html`, `show.html`), con cascada de resolución en el render de episodios. Issue #116 · Plan `plans/PLAN-038.md` · Change OpenSpec `series-template-cascade`.

## Qué es

Antes de esta feature, todos los episodios se renderizaban con la misma plantilla (`episode.html`, o un override puntual por episodio en `episodes.template_name`). Ahora:

- **`series.template`** — plantilla de la *landing* de la serie. Default `'series.html'`.
- **`series.episode_template`** — plantilla *por defecto* para los episodios de esa serie. Nullable: `NULL` = automático.
- **Defaults por tipo de serie** — cada tipo de serie tiene su propia plantilla embebida: `post` → `post.html`, `podcast` → `podcast.html`, `show` → `show.html`. Son copias derivadas de `episode.html`, personalizables como cualquier plantilla (override en BD o ad-hoc).

Un episodio puede fijar su propia plantilla (`episodes.template`), que tiene prioridad sobre la serie y sobre el tipo.

## Cascada de render de episodio

`render_episode_detail` resuelve la plantilla así:

1. **`episode.template`** si no es vacío (nivel 1, override del episodio).
2. Si no, **`series.episode_template`** (nivel 2, default de la serie).
3. Si no, el **default por `series.type`** (nivel 3): `post` → `post.html`, `podcast` → `podcast.html`, `show` → `show.html`.

**Episodio sin serie** (`series_id IS NULL`, p. ej. una página publicada como episodio): se renderiza con `episode.html` **sin evaluar la cascada**.

**Fallback de render** si la plantilla pedida falla o desaparece (p. ej. una ad-hoc borrada mientras se usaba):

1. Caer al **default del tipo** (`post.html` / `podcast.html` / `show.html`) con `warn!`.
2. Si ese tampoco está disponible, caer a **`episode.html`** con `warn!`.

Un override corrupto o inexistente nunca rompe el sitio: siempre hay un fallback final.

## Landing de serie

`render_series_landing` usa **`series.template`** (default `'series.html'`). Si la plantilla pedida falla o no existe, hace fallback a `series.html` con `warn!`. No hay cascada por tipo en la landing: cada serie tiene una única plantilla de landing.

## Plantillas embebidas

Son **12** en total: `404`, `base`, `contact`, `detail`, `episode`, `home`, `page`, `podcast`, `post`, `search`, `series`, `show`.

- `post.html`, `podcast.html` y `show.html` son **copias derivadas de `episode.html`**, adaptadas al tipo de serie.
- `episode.html` queda **solo como fallback interno de render** y **NO es seleccionable** en ningún campo (ni `episodes.template` ni `series.episode_template`).
- `detail.html` sigue siendo seleccionable (herencia de la feature de plantilla por post).

## Seleccionables por campo

| Campo | Seleccionable | Automático |
|---|---|---|
| `series.template` | `series.html` + ad-hoc existentes | — (default `'series.html'`) |
| `series.episode_template` | `{post.html, podcast.html, show.html, detail.html}` + ad-hoc | `NULL` / vacío |
| `episode.template` | `{post.html, podcast.html, show.html, detail.html}` + ad-hoc | `NULL` / vacío |

Las plantillas ad-hoc (creadas en `/admin/templates/new`) son seleccionables en ambos campos de episodio; al borrarlas dejan de serlo y los contenidos que las usaban vuelven a la cascada con `warn!`.

`GET /api/admin/templates` expone dos flags independientes por plantilla:

- **`selectable`** — seleccionable como plantilla de *episodio* (`episodes.template` y `series.episode_template`).
- **`selectable_series`** — seleccionable como plantilla de *landing* (`series.template`).

## API admin (breaking)

- **`Series`** expone `template: string` (nunca nulo, default `'series.html'`) y `episode_template: string | null`.
- **`Episode`** serializa `template: string | null`. Antes se llamaba `template_name: string`; el rename es breaking para clientes JSON.

Semántica de payloads (`PUT`/`POST`):

| Payload | Efecto |
|---|---|
| Campo **ausente** en `PUT` | Conserva el valor actual |
| `null` o `""` en `episode_template` | → `NULL` (automático) |
| `null` o `""` en `series.template` | → `'series.html'` (default) |
| `null` o `""` en `episode.template` | → `NULL` (automático) |
| Valor **no seleccionable** | `400` (`AppError::Validation`), sin persistir |

`episode.html` como valor explícito se **rechaza explícitamente** con 400: no es seleccionable en ningún campo. Para distinguir «campo ausente» de «`null` explícito» los payloads usan `Option<Option<String>>` con un deserializador que envuelve el valor (`deserialize_double_option`), porque serde colapsa ambos casos en `None` de otro modo.

## Migración

`migrations/20261226000000_template_cascade.{up,down}.sql`:

**UP:**

1. `ALTER TABLE series ADD COLUMN template TEXT NOT NULL DEFAULT 'series.html'`.
2. `ALTER TABLE series ADD COLUMN episode_template TEXT` (nullable).
3. Reconstrucción de `episodes` (SQLite no permite quitar `NOT NULL`/`DEFAULT` con `ALTER`): nueva tabla con `template TEXT` **nullable y sin default**, poblada desde `template_name` convirtiendo `'episode.html'` y `''` → `NULL` y conservando el resto de overrides.
4. Recreación de los índices perdidos con el `DROP`: `idx_episodes_series_status_pub` y `idx_episodes_season`.
5. Recreación de los triggers FTS perdidos: `episodes_fts_insert`, `episodes_fts_delete`, `episodes_fts_update`, más resincronización de `episodes_fts` con los datos existentes.

**DOWN:** reversible — reconstruye `episodes` con `template_name TEXT NOT NULL DEFAULT 'episode.html'` (`COALESCE(template, 'episode.html')`, conservando overrides) y elimina las columnas `template` y `episode_template` de `series`.

**Datos reales migrados:** los 3.156 episodios de la BD real pasaban a `NULL` (todos tenían `'episode.html'`), por lo que pasan a resolverse por la cascada según el tipo de su serie.

## Ficheros implicados

- **Migración:** `migrations/20261226000000_template_cascade.up.sql`, `.down.sql`.
- **Backend — plantillas:** `src/public/templates.rs` (`SELECTABLE_DETAIL_TEMPLATES`, `SELECTABLE_SERIES_TEMPLATES`, `is_selectable_template`, `is_selectable_series_template`, `TemplateStore::is_selectable` / `is_selectable_series`); `src/content/templates.rs` (`TemplateSummary` / `TemplateDetail` con `selectable_series`).
- **Backend — modelos/repos:** `src/models/{episode,series}.rs`; `src/content/{episode_repo,series_repo}.rs`.
- **Backend — API:** `src/api/{episodes,series,templates}.rs`.
- **Backend — render:** `src/public/handlers.rs` (`render_episode_detail`, `render_series_landing`).
- **Plantillas embebidas:** `templates/{post,podcast,show}.html`.
- **Admin UI:** `admin-ui/src/types/{content,templates}.ts`, `admin-ui/src/api/{episodes,series,templates}.ts`, `admin-ui/src/pages/{EpisodeEditor,SeriesDetail,SeriesList}.tsx`, `admin-ui/src/components/post-editor/TemplateSection.tsx`.
- **Tests admin UI:** `EpisodeEditor.test.tsx`, `SeriesDetail.test.tsx`, `SeriesList.test.tsx`, `TemplatesList.test.tsx`, `test/templatesMock.ts`.

## Tests

- `tests/migration_template_cascade.rs` — rename de columna, conversión a `NULL`, conservación de overrides, conteos/ids/idénticos pre/post, índices y triggers FTS, reversibilidad del down.
- `tests/public_template_cascade.rs` — los tres niveles de la cascada, fallbacks con `warn!`, episodio sin serie.
- `tests/admin_template_fields.rs` — roundtrip y validación de `template` / `episode_template` en series y episodios vía API admin.
- `tests/api_templates_test.rs` — flags `selectable` / `selectable_series` en listado y detalle.
- Unit tests en `src/public/templates.rs` — `is_selectable_template` y `is_selectable_series_template` sobre el subconjunto embebido.

## Decisiones

- **Rename `template_name` → `template` nullable:** el nombre antiguo sugería un valor siempre presente; con la cascada, «sin plantilla» es el estado normal y debe expresarse como `NULL`, no como el string `'episode.html'`.
- **Defaults por tipo como copias de `episode.html`:** cada tipo puede divergir sin tocar las demás; son plantillas normales (editables por override o ad-hoc), no código.
- **`episode.html` solo fallback:** mantenerla seleccionable obligaría a los usuarios a elegir explícitamente la plantilla genérica, que es justo lo que la cascada evita. Se conserva como red de seguridad final.
- **Separación `selectable` vs `selectable_series`:** un mismo listado de plantillas alimenta dos campos con criterios distintos; exponer ambos flags en la API evita hardcodear nombres en el admin UI y mantiene la fuente de verdad en el backend.
- **`pages.template` sin cambios:** las páginas no son episodios ni series; su plantilla queda fuera del alcance de esta cascada.

## Verificación realizada

- `cargo test --all-features`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Admin UI: `vitest` (2 fallos **preexistentes** en `SettingsForm.test.tsx` en `development`, ajenos a esta feature), `eslint`, `tsc --noEmit`, `npm run build`.
- Migración aplicada sobre una **copia real** de la BD; import WXR idempotente (re-ejecutar no duplica ni rompe).
- Comprobación manual con `curl` en local: landing y episodio con default por tipo, overrides por episodio y por serie, y fallback tras borrar una ad-hoc en uso.

## Notas / follow-ups

- **`/podcast/` sigue dando 404 en esta rama** hasta mergear el PR #118 (issue #115, slug reservado). La landing de podcast depende de ese arreglo.
- `episode.html` **no es seleccionable**: no aparece en ningún selector del admin UI.
- Las plantillas por tipo (`post.html`, `podcast.html`, `show.html`) son **idénticas a `episode.html`** en esta versión; su valor está en poder personalizarse individualmente por override o ad-hoc sin afectar a los demás tipos.
- Issues abiertos relacionados: **#117** (arreglos del admin de series/episodios) y **#120** (vista de episodios de una serie paginada en backend).

## Related

- [`docs/template-editor.md`](template-editor.md) — edición de plantillas públicas, overrides en BD y plantillas ad-hoc.
- [`docs/post-template.md`](post-template.md) — plantilla por post (`detail.html` seleccionable), origen del campo `selectable`.
- [`docs/public-ssr.md`](public-ssr.md) — render SSR público y resolución de plantillas.