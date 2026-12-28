# Design: Quitar `podcast` de la lista de slugs reservados

## Contexto

En Model B no existe ninguna ruta dedicada `/podcast/`: las únicas rutas registradas son `/`, `/search/`, `/static/*`, `/media/*`, `/contacto/`, `/inbox`, `/health`, `/sitemap.xml`, `/sitemap/{file}`, `/robots.txt`, `/feed.xml`, `/atom.xml`, `/api/*`, `/admin*` y las genéricas `/<slug>/`, `/<series_slug>/<identifier>/`, `/<series_slug>/<identifier>/comments/`. El feed de podcast por serie es `/<slug>.xml` (p. ej. `/podcast.xml`), resuelto en `public_fallback` vía `series_feed_slug`, que solo acepta un segmento.

La lista de slugs reservados está pensada para cubrir rutas con dedicación real (`page`, `post`, `note`, `tutorial`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`, `admin`, `mcp`, `api`, `health`, `sitemap.xml`, `sitemap`, `robots.txt`, `feed.xml`, `atom.xml`, `inbox`). `podcast` no tiene ninguna: su presencia en la lista es un dato incorrecto que bloquea la resolución legítima de cualquier serie publicada con ese slug (la importada `slug='podcast'`, 861 episodios publicados) y sus URLs canónicas `/podcast/...`. La validación admin (`src/api/series.rs::is_reserved_slug`) ya permite el slug `podcast`, así que hay inconsistencia entre lo que se puede crear por API y lo que se sirve públicamente.

## Decisión

Quitar `podcast` de las listas de slugs reservados en `src/public/handlers.rs` y `src/public/inbox.rs`. La lista queda como el conjunto cerrado de slugs con ruta dedicada real, y el resolutor genérico `/<slug>/` aplica a cualquier serie publicada sin excepciones por nombre ni por tipo. No se añade ninguna lógica especial: la serie importada se sirve por las mismas reglas que cualquier otra.

## Alternativas consideradas

- **Eximir del check las series de tipo Podcast**: rechazada. El check es por string de slug y no conoce el tipo de la serie; además, no hay conflicto real que arbitrar (no existe ruta dedicada `/podcast/`), así que una exención condicionada al tipo añadiría complejidad sin beneficio y rompería la regla simple "reservado = tiene ruta dedicada".
- **Añadir una ruta explícita `/podcast/`**: rechazada. El resolutor genérico `/<slug>/` ya cubre la landing de serie (precedencia serie → página → redirects → 404); una ruta extra solaparía y duplicaría lógica, y convertiría un caso concreto en especialidad.

## Consecuencias

- **Positivas**: los 861 episodios recuperan su URL canónica; `/<slug>/` sirve la landing de serie para cualquier slug publicado; `POST /<slug>/<identifier>/comments/` funciona; coherencia entre validación admin y handler público; la lista de reservados queda con una regla fácil de auditar.
- **Negativas/riesgos**: un futuro slug que coincida con uno de la lista seguirá bloqueado (esperado: es el comportamiento de una ruta dedicada). El legacy `/podcast/feed.xml` sigue 404 y el feed de la serie es `/podcast.xml` (comportamiento ya verificado por tests existentes; no se introduce redirección en este change).

## Precedencia intacta

La precedencia de resolución no cambia: **serie → página → redirects → 404**.
