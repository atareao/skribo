# Structured Data y SEO on-page (structured-data)

**Qué es:** Cada página pública emite JSON-LD tipado según su `post_type` y las meta etiquetas SEO estándar (title, description, canonical absoluto, OpenGraph y Twitter Cards). Es lo que preserva el posicionamiento heredado de la instalación WordPress sustituida.

**Ficheros implicados:** `src/public/seo.rs` (generación JSON-LD, canonical y helper HTML-safe), `templates/base.html` (meta tags y canonical), `templates/detail.html` (bloque `<script type="application/ld+json">`), `src/public/handlers.rs` (construye las URLs canónicas por ruta).

**Cómo funciona:**
- JSON-LD por `post_type` (`json_ld_for_post` y helpers específicos):

  | `post_type` | `@type` principal |
  |---|---|
  | `post` | `Article` |
  | `page` | `WebPage` |
  | `note` | `NotePage` |
  | `tutorial` | `HowTo` (índice con `HowToStep` por capítulo) |
  | `chapter` | `Chapter` (`isPartOf` → el `HowTo` tutorial) |
  | `podcast` | `PodcastEpisode` (`MediaObject`, `partOfSeason` si hay temporada) |
  | `software` | `SoftwareApplication` |

  El índice de tutorial emite `@graph` con el nodo `HowTo` y un nodo `Chapter` por capítulo. El tipo desconocido cae a `WebPage` (nunca a un JSON-LD inválido).
- **Helper HTML-safe** `json_ld_to_html_string`: serializa el JSON escapando `<`, `>` y `&` como `\u003c`, `\u003e` y `\u0026`. El resultado sigue siendo JSON válido (round-trip exacto al parsear) pero ya no puede romper el contexto `<script>`: un `summary` con `</script><script>…` no genera markup ejecutable. Por eso el bloque puede inyectarse con `{{ json_ld | safe }}` en `detail.html`.
- SEO on-page en `base.html`: `<title>` con sufijo de sitio, meta `description` desde el `summary` del post, canonical **absoluto** derivado de `general.site_url` (`seo::canonical_for` percent-codifica origen+path+query), `og:title/description/type/url` y Twitter Card `summary` reutilizando el mismo resumen.
- Nota de seguridad: `canonical` y `og:url` se interpolan **SIN `|safe`** a propósito — basta el autoescape HTML de MiniJinja, y es defensa en profundidad junto al percent-encoding de `canonical_for`. No marcarlos `safe` sin revisar `tests/security_hardening_test.rs`.

**Variables/Config:** `general.site_url` (base de canonicals y URLs absolutas), `general.site_title`, `general.site_description`, `general.author_name` (nodo `Person` del JSON-LD). Todo recargable en caliente desde `settings`.

**Cómo habilitar/desplegar:** Automático en cada página pública; sin configuración extra. Verificar con `curl -s localhost:<puerto>/post/<slug>/ | grep ld+json` o con el validador de Rich Results.

**Decisiones:**
- Escapar en el helper (`\u003c`…) en vez de confiar en el autoescape: el autoescape HTML rompería el JSON dentro de `<script>`; `\uXXXX` es válido en JSON y seguro en HTML a la vez.
- Un único punto de emisión del SEO on-page (`base.html`): canonical/OG/Twitter no se duplican por plantilla.

**Follow-ups:** Revisar la cobertura de campos exigidos por Google al crecer los tipos (p. ej. `aggregateRating` en software) solo cuando haya datos reales que poblarlos.
