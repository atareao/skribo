# public-ssr Specification

## Purpose
Implement Server-Side Rendering (SSR) for public pages and SHALL ensure comprehensive SEO compliance for Skribo.

## Requirements

### Requirement: Public SSR Rendering SHALL
Public pages SHALL be rendered using MiniJinja templates and static assets, leveraging pre-compiled content_html, ensuring no Markdown re-rendering per request.

#### Scenario: Render home page with paginated posts
- **GIVEN** The site has N published posts
- **WHEN** A user requests the home page
- **THEN** The page renders successfully with the first N posts paginated

#### Scenario: Detail view of published post
- **GIVEN** A post is published and public
- **WHEN** A user requests the post detail URL
- **THEN** The response is 200 OK, containing the pre-compiled content_html

#### Scenario: Draft post visibility
- **GIVEN** A post is in draft status
- **WHEN** A user requests the post detail URL
- **THEN** The response is 404 Not Found

#### Scenario: Tutorial chapter listing
- **GIVEN** A tutorial exists with multiple chapters
- **WHEN** A user requests the tutorial index
- **THEN** Chapters are listed in order defined by chapter_order

#### Scenario: Podcast/Software metadata usage
- **GIVEN** A podcast episode or software profile exists
- **WHEN** A user requests the respective detail page
- **THEN** The page renders using the 1:1 metadata (podcast_episodes/software_profiles)

#### Scenario: Taxonomy filtering
- **GIVEN** Posts are categorized by terms (category/tag/series)
- **WHEN** A user requests a taxonomy view
- **THEN** The page filters posts correctly by the specified term

### Requirement: URL Invariants SHALL
All public URLs SHALL end with a trailing slash, and a redirect mechanism SHALL be in place before a 404 response.

#### Scenario: Trailing slash normalization
- **GIVEN** A public URL is requested without a trailing slash (e.g., /post/hola)
- **WHEN** The request hits the middleware
- **THEN** A 301 redirect is issued to the URL with a trailing slash (e.g., /post/hola/)

#### Scenario: Redirect lookup
- **GIVEN** A specific path is defined in the `redirects` table
- **WHEN** A request for that path is made
- **THEN** The status code specified in `redirects` (301/302/307/308) is emitted

#### Scenario: Exempted routes
- **GIVEN** The requested path is `/api/x` or `/admin*`
- **WHEN** The request is made
- **THEN** No redirection occurs, and the request proceeds normally

#### Scenario: Unredirectable resource
- **GIVEN** A resource is requested and no matching entry exists in `redirects`
- **WHEN** The resource is not found
- **THEN** A 404 Not Found response is emitted

### Requirement: Sitemap and Feeds SHALL
The site SHALL provide a cached, divided sitemap index, and separate RSS, Atom, and Podcast feeds.

#### Scenario: Sitemap inclusion
- **GIVEN** Posts exist with `status='published'` and `visibility='public'`
- **WHEN** The sitemap is generated
- **THEN** Only these published/public posts are included in the sitemap index

#### Scenario: Feed listing
- **GIVEN** Recent posts exist
- **WHEN** An RSS/Atom feed is requested
- **THEN** The feed lists the latest N posts with correct `pubDate`/`updated` metadata

#### Scenario: Podcast feed structure
- **GIVEN** Podcast episodes exist in `podcast_episodes`
- **WHEN** The podcast feed is requested
- **THEN** The feed uses `enclosure`/`guid` tags specific to podcast syndication

#### Scenario: Cache serving
- **GIVEN** The sitemap index is generated
- **WHEN** A request for the sitemap is made
- **THEN** The cached RAM index is served without hitting the database

### Requirement: Structured Data SHALL
All public pages SHALL include JSON-LD typed by `post_type` and standard SEO meta tags.

#### Scenario: Podcast Episode JSON-LD
- **GIVEN** A podcast episode exists
- **WHEN** The detail page is rendered
- **THEN** Valid JSON-LD of type `PodcastEpisode` is present, including required fields

#### Scenario: Tutorial JSON-LD
- **GIVEN** A tutorial exists
- **WHEN** The tutorial page is rendered
- **THEN** Valid JSON-LD of type `HowTo` and `Chapter` is present

#### Scenario: Canonical URL
- **GIVEN** The site has a defined `general.site_url`
- **WHEN** A page is rendered
- **THEN** The canonical meta tag is present and absolute

#### Scenario: OpenGraph/Twitter Cards
- **GIVEN** A post has a `summary`
- **WHEN** The page is rendered
- **THEN** OpenGraph and Twitter cards are generated using the `summary` field

### Requirement: Tema del sitio — oscuro por defecto con toggle

El SSR público SHALL usar tema oscuro por defecto con conmutador manual, con
paridad del sitio real:

- `<html>` SHALL llevar `data-theme="dark"` por defecto.
- Un script inline en `<head>` (ejecutado antes del paint) SHALL resolver el
  tema así: cookie `atareao-theme` → localStorage `atareao-theme` → default
  `dark`, y SHALL aplicar el resultado al atributo `data-theme`.
- La cabecera SHALL incluir un botón de toggle que SHALL conmutar
  `dark`/`light`, persistir la elección en cookie y localStorage, y exponer
  estado accesible (`aria-pressed` o equivalente).
- Los CSS estáticos del sitio (`static/css/site.css`, `static/css/podcast.css`)
  SHALL definir paletas explícitas para `[data-theme="dark"]` y
  `[data-theme="light"]`, de modo que ganen por orden de enlace al CSS global
  servido desde settings. El CSS global (`main.css`, seed v1 de la tabla
  `settings`) SHALL quedar intacto (invariante `seed v1 == FALLBACK_CSS`).

#### Scenario: Default oscuro sin preferencia guardada
- **GIVEN** una petición sin cookie `atareao-theme`
- **WHEN** se renderiza cualquier página pública
- **THEN** el HTML incluye `data-theme="dark"` y el script de resolución de
  tema en `<head>`

#### Scenario: Preferencia guardada se respeta
- **GIVEN** una petición con cookie `atareao-theme=light`
- **WHEN** se renderiza una página pública
- **THEN** el script de `<head>` aplica `light` (el HTML emite `data-theme="dark"`
  como default estático; el script lo corrige antes del paint)

### Requirement: Chrome del sitio — navegación y pie

Todas las páginas públicas SHALL compartir cabecera y pie con paridad del
sitio real:

- **Nav**: caja de búsqueda desplegable (form `GET /search/` con input
  `name="q"`) + items con icono SVG: **Podcast, Blog, Contactar, Quién soy**.
  El item de la sección actual SHALL marcarse como activo. **Tools y
  Tutoriales SHALL estar excluidos** hasta que existan sus secciones (issue
  #147); Aplicaciones SHALL estar fuera del nav (sigue siendo CTA de home).
  En móvil SHALL colapsar (hamburguesa) con `aria-expanded`.
- **Pie** (`footer.site-footer`), 3 columnas:
  - **legal**: icono CC BY → `creativecommons.org/licenses/by/4.0/`,
    «© 2010 – 2026», «Lorenzo Carbonell» → `lorenzocarbonell.com`, LinkedIn →
    `linkedin.com/in/lorenzocarbonell/`.
  - **Escucha**: RSS podcast (`anchor.fm/s/5a5b39c/podcast/rss`), YouTube,
    iVoox, Spotify, Apple Podcasts.
  - **Sígueme**: RSS del sitio (`/feed/`), Telegram, X, Mastodon, GitHub.

El JS propio total del sitio (`static/js/public.js`) SHALL permanecer por
debajo de 3 KB.

#### Scenario: Nav sin secciones inexistentes
- **WHEN** se renderiza cualquier página pública
- **THEN** el nav contiene Podcast, Blog, Contactar y Quién soy
- **AND** no contiene enlaces a `/tools/` ni `/tutoriales/`

#### Scenario: Footer con columnas reales
- **WHEN** se renderiza cualquier página pública
- **THEN** el pie incluye las columnas legal (CC BY + © 2010 – 2026 +
  lorenzocarbonell.com + LinkedIn), Escucha (5 plataformas) y Sígueme (5
  canales), y el enlace de RSS del sitio apunta a `/feed/`

### Requirement: Home del sitio

La home (`GET /`) SHALL renderizar, con paridad del sitio real:

- **Hero**: h1 con el nombre del sitio + párrafo de introducción
  (`general.site_description` de settings).
- **CTAs**: botones **Podcast** → `/podcast/` y **Aplicaciones** →
  `/aplicaciones/`. El CTA **Tutoriales SHALL estar excluido** hasta que exista
  la sección (issue #147).
- **«Lo último...»**: las 2 entradas publicadas más recientes (cualquier
  serie/tipo con publicación) renderizadas como tarjetas `podcast-card`
  (mismo markup que el listado podcast). No SHALL mostrarse fechas ISO crudas.

#### Scenario: Home con hero, CTAs y lo último
- **GIVEN** el sitio con episodios publicados
- **WHEN** se pide `GET /`
- **THEN** la respuesta incluye el h1 del sitio, la intro, los CTAs a
  `/podcast/` y `/aplicaciones/`, y una sección «Lo último...» con 2 tarjetas
- **AND** no incluye enlaces a `/tutoriales/`
- **AND** no incluye fechas en formato ISO 8601 visibles
