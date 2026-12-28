# PLAN-038 — Plantillas por serie y por tipo: cascada de plantilla de episodio (#116)

## Objetivo

Permitir plantilla de landing por serie (`series.template`), plantilla por defecto de episodios por serie (`series.episode_template`) y defaults por tipo de serie (`post.html`, `podcast.html`, `show.html`), con cascada de resolución en episodios: `episode.template` > `series.episode_template` > `{post,podcast,show}.html`. Issue: #116.

## Alcance

1. Schema/migración: `series.template TEXT NOT NULL DEFAULT 'series.html'`; `series.episode_template TEXT` nullable; `episodes.template_name` → `episodes.template` nullable (reconstruyendo la tabla en SQLite) migrando `'episode.html'` → NULL y conservando otros overrides; conservar índices y triggers FTS; `pages.template` sin cambios.
2. Plantillas embebidas: nuevas `post.html`, `podcast.html`, `show.html` (base `episode.html`); se conservan `episode.html` (solo fallback) y `detail.html` (seleccionable).
3. Render público: `render_episode_detail` con cascada y fallback (default del tipo → `episode.html`); episodio sin serie → `episode.html`; `render_series_landing` con `series.template` y fallback `series.html`.
4. Seleccionables por campo: `series.template` = `series.html` + ad-hoc; `series.episode_template` y `episode.template` = `post/podcast/show/detail` + ad-hoc (auto = NULL).
5. API admin: Series expone `template` y `episode_template`; Episode expone `template: Option<String>` (antes `template_name: String`); validación por campo; `episode.html` no válido explícito; GET templates añade flag `selectable_series`.
6. Admin UI: selects acotados en editor de episodio y de serie; tipos/API actualizados.
7. Tests + doc + cierre.

## Fases y tareas

### Fase 1 — SDD

- [x] Issue #116 (existente).
- [x] Change `openspec/changes/series-template-cascade/` (proposal, design, deltas de `database`, `public_handlers`, `templates`, `custom-templates`, `admin_api`, tasks).
- [x] **Parar y esperar aprobación del usuario.**

### Fase 2 — TDD backend

- [x] RED: tests de migración, cascada de render, landing, seleccionables, API series/episodes/templates.
- [x] GREEN: migración `migrations/20261226000000_template_cascade.{up,down}.sql`, modelos/repos, `src/public/templates.rs`, `src/content/templates.rs`, handlers, API, plantillas embebidas `templates/{post,podcast,show}.html`.
- [x] REFACTOR: `cargo test --all-features`, `cargo clippy --all-features -- -D warnings`, `cargo fmt --check`.

### Fase 3 — Admin UI

- [x] Tipos y API admin (`admin-ui/src/types/`, `admin-ui/src/api/`).
- [x] Selects acotados en `EpisodeEditor`/`TemplateSection` y en el editor de serie.
- [x] Tests vitest, `npx tsc --noEmit`, lint y `npm run build`.

### Fase 4 — Verificación

- [x] `@rust-reviewer` y `@react-reviewer`.
- [x] Import WXR real idempotente no rompe; episodios quedan con `template` NULL.
- [x] Comprobación local con curl (landing y episodio con default por tipo y con overrides).

### Fase 5 — Cierre

- [x] `docs/series-template-cascade.md`.
- [x] Marcar tareas, archivar change (`openspec archive series-template-cascade`) y renombrar este plan a `PLAN-038-ARCHIVED.md`.
- [x] PR a `development` con commits gitmoji.

## Riesgos

- Breaking en JSON: `template_name` → `template` en Episode; actualizar admin-ui y tests.
- Reconstrucción de tabla `episodes` en SQLite: recrear índices y triggers FTS; verificar migración sobre copia de `/data/skribo.db`.
- 3.156 episodios con `episode.html` pasan a NULL (comportamiento ahora por tipo: `post.html`/`podcast.html`/`show.html`, copias de `episode.html`).