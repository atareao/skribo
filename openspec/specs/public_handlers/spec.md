# public_handlers Specification

## Purpose
Definir la estructura canónica de los manejadores SSR públicos en Skribo, estandarizando las rutas, los tipos de contenido (series, episodios, páginas) y los mecanismos de resolución (slug vs. número) para asegurar la coherencia SEO y la correcta generación de feeds y JSON-LD.

## Requirements

### Requirement: Manejo de Rutas Públicas y Tipos de Contenido
El sistema SHALL soportar rutas públicas para Home (`/`), Series (`/<series_slug>/`), Episodios (`/<series_slug>/<episode_slug>/` o `/<series_slug>/<number>/`), y Páginas estáticas (`/<page_slug>/`). La resolución de episodios debe priorizar el número si el identificador es numérico, y usar el slug en caso contrario. Las rutas de sitemaps y feeds (RSS/Atom/Podcast) deben ser generadas bajo demanda y no depender de caché RAM.

#### Scenario: Home muestra episodios recientes
- **GIVEN** 3 series publicadas (blog, podcast, tutorial) con episodios
- **WHEN** se llama a GET `/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene hasta 10 episodios publicados más recientes (por `published_at` DESC)
- **AND** cada episodio muestra título de serie, título de episodio, fecha de publicación y extracto

#### Scenario: Detalle de serie (Blog)
- **GIVEN** la serie `slug="blog"` de tipo `Post` con `intro_content_html` y 5 episodios publicados
- **WHEN** se llama a GET `/blog/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene `series.intro_content_html`
- **AND** lista paginada de episodios (20 por página) con agrupación por temporada
- **AND** cada episodio enlaza a `/blog/<episode_slug>/`

#### Scenario: Detalle de serie (Podcast)
- **GIVEN** la serie `slug="atareao"` de tipo `Podcast` con 3 temporadas y 10 episodios cada una
- **WHEN** se llama a GET `/atareao/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene filtro de temporada (pestañas/enlaces)
- **AND** la lista de episodios muestra: número, título, reproductor de audio (si `meta.audio`), fecha de publicación
- **AND** los enlaces de episodio usan URL basada en número: `/atareao/42/`

#### Scenario: Detalle de episodio (Slug y Número)
- **GIVEN** un episodio con `number=42` y `slug="episodio-42-docker"`
- **WHEN** se llama a GET `/atareao/42/`
- **THEN** la respuesta es 200 (mismo episodio)
- **WHEN** se llama a GET `/atareao/episodio-42-docker/`
- **THEN** la respuesta es 200 (mismo episodio)

#### Scenario: Detalle de episodio completo
- **GIVEN** un episodio publicado en serie podcast con `meta.audio` y 3 comentarios aprobados
- **WHEN** se llama a GET `/atareao/42/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene `episode.content_html`
- **AND** `<script type="application/ld+json">` con esquema `PodcastEpisode`
- **AND** reproductor de audio con `meta.audio.url`
- **AND** sección de comentarios con 3 comentarios aprobados (en hilo)
- **AND** formulario de comentarios (si la serie lo permite)

#### Scenario: Serie de tutorial (VideoObject)
- **GIVEN** serie `slug="docker"` de tipo `Show` con episodios
- **WHEN** se llama a GET `/docker/01-contenedores/`
- **THEN** la respuesta es 200
- **AND** JSON-LD es `VideoObject`
- **AND** reproductor de video si `meta.video`

#### Scenario: Detalle de página estática
- **GIVEN** página `slug="contacto"` con plantilla `contact.html.j2`
- **WHEN** se llama a GET `/contacto/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene formulario de contacto con campo honeypot

#### Scenario: Búsqueda unificada FTS5
- **GIVEN** episodios con "docker" en título/contenido en blog, podcast, tutorial
- **WHEN** se llama a GET `/buscar/?q=docker`
- **THEN** la respuesta es 200
- **AND** el fragmento de resultados resalta "docker"
- **AND** cada resultado enlaza al patrón de URL de episodio correcto
- **AND** la paginación funciona (página=2, etc.)

#### Scenario: Envío de formulario de contacto vía webhook
- **GIVEN** `settings.contact_webhook_url` configurado
- **WHEN** se llama a POST `/contacto/` con formulario válido y honeypot vacío
- **THEN** el webhook recibe JSON `{name, email, subject, message, ip_hash}`
- **AND** la respuesta redirige a `/contacto/?sent=1` (HTMX) o 200 JSON

#### Scenario: Rechazo de honeypot
- **WHEN** se llama a POST `/contacto/` con `website="spam"`
- **THEN** la respuesta es 400 (silenciosamente ignorado, sin webhook/SMTP)

#### Scenario: Limitación de tasa por IP
- **GIVEN** 5 peticiones desde la misma IP en la última hora
- **WHEN** se realiza la 6ª POST a `/contacto/`
- **THEN** la respuesta es 429 (limitado por tasa)

#### Scenario: Sitemap index completo
- **WHEN** se llama a GET `/sitemap.xml`
- **THEN** la respuesta es 200, tipo XML
- **AND** `<sitemapindex>` contiene `<sitemap>` para cada serie + páginas
- **AND** cada sitemap de serie lista sus episodios con `<lastmod>`

#### Scenario: Feed de podcast compatible con iTunes
- **GIVEN** serie podcast con episodios con `meta.audio`
- **WHEN** se llama a GET `/atareao.xml`
- **THEN** la respuesta es 200, tipo XML
- **AND** `<channel>` contiene etiquetas `<itunes:*>`
- **AND** cada `<item>` tiene `<enclosure url="..." type="audio/mpeg" length="..."/>`
- **AND** `<itunes:duration>`, `<itunes:episode>`, `<itunes:season>`

### Requirement: Tipos de Datos y Lógica de Negocio
El sistema SHALL manejar los tipos de datos de búsqueda (`SearchParams`: `q`, `page` (default 1), `per_page` (default 20, max 50)) y los datos de contacto (`ContactForm`: `name`, `email`, `subject`, `message`, `website` - honeypot). La paginación debe devolver un objeto `Paginated<T>` con `items`, `total`, `page`, `per_page` y `total_pages`.

#### Scenario: Búsqueda con paginación por defecto
- **GIVEN** episodios disponibles
- **WHEN** se llama a GET `/buscar/?q=test`
- **THEN** la respuesta es 200
- **AND** la paginación usa `per_page=20` y `page=1` por defecto

### Requirement: Generación de JSON-LD
El sistema SHALL generar JSON-LD basado en el tipo de serie (`SeriesType::Post`, `SeriesType::Podcast`, `SeriesType::Show`), utilizando los esquemas `BlogPosting`, `PodcastEpisode` o `VideoObject` respectivamente, y no debe soportar `SoftwareApplication`.

#### Scenario: Mapeo correcto de tipos
- **GIVEN** una serie de tipo `Post`
- **WHEN** se genera JSON-LD
- **THEN** el esquema debe ser `BlogPosting`
- **AND** si es `Podcast`, debe ser `PodcastEpisode`
- **AND** si es `Show`, debe ser `VideoObject`

### Requirement: Cascada de plantilla de episodio
El handler `render_episode_detail` SHALL resolver la plantilla del episodio en cascada: 1) `episode.template` si no está vacío; 2) `series.episode_template` si no está vacío (solo cuando el episodio tiene serie); 3) plantilla por defecto según `series.type` (`post.html` para `post`, `podcast.html` para `podcast`, `show.html` para `show`). Si la plantilla resuelta no existe en el entorno o su render falla, SHALL aplicar fallback al default del tipo y, si este también falla, a `episode.html`, registrando `warn!`. Un episodio sin serie (`series_id` NULL) SHALL renderizarse con `episode.html` sin consultar la cascada.

#### Scenario: Nivel 1 — plantilla propia del episodio
- **GIVEN** un episodio con `template = 'detail.html'` en una serie de tipo podcast
- **WHEN** se pide su URL pública
- **THEN** el render usa `detail.html`
- **AND** no se consulta `series.episode_template` ni el default del tipo

#### Scenario: Nivel 2 — plantilla por defecto de la serie
- **GIVEN** una serie de tipo podcast con `episode_template = 'show.html'` y un episodio con `template IS NULL`
- **WHEN** se pide la URL pública del episodio
- **THEN** el render usa `show.html`

#### Scenario: Nivel 3 — default por tipo de serie
- **GIVEN** una serie de tipo podcast con `episode_template IS NULL` y un episodio con `template IS NULL`
- **WHEN** se pide la URL pública del episodio
- **THEN** el render usa `podcast.html`
- **GIVEN** una serie de tipo show con ambos campos NULL
- **WHEN** se pide la URL pública de uno de sus episodios
- **THEN** el render usa `show.html`
- **GIVEN** una serie de tipo post con ambos campos NULL
- **WHEN** se pide la URL pública de uno de sus episodios
- **THEN** el render usa `post.html`

#### Scenario: Fallback cuando la plantilla pedida no existe
- **GIVEN** un episodio con `template = 'borrada.html'` (ad-hoc eliminada) en una serie de tipo podcast
- **WHEN** se pide su URL pública
- **THEN** la respuesta es 200 renderizada con `podcast.html`
- **AND** se registra un `warn!` indicando la plantilla inexistente

#### Scenario: Fallback final a episode.html
- **GIVEN** una serie de tipo podcast cuyo default del tipo no está disponible en el entorno
- **WHEN** se pide la URL pública de un episodio suyo con plantilla automática
- **THEN** la respuesta es 200 renderizada con `episode.html`

#### Scenario: Episodio sin serie
- **GIVEN** un episodio con `series_id IS NULL`
- **WHEN** se pide su URL pública
- **THEN** el render usa `episode.html`
- **AND** no se evalúa ningún nivel de la cascada por tipo

### Requirement: Plantilla de landing de serie
El handler `render_series_landing` SHALL usar `series.template` como plantilla de la landing (default `'series.html'`). Si esa plantilla no existe en el entorno o su render falla, SHALL hacer fallback a `series.html` registrando `warn!`.

#### Scenario: Landing con plantilla propia de la serie
- **GIVEN** una serie con `template = 'landing.html'` (ad-hoc creada y vigente)
- **WHEN** se pide la URL de la landing de la serie
- **THEN** el render usa `landing.html`

#### Scenario: Landing con default
- **GIVEN** una serie creada sin indicar plantilla (`template = 'series.html'`)
- **WHEN** se pide su landing
- **THEN** el render usa `series.html`

#### Scenario: Fallback de landing si la plantilla falla
- **GIVEN** una serie con `template = 'borrada.html'` inexistente en el entorno
- **WHEN** se pide su landing
- **THEN** la respuesta es 200 renderizada con `series.html`
- **AND** se registra un `warn!`

### Requirement: Resolución pública de series por el resolutor genérico

El sistema SHALL resolver cualquier serie publicada a través del resolutor genérico `GET /<slug>/` (landing de serie) y `GET /<slug>/<identifier>/` (episodio; el identificador es numérico = número primero, o slug), con la precedencia **serie → página → redirects → 404**, sin excepciones ni casos especiales por el nombre del slug.

Ningún slug de serie publicado SHALL quedar bloqueado por una lista de slugs reservados: esa lista solo SHALL contener slugs que correspondan a una ruta dedicada real (`page`, `post`, `note`, `tutorial`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`, `admin`, `mcp`, `api`, `health`, `sitemap.xml`, `sitemap`, `robots.txt`, `feed.xml`, `atom.xml`, `inbox`).

#### Scenario: Landing de serie por slug

- **GIVEN** una serie publicada con `slug="podcast"` (tipo Podcast, 2 episodios publicados)
- **WHEN** se llama a GET `/podcast/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene la landing de serie (intro/contenido de la serie)
- **AND** los episodios enlazan a `/podcast/<slug>/`
- **AND** la respuesta NO es 404

#### Scenario: Landing de cualquier serie publicada

- **GIVEN** una serie publicada con un slug cualquiera que no sea un slug reservado
- **WHEN** se llama a GET `/<slug>/`
- **THEN** la respuesta es 200 con la landing de esa serie, igual que en el caso anterior
- **AND** ningún comportamiento depende del tipo de serie

#### Scenario: Episodio por slug

- **GIVEN** una serie publicada con `slug="podcast"` y un episodio publicado con `slug="episodio-1"`
- **WHEN** se llama a GET `/podcast/episodio-1/`
- **THEN** la respuesta es 200
- **AND** el HTML contiene el contenido del episodio
- **AND** el HTML incluye JSON-LD según el tipo de serie (`PodcastEpisode` para una serie tipo Podcast)

#### Scenario: Episodio por número

- **GIVEN** una serie publicada con `slug="podcast"` y un episodio publicado con number 42
- **WHEN** se llama a GET `/podcast/42/`
- **THEN** la respuesta es 200
- **AND** se resuelve el mismo episodio que en el caso por slug
- **AND** la precedencia número primero sobre slug es la misma que en cualquier otra serie

#### Scenario: Comentarios en un episodio

- **GIVEN** una serie publicada con `slug="podcast"` y un episodio publicado con `slug="episodio-1"`
- **WHEN** se hace POST `/podcast/episodio-1/comments/` con formulario válido
- **THEN** la respuesta es 303 a `/podcast/episodio-1/#comments`
- **AND** el comentario queda persistido en estado pending

#### Scenario: Comentarios en cualquier episodio de serie

- **GIVEN** una serie publicada con un slug cualquiera y un episodio publicado
- **WHEN** se hace POST `/<slug>/<identifier>/comments/` con formulario válido
- **THEN** la respuesta es 303 a `/<slug>/<identifier>/#comments`
- **AND** el comentario queda persistido en estado pending

#### Scenario: Sin serie ni página publicada con ese slug

- **GIVEN** no existe ninguna serie ni página publicada con el slug `podcast` y no hay redirect para `/podcast/`
- **WHEN** se llama a GET `/podcast/`
- **THEN** la respuesta es 404
- **AND** la precedencia aplicable es la misma que para cualquier otro slug: serie → página → redirects → 404

### Requirement: Feed por serie

El feed de cualquier serie publicada SHALL servirse en `/<slug>.xml`. El sistema SHALL mantener el comportamiento actual del feed de serie sin cambios: `GET /podcast.xml` responde 200 si la serie con slug `podcast` está publicada, y `GET /podcast/feed.xml` responde 404 porque no existe una ruta dedicada `/podcast/` (la ruta legacy está retirada) y `series_feed_slug` solo acepta un segmento.

#### Scenario: Feed de la serie en su forma canónica

- **GIVEN** una serie publicada con `slug="podcast"`
- **WHEN** se llama a GET `/podcast.xml`
- **THEN** la respuesta es 200 con el feed RSS/Atom de esa serie

#### Scenario: Feed legacy retirado

- **GIVEN** una serie publicada con `slug="podcast"`
- **WHEN** se llama a GET `/podcast/feed.xml`
- **THEN** la respuesta es 404
- **AND** no se introduce redirección ni ruta dedicada en este change

### Requirement: Slugs reservados restantes

El sistema SHALL mantener reservados únicamente los slugs que corresponden a una ruta dedicada real (`page`, `post`, `note`, `tutorial`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`, `admin`, `mcp`, `api`, `health`, `sitemap.xml`, `sitemap`, `robots.txt`, `feed.xml`, `atom.xml`, `inbox`): ninguno de ellos SHALL resolverse por el handler genérico de serie/página.

#### Scenario: Regresión de slugs reservados

- **GIVEN** una instalación con contenido publicado y slugs reservados disponibles (`search`, `admin`, `static`, `media`, `post`, `series`, etc.)
- **WHEN** se llama a GET `/search/`, `/admin/`, `/static/x`, `/media/y`, `/post/`, `/series/` u otros slugs reservados
- **THEN** ninguno es resuelto por el resolutor genérico de serie/página (mantiene su ruta dedicada o 404)
- **AND** los tests existentes `reserved_paths_are_not_captured_by_generic_series_route`, `reserved_slug_is_not_resolved_as_page` y `collision_series_wins_over_page_with_same_slug` siguen pasando
