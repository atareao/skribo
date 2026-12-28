# Serie `podcast`: resolución pública genérica por slug (issue #115)

## Qué es

Fix que hace que una serie publicada con `slug = "podcast"` se comporte **como cualquier
otra serie** en las rutas públicas: `GET /podcast/` (landing), `GET /podcast/<slug>/` y
`GET /podcast/<number>/` (episodio) y `POST /podcast/<identifier>/comments/` (comentarios).

## Problema

`is_reserved_slug` incluía `"podcast"` en la lista de slugs reservados, aunque en Model B
no existe ninguna ruta dedicada `/podcast/`. La serie importada de atareao.es
(`slug = "podcast"`, 861 episodios publicados) tiene URLs canónicas `/podcast/...`, que
devolvían 404; los redirects de WordPress que apuntan a `/podcast/<slug>/` también.

## Ficheros implicados

- `src/public/handlers.rs` — `is_reserved_slug`: eliminada la entrada `"podcast"`.
  Afecta a `series_or_page_detail`, `episode_detail_public` y `create_comment_public`.
- `src/public/inbox.rs` — lista duplicada de reservados: eliminada `"podcast"`.
- `tests/public_series_episode.rs`, `tests/comment_handlers.rs`, `tests/sitemap_feeds_test.rs`
  y `#[cfg(test)] mod tests` de `src/public/inbox.rs` — cobertura nueva y de regresión.
- `openspec/changes/archive/...fix-podcast-reserved-slug` — spec delta integrada en
  `openspec/specs/public_handlers/spec.md`.
- `plans/PLAN-041-ARCHIVED.md`.

## Cómo funciona

El resolutor genérico aplica a cualquier slug de serie:

- `GET /<slug>/` → serie publicada → página publicada → `redirects` → 404.
- `GET /<slug>/<identifier>/` → episodio por número (si el identificador es numérico,
  primero número y luego slug) o por slug.
- `POST /<slug>/<identifier>/comments/` → alta de comentario (pending) → 303.

La lista de slugs reservados queda limitada a slugs con ruta dedicada real (`page`, `post`,
`note`, `tutorial`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`,
`admin`, `mcp`, `api`, `health`, `sitemap*`, `robots.txt`, `feed.xml`, `atom.xml`, `inbox`).

El feed de una serie sigue siendo `/<slug>.xml` (`/podcast.xml` → 200); `/podcast/feed.xml`
sigue siendo 404 (ruta legacy retirada; `series_feed_slug` solo acepta un segmento).

## Variables / configuración

Ninguna nueva. Sin migración de BD.

## Cómo verificar / desplegar

- `cargo test --all-features` · `cargo clippy --all-features -- -D warnings` · `cargo fmt --check`
- Recompilar release (`cargo build --release`) y comprobar con el servidor local:
  `/podcast/` → 200, `/podcast/<slug>/` → 200, `/podcast/42/` → 200,
  `/podcast/feed.xml` → 404, `/podcast.xml` → 200.

## Decisiones

- Se elimina `podcast` de las listas de reservados en lugar de eximir series de tipo
  Podcast: el check es por string de slug y no debe conocer el tipo; además no hay ruta
  `/podcast/` ni redirects para `/podcast/` en la BD que arbitrar (alternativa rechazada en
  `design.md` del change archivado).
- Un slug de serie `podcast` queda reservado de facto por la serie existente (`UNIQUE` en
  `series.slug`).

## Follow-ups

- Issue #116: plantillas por serie y por tipo (`episode.template > series.episode_template
  > {post,podcast,show}.html`).
