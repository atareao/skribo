# PLAN-041 — Fix: slug de serie `podcast` reservado (#115)

## Objetivo

Permitir que la serie con slug `podcast` (861 episodios publicados importados de atareao.es) se resuelva en las rutas públicas `/podcast/` y `/podcast/<slug>/`, hoy 404 por `is_reserved_slug`. Issue: #115.

## Alcance

1. Quitar `podcast` de la lista de slugs reservados en `src/public/handlers.rs::is_reserved_slug` (afecta a `series_or_page_detail`, `episode_detail_public` y `create_comment_public`).
2. Quitar `podcast` de la lista duplicada en `src/public/inbox.rs::is_reserved_slug` (coherencia).
3. Mantener intacto el resto de slugs reservados (`page`, `post`, `note`, `tutorial`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`, `admin`, `mcp`, `api`, `health`, `sitemap.xml`, `sitemap`, `robots.txt`, `feed.xml`, `atom.xml`, `inbox`).
4. Mantener `/podcast/feed.xml` en 404 (feed de serie por `/<slug>.xml` → `/podcast.xml`).
5. No tocar `src/api/series.rs::is_reserved_slug` (ya permite `podcast`).

## Contexto y decisión

- En Model B no existe ruta dedicada `/podcast/`; la landing de serie se resuelve por `/{slug}/` (precedencia serie → página → redirects → 404).
- No hay redirects con `from_path='/podcast/'` en `/data/skribo.db`.
- Decisión: eximir `podcast` del check de reservados (no añadir rutas). Ver `openspec/changes/fix-podcast-reserved-slug/design.md`.

## Fases y tareas

### Fase 1 — SDD

- [x] Issue #115 (existente).
- [x] Change `openspec/changes/fix-podcast-reserved-slug/` (proposal, design, spec delta `public_handlers`, tasks).
- [x] **Parar y esperar aprobación del usuario.**

### Fase 2 — TDD (RED → GREEN → REFACTOR)

- [x] RED: tests en `tests/public_series_episode.rs` (GET `/podcast/` landing, GET `/podcast/<slug>/` y `/podcast/<n>/`, 404 si no hay serie podcast) y en `tests/comment_handlers.rs` (POST `/podcast/<slug>/comments/` → 303 + pending); verificar rojo.
- [x] GREEN: quitar `podcast` de `is_reserved_slug` en `src/public/handlers.rs` y `src/public/inbox.rs` (+ test unitario en `inbox.rs`).
- [x] REFACTOR: `cargo test --all-features`, `cargo clippy --all-features -- -D warnings`, `cargo fmt --check`.
- [x] Auditoría `@rust-reviewer`.
- [x] Regresión `/podcast/feed.xml` 404 (`tests/sitemap_feeds_test.rs`).

### Fase 3 — Verificación real

- [x] Recompilar release (`cd admin-ui && npm run build` no es necesario si no cambia el front; `cargo build --release`).
- [x] Comprobar en local (puerto 18080, BD `/data/skribo.db`) con `curl`: `/podcast/` 200, `/podcast/<slug>/` 200, `/podcast/feed.xml` 404.

### Fase 4 — Cierre

- [x] `docs/podcast-reserved-slug.md`.
- [x] Marcar tareas, archivar change (`openspec archive fix-podcast-reserved-slug`) y renombrar este plan a `PLAN-041-ARCHIVED.md`.
- [x] PR a `development` con commits gitmoji.

## Riesgos

- Un slug de serie `podcast` queda de facto reservado por la serie existente; futuras series no podrán usar ese slug (UNIQUE en `series.slug`).
- El binario release debe recompilarse antes de las comprobaciones con `curl`.