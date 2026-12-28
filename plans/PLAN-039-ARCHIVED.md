# PLAN-039 — New Feature: Page is Episode without Series

## Objetivo

Implementar la característica donde una `Page` en Model B se representa como un `Episode` con `series_id IS NULL`. Unificar los modelos eliminando el discriminador `post_type` para contenido de página.

## Alcance

1. **Modelo Page ↔ Episode**: Cuando `series_id` es NULL, el page comparte estructura/tabla con episode
2. **Eliminación post_type**: Remover referencias a `post_type='page'` en código Model B
3. **Rutas y URLs**: `page/public_url` fall back a `episode/public_url` cuando series es nula
4. **SEO/JSON-LD**: Ajustes para contenido de página sin series
5. **Tests**: Mantener 141/141 tests passing

## Arquitectura

### Cambios esperados

#### `src/models/page.rs`
- Modificar para derivar/unwrap desde Episode cuando series_id es NULL
- Remover o ajustar el comentario "1:1 from legacy posts WHERE post_type='page'"

#### `src/content/` y repos
- Ajustar `episode_repo` y `series_repo` para manejar pages sin series
- Posible nuevo método `page_repo::find_by_episode` o similar

#### Rutas `public/handlers.rs`
- `page_public_url`: cuando series_id es NULL, usar lógica de episode public_url
- Middleware de routing para páginas sin series

#### Templates
- `templates/page.html` o reutilizar `templates/episode.html` cuando series es nula
- O mantener plantilla específica pero con datos de episode

#### SEO/JSON-LD
- `src/public/seo.rs` y `json_ld.rs`: ajustes para episode sin series

## Tareas

### Tarea 1: Definir spec OpenSpec change
- [x] Ejecutar `openspec new change page-is-episode-without-series`
- [x] Draft spec en `openspec/changes/page-is-episode-without-series/`
- [x] Incluir contratos de tipos, escenarios BDD Given/When/Then

### Tarea 2: Escribir tests TDD (RED)
- [x] Escribir tests que fallen antes del implementation
- [x] Tests para: page creation without series, URL generation, SEO rendering
- [x] Ejecutar `cargo test --all-features` → verificar failure (RED confirmado)

### Tarea 3: Implementar minimal code (GREEN)
- [x] Cambiar `Episode.series_id` y `NewEpisode.series_id` a `Option<i64>`
- [x] Migración DB: `episodes.series_id` nullable + FTS triggers recreados
- [x] Agregar `list_pages_without_series()` y `get_by_slug_without_series()`
- [x] Agregar `page_public_url()` para `/<slug>/`
- [x] Actualizar call sites (API, MCP, mastodon, SEO, tests)
- [x] Ejecutar `cargo test --all-features` → 141/141 passing

### Tarea 4: Clippy y fmt
- [x] `cargo clippy -- -D warnings`: 0 warnings
- [x] `cargo fmt --check`: compliant

### Tarea 5: Commit y PR
- [ ] Commit con conventional commits + gitmoji
- [ ] Crear PR a `development`
- [ ] Verificar checks CI pass

## Éxito

- [x] 141/141 tests passing via `cargo test --all-features`
- [x] 0 clippy warnings via `cargo clippy -- -D warnings`
- [x] fmt compliant via `cargo fmt --check`
- [ ] PR mergeado a `development`
- [ ] Docs actualizados bajo `docs/` si aplica
