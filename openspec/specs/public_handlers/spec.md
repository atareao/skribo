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
