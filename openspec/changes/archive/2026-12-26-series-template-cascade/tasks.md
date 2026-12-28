# Tasks: series-template-cascade

Issue #116 — Plantillas por serie y por tipo de serie (cascada episode.template > series.episode_template > {post,podcast,show}.html).

## Fase 1 — SDD (OpenSpec)

- [x] 1.1 Revisar `proposal.md`, `design.md` y los deltas de spec (`database`, `public_handlers`, `templates`, `custom-templates`, `admin_api`).
- [x] 1.2 Ejecutar `openspec validate --strict series-template-cascade` y corregir hasta que valide.
- [x] 1.3 **PARADA**: esperar aprobación explícita del usuario antes de escribir código o tests.

## Fase 2 — RED (tests que fallan)

### 2.1 Migración (`tests/`)

- [x] 2.1.1 Test: tras la migración `episodes.template` existe, es nullable y sin default; `template_name` ya no existe.
- [x] 2.1.2 Test: episodios con `template_name = 'episode.html'` quedan con `template IS NULL`.
- [x] 2.1.3 Test: episodios con `'detail.html'` y con ad-hoc conservan su valor tras la migración.
- [x] 2.1.4 Test: conteo de filas, ids, slugs, numbers, seasons, series_id, status, meta y fechas idénticos pre/post migración.
- [x] 2.1.5 Test: índices `idx_episodes_series_status_pub` e `idx_episodes_season` existen tras la migración.
- [x] 2.1.6 Test: triggers `episodes_fts_insert/delete/update` existen y `episodes_fts` sincroniza al insertar/actualizar/borrar.
- [x] 2.1.7 Test: down migration revierte (NULL → `'episode.html'`, overrides conservados, columnas de `series` eliminadas).
- [x] 2.1.8 Ejecutar `cargo test --all-features` → fallos esperados (RED), tests legacy en GREEN.

### 2.2 Cascada de render (`src/public/handlers.rs` + unit tests)

- [x] 2.2.1 Test: nivel 1 — `episode.template` propio tiene prioridad sobre serie y tipo.
- [x] 2.2.2 Test: nivel 2 — `series.episode_template` se usa cuando el episodio es automático.
- [x] 2.2.3 Test: nivel 3 — default por tipo (`post` → `post.html`, `podcast` → `podcast.html`, `show` → `show.html`).
- [x] 2.2.4 Test: fallback a default del tipo cuando la plantilla pedida no existe (ad-hoc borrada) + `warn!`.
- [x] 2.2.5 Test: fallback final a `episode.html` si el default del tipo tampoco está disponible.
- [x] 2.2.6 Test: episodio sin serie (`series_id IS NULL`) renderiza con `episode.html` sin evaluar la cascada.
- [x] 2.2.7 Ejecutar tests → RED.

### 2.3 Landing de serie

- [x] 2.3.1 Test: `render_series_landing` usa `series.template`.
- [x] 2.3.2 Test: default `'series.html'` cuando la serie no indica plantilla.
- [x] 2.3.3 Test: fallback a `series.html` + `warn!` si la plantilla pedida falla.
- [x] 2.3.4 Ejecutar tests → RED.

### 2.4 Seleccionables por campo (`src/content/templates.rs`, `src/public/templates.rs`)

- [x] 2.4.1 Unit test: constante de embebidas de episodio = `{post.html, podcast.html, show.html, detail.html}` (sin `episode.html`).
- [x] 2.4.2 Unit test: `is_selectable` true para las cuatro + ad-hoc; false para `episode.html`, `home.html`, `series.html`.
- [x] 2.4.3 Unit test: `is_selectable_series` true para `series.html` + ad-hoc; false para `podcast.html`, `episode.html`.
- [x] 2.4.4 Unit test: tras borrar una ad-hoc, deja de ser seleccionable en ambos campos.
- [x] 2.4.5 Ejecutar tests → RED.

### 2.5 API admin (`tests/` integración)

- [x] 2.5.1 Test series: create con `template`/`episode_template` válidos persiste y se refleja en la respuesta.
- [x] 2.5.2 Test series: create sin campos → `series.html` / NULL.
- [x] 2.5.3 Test series: valor no seleccionable en cualquiera de los dos campos → error de validación, sin persistir.
- [x] 2.5.4 Test series: update sin el campo conserva el valor actual; `null`/`""` vacía `episode_template`.
- [x] 2.5.5 Test episodes: create con plantilla válida; `null`/`""` → NULL en BD.
- [x] 2.5.6 Test episodes: `episode.html` como valor explícito → error de validación.
- [x] 2.5.7 Test episodes: ad-hoc borrada → error de validación.
- [x] 2.5.8 Test episodes: update sin `template` conserva el actual.
- [x] 2.5.9 Test episodes: la respuesta serializa `template` (Option) y ya no `template_name`.
- [x] 2.5.10 Test templates API: lista y detalle incluyen `selectable` y `selectable_series` con los valores esperados por plantilla.
- [x] 2.5.11 Ejecutar `cargo test --all-features` → RED.

## Fase 3 — GREEN (backend)

- [x] 3.1 Migración `migrations/20261226000000_template_cascade.up.sql`: añadir `series.template` y `series.episode_template`; reconstruir `episodes` con `template TEXT` nullable sin default copiando `template_name` y convirtiendo `'episode.html'` → NULL; recrear índices y triggers FTS.
- [x] 3.2 Migración `migrations/20261226000000_template_cascade.down.sql`: reversión completa (reconstruir `episodes` con `template_name NOT NULL DEFAULT 'episode.html'`, eliminar columnas de `series`).
- [x] 3.3 Plantillas embebidas `templates/post.html`, `templates/podcast.html`, `templates/show.html` (copias adaptadas de `templates/episode.html`).
- [x] 3.4 `src/public/templates.rs`: actualizar la constante de embebidas de episodio y añadir helper `is_selectable_series`.
- [x] 3.5 `src/content/templates.rs`: `TemplateStore::is_selectable` / `is_selectable_series`; `TemplateSummary`/`TemplateDetail` con `selectable_series`.
- [x] 3.6 `src/api/templates.rs`: exponer `selectable_series` en lista y detalle.
- [x] 3.7 `src/models/series.rs` + `src/content/series_repo.rs`: campos `template`, `episode_template` en SELECT/INSERT/UPDATE y bindings.
- [x] 3.8 `src/api/series.rs`: `NewSeriesPayload`/update con `template` y `episode_template`, validación por campo (`AppError::Validation`), respuesta ampliada.
- [x] 3.9 `src/models/episode.rs` + `src/content/episode_repo.rs`: `template_name: String` → `template: Option<String>`; queries y bindings actualizados (incluidos los del import WXR si los hubiera).
- [x] 3.10 `src/api/episodes.rs`: payload `template: Option<String>` con normalización null/"" → NULL, validación de seleccionabilidad, conservación en update si el campo falta, respuesta con `template`.
- [x] 3.11 `src/public/handlers.rs`: cascada en `render_episode_detail` (nivel por nivel + fallbacks + episodio sin serie) y `series.template` en `render_series_landing` con fallback.
- [x] 3.12 Ejecutar `cargo test --all-features` → GREEN; `cargo check`; `cargo clippy -- -D warnings`; `cargo fmt`.

## Fase 4 — Admin UI (frontend-dev)

- [x] 4.1 Tipos en `admin-ui/src/types/`: `Series.template`, `Series.episode_template`, `Episode.template: string | null` (retirar `template_name`).
- [x] 4.2 Clientes en `admin-ui/src/api/`: payload de series con los dos campos nuevos; episodios con `template`.
- [x] 4.3 Editor de episodio — `TemplateSection`: opciones «Automático» + seleccionables de episodio (`selectable: true`), sin hardcodear nombres.
- [x] 4.4 Editor de serie: select de landing (`series.html` + ad-hoc) y select de plantilla por defecto de episodios (auto + seleccionables de episodio).
- [x] 4.5 Lista/detalle de serie: mostrar plantillas; quitar opciones inválidas heredadas.
- [x] 4.6 Tests vitest para los nuevos selects y el mapeo null ↔ «Automático».
- [x] 4.7 `npx tsc --noEmit`, lint y `npm run build` (obligatorio antes de `cargo build --release`).

## Fase 5 — Verificación y cierre

- [x] 5.1 `cargo test --all-features` completo en verde.
- [x] 5.2 `cargo clippy --all-features -- -D warnings` sin warnings.
- [x] 5.3 `cargo fmt --check`.
- [x] 5.4 Revisión `@rust-reviewer` (backend) y aplicar correcciones.
- [x] 5.5 Revisión `@react-reviewer` (admin-ui) y aplicar correcciones.
- [x] 5.6 Import WXR real sobre BD de prueba: no rompe, los episodios importados quedan con `template` NULL.
- [x] 5.7 Comprobación manual con curl: landing `/podcast/` y episodio `/podcast/<slug>/` con plantillas por tipo; overrides por episodio y por serie; fallback tras borrar una ad-hoc en uso.
- [x] 5.8 Escribir `docs/series-template-cascade.md` (qué es, ficheros implicados, cascada, seleccionables, migración, decisiones, follow-ups).
- [x] 5.9 Marcar tareas completadas y renombrar `plans/PLAN-038.md` → `plans/PLAN-038-ARCHIVED.md`.
- [x] 5.10 `openspec archive series-template-cascade`.
- [x] 5.11 PR a `development` con conventional commit + gitmoji (`✨ feat(templates): ...`), issue #116 referenciado.