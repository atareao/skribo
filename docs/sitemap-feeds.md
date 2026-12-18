# Sitemap y feeds (sitemap-feeds)

**Qué es:** Los artefactos de indexación y sindicación del sitio público, generados **bajo demanda** desde el modelo nuevo (`series`/`episodes`/`pages`): índice de sitemaps por serie más un sitemap de páginas, `robots.txt`, los feeds RSS 2.0 y Atom cross-series, y el feed de podcast por serie. Solo entra contenido publicado.

**Ficheros implicados:** `src/public/sitemap.rs` (sitemaps, feeds, `robots_txt`, `xml_escape`), `src/web.rs` (rutas públicas), `src/public/redirects.rs` (`public_fallback` sirve `/<serie>.xml`), `src/content/episode_repo.rs` (`list_recent_published` para los feeds), `src/content/series_repo.rs` y `page_repo.rs` (listados), `src/public/urls.rs` (`episode_public_url`).

**Cómo funciona:**
- **Sitemaps**: `/sitemap.xml` es un **índice** (`<sitemapindex>`) con un `<sitemap>` por **serie publicada** (`/sitemap/<serie>.xml`) más uno de páginas (`/sitemap/pages.xml`). `/sitemap/<serie>.xml` es el `urlset` de los episodios **publicados** de esa serie (serie inexistente o no publicada → 404), con `<loc>` vía `episode_public_url` y `<lastmod>` (de `updated_at`, con fallback a `published_at`). `/sitemap/pages.xml` es el `urlset` de páginas publicadas. **Sin caché**: se generan bajo demanda en cada petición.
- **`/robots.txt`**: `robots_txt` en el mismo módulo; por defecto anuncia `Sitemap: <site_url>/sitemap.xml`. Si hay `seo.robots_txt` configurado, se sirve tal cual.
- **Feeds cross-series**: `/feed.xml` (RSS 2.0) y `/atom.xml` (Atom) listan los últimos episodios **publicados** de todas las series (`EpisodeRepo::list_recent_published`, `FEED_LIMIT = 20`), con fechas (`pubDate` en RSS, `updated` en Atom) y URLs absolutas.
- **Feed de podcast por serie**: `/<serie>.xml` sirve el RSS iTunes de una serie de tipo `podcast` publicada. Como el motor de rutas (`matchit 0.8.4`, Axum 0.8) **no soporta sufijos dinámicos** (`/{slug}.xml`), esta ruta **no está registrada**: se resuelve en `public_fallback` (`src/public/redirects.rs`), que reconoce `^/[^/]+\.xml$` y delega en `series_podcast_feed`; si la serie no aplica, el fallback continúa a `redirects` y, en su defecto, 404. Por `<item>`: `<enclosure url length type>` desde `meta.audio`, `<itunes:duration>` desde `meta.audio.duration`, `<itunes:episode>`/`<itunes:season>`, y `<atom:link rel="self">` al propio feed; `guid` cae al enlace canónico si no hay guid de audio.
- **`xml_escape`**: escapa `&`, `<`, `>`, `"` y `'` y **descarta los controles C0** inválidos en XML 1.0 (salvo tab/LF/CR). Se aplica a cada campo interpolado (loc, title, link, fechas…).
- **Alcance**: sitemaps y feeds solo incluyen contenido publicado (episodios y series `published`; páginas `published`). Borradores y series no publicadas nunca se anuncian.

**Variables/Config:** `general.site_url` para las URLs absolutas (`loc`, canonical de canal, `guid`); el límite de entradas por feed es constante de compilación (`FEED_LIMIT = 20`).

**Cómo habilitar/desplegar:** Automático al servir el binario; nada que desplegar aparte. Verificar con `curl -s localhost:<puerto>/sitemap.xml`, `/sitemap/<serie>.xml`, `/sitemap/pages.xml`, `/feed.xml`, `/atom.xml` y `/<serie>.xml`.

**Decisiones:**
- **Sin caché RAM** (Fase 3.2): el sitemap legacy cacheaba en `AppState.sitemap_cache` y se invalidaba por mutación. Se retiró: se genera bajo demanda. La invalidación correcta abarcaría tres tablas y los paths de escritura pertenecen a fases posteriores; reevaluar entonces.
- **Sitemaps por serie + páginas** en vez de chunks numéricos: la división sigue el modelo de dominio.
- **Feed de podcast por serie** (`/<serie>.xml`) sustituye al único `/podcast/feed.xml` legacy, que se retira.
- Feeds sin caché pero acotados (`LIMIT 20`): baratos de generar y siempre frescos.
- `xml_escape` descarta controles C0 en vez de codificarlos: XML 1.0 no los admite ni escapados.

**Follow-ups:** Reevaluar la caché cuando existan los paths de escritura del modelo nuevo (invalidación por series/episodes/pages). `src/api/posts.rs` sigue llamando a `public::sitemap::invalidate`, hoy no-op; limpiar esas llamadas cuando se retire el modelo legacy.
