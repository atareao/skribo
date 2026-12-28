# TDD Tasks: Quitar `podcast` de la lista de slugs reservados

## Fase 1 — Tests (RED)

- [x] Escribir tests de integración en `tests/public_series_episode.rs` usando una serie publicada con slug `podcast` como caso concreto del resolutor genérico:
  - [x] Landing `/<slug>/` → 200 con HTML de landing de serie y enlaces `/<slug>/<identifier>/`
  - [x] Episodio por slug `/<slug>/episodio-1/` → 200 con contenido y JSON-LD según tipo de serie (`PodcastEpisode`)
  - [x] Episodio por número `/<slug>/42/` → 200 mismo episodio (precedencia número primero, igual que en cualquier serie)
  - [x] 404 cuando no existe serie ni página publicada con ese slug y no hay redirect
- [x] Escribir test en `tests/comment_handlers.rs`: POST `/<slug>/<identifier>/comments/` con formulario válido → 303 a `/<slug>/<identifier>/#comments` + comentario persistido en pending
- [x] Verificar regresión existente en `tests/sitemap_feeds_test.rs`: `/podcast/feed.xml` → 404 ("legacy /podcast/feed.xml debe retirarse") y `/podcast.xml` → 200 cuando la serie está publicada
- [x] Ejecutar `cargo test --all-features`: los nuevos tests de `/<slug>/...` fallan en rojo (404) y el resto sigue verde

## Fase 2 — Implementación (GREEN)

- [x] Quitar `podcast` de `is_reserved_slug` en `src/public/handlers.rs`
- [x] Quitar `podcast` de la lista duplicada en `src/public/inbox.rs`
- [x] Añadir test unitario (`#[cfg(test)]`) en `src/public/inbox.rs` de que `podcast` no está reservado
- [x] Ejecutar `cargo test --all-features`: todos los tests pasan (GREEN)

## Fase 3 — Refactor / verificación

- [x] Regresión de slugs reservados restantes: `reserved_paths_are_not_captured_by_generic_series_route`, `reserved_slug_is_not_resolved_as_page` y `collision_series_wins_over_page_with_same_slug` siguen pasando
- [x] `cargo clippy --all-features -- -D warnings` sin warnings
- [x] `cargo fmt --check`
- [x] Revisión con subagente `@rust-reviewer`
- [x] Recomprobar manualmente con `curl` local (puerto 18080): `/<slug>/` y `/<slug>/<identifier>/` → 200; `/podcast/feed.xml` → 404
- [x] Nota: el binario release se recompila tras el cambio

## Fase 4 — Cierre

- [x] Crear `docs/podcast-reserved-slug.md` (fichero por feature en `docs/`)
- [x] Marcar las fases del plan completadas
- [x] Archivar el change: `openspec archive fix-podcast-reserved-slug`
- [x] PR a `development` con commits gitmoji, referencia al issue #115
