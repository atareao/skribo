# Proposal: Quitar `podcast` de la lista de slugs reservados

## Why

La lista de slugs reservados del resolutor genérico (`is_reserved_slug` en `src/public/handlers.rs:245`) contenía `podcast` sin que exista ninguna ruta dedicada `/podcast/`. Por tanto, ese slug no protegía nada y bloqueaba la resolución legítima de cualquier serie publicada con ese slug —en concreto la serie importada de atareao.es con `slug='podcast'` (861 episodios publicados, issue #114), cuyas URLs canónicas `/podcast/...` devuelven 404 y cuyos redirects de WordPress apuntan a `/podcast/<slug>/`. El defecto afecta al SEO de los 861 episodios importados.

El problema no es una excepción que necesite la serie `podcast`: es un dato incorrecto en una lista genérica.

## What Changes

- **(a)** Eliminar `podcast` de la lista de `is_reserved_slug` en `src/public/handlers.rs`, de modo que el resolutor genérico `/<slug>/` y `/<slug>/<identifier>/` resuelvan cualquier serie —incluida la de slug `podcast— por las mismas reglas que las demás.
- **(b)** Eliminar `podcast` de la lista duplicada en `src/public/inbox.rs:295` (misma lista + `inbox`) para coherencia entre ambos resolutores (`resolve_episode_target`, `resolve_series_intro_target`).
- **(c)** Mantener intactos el resto de slugs reservados —los que sí tienen ruta dedicada real: `page`, `post`, `note`, `tutorial`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`, `admin`, `mcp`, `api`, `health`, `sitemap.xml`, `sitemap`, `robots.txt`, `feed.xml`, `atom.xml`, `inbox`— y el comportamiento 404 de `/podcast/feed.xml` (ruta sin trailing slash con extensión → fallback → `series_feed_slug` la rechaza por tener 2 segmentos).
- **(d)** Sin cambios en `src/api/series.rs::is_reserved_slug`: su lista de reservados de la API admin (`contacto, search, admin, sitemap, feed, health, inbox, mcp` + prefijos `sitemap`, `feed`) ya permite crear una serie con slug `podcast`; el cambio alinea el handler público con la validación admin.
- **(e)** Tests nuevos de la ruta pública en forma genérica (landing `/<slug>/`, episodio por slug y por número, comentarios) usando una serie publicada con slug `podcast` como caso concreto, más regresión (`/podcast/feed.xml` 404; slugs reservados restantes sin resolver).

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- **public_handlers**: la resolución pública por slug debe regirse solo por slugs con ruta dedicada real, de modo que cualquier serie publicada (incluida una con slug `podcast`) se resuelva como serie (landing), episodio y comentarios en lugar de 404, manteniendo los slugs reservados restantes y la precedencia serie → página → redirects → 404.

## Impact

- **Código afectado**: `src/public/handlers.rs` (`is_reserved_slug`, usado por `series_or_page_detail`, `episode_detail_public`, `create_comment_public`), `src/public/inbox.rs` (lista duplicada).
- **Tests**: `tests/public_series_episode.rs`, `tests/comment_handlers.rs`, `tests/comment_inbox.rs`; regresión en `tests/sitemap_feeds_test.rs` (`legacy /podcast/feed.xml debe retirarse`).
- **Sin migración de BD**, sin cambio de API admin, sin cambio de contrato de datos.
- **Referencia**: issue #115 (relacionado con la importación completa #114).
