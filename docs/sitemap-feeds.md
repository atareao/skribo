# Sitemap y feeds (sitemap-feeds)

**Qué es:** Los artefactos de sindicación e indexación del sitio público: índice de sitemaps dividido y cacheado en RAM, `robots.txt`, y los feeds RSS 2.0, Atom y de podcast separados. Solo entra contenido `published` + `public`.

**Ficheros implicados:** `src/public/sitemap.rs` (índice, hijos, robots, feeds y `xml_escape`), `src/web.rs` (`AppState.sitemap_cache` y rutas), `src/api/posts.rs` (invalidación tras create/update/delete), `src/public/db.rs` (lecturas vía `read_pool`).

**Cómo funciona:**
- **Sitemap**: `/sitemap.xml` es un **índice** que apunta a hijos `/sitemap/{N}.xml` (dividido por tamaño). El conjunto se construye una vez y queda **cacheado en RAM** en `AppState.sitemap_cache` (`RwLock<Option<SitemapCache>>`); las peticiones siguientes se sirven sin tocar la BD. La caché se **invalida en create/update/delete de posts** (`public::sitemap::invalidate` desde `src/api/posts.rs`) y se reconstruye en la siguiente petición.
- **`/robots.txt`**: servido por `robots_txt` en el mismo módulo, apuntando al índice de sitemaps del propio sitio.
- **Feeds**: `/feed.xml` (RSS 2.0), `/atom.xml` (Atom) y `/podcast/feed.xml` (RSS de podcast con `enclosure` URL/tipo/longitud desde los metadatos del episodio y `guid` —el del episodio o, en su defecto, el enlace canónico—). Los tres consultan el `read_pool` con `LIMIT 20` de entradas recientes y fechas correctas (`pubDate` en RSS, `updated` en Atom).
- **`xml_escape`**: escapa `&`, `<`, `>`, `"` y `'` y **descarta los controles C0** inválidos en XML 1.0 (salvo tab/LF/CR), de modo que títulos o resúmenes hostiles no pueden producir XML malformado. Se aplica a cada campo interpolado (loc, title, link, fechas…).
- **Alcance**: sitemap y feeds solo incluyen `status='published'` y `visibility='public'`; borradores, contraseñas y futuros nunca se anuncian.

**Variables/Config:** `general.site_url` para las URLs absolutas (`loc`, canonical de canal, `guid`); el límite de entradas por feed es constante de compilación (`FEED_LIMIT = 20`).

**Cómo habilitar/desplegar:** Automático al servir el binario; nada que desplegar aparte. Verificar con `curl -s localhost:<puerto>/sitemap.xml` y los tres feeds.

**Decisiones:**
- Caché en RAM invalidada por escritura (no TTL): el sitemap es la pieza que Google más golpea y la invalidación por mutación lo mantiene correcto sin temporizadores.
- Feeds sin caché pero acotados (`LIMIT 20`): baratos de generar y siempre frescos.
- `xml_escape` descarta controles C0 en vez de codificarlos: XML 1.0 no los admite ni escapados.

**Follow-ups:** Paginación de hijos de sitemap ya cubierta por la división índice/hijos; si el archivo crece mucho, revisar el tamaño objetivo por hijo.
