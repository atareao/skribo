# sitemap-feeds Specification

## Purpose
Provide a cached, divided sitemap index, and SHALL provide separate RSS, Atom, and Podcast feeds for optimal search engine indexing.

## Requirements

### Requirement: Cached Sitemap Index SHALL
The sitemap SHALL be a cached, divided index (index + N sitemaps), regenerated upon post publication/change, served from RAM.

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

### Requirement: robots.txt editable
`GET /robots.txt` SHALL servir el contenido de `seo.robots_txt` cuando no este vacio (tras trim), asegurando newline final y `Content-Type: text/plain`. Si esta vacio, SHALL servir el defecto generado actual (`User-agent: *`, `Allow: /`, `Sitemap: <url>`).

#### Scenario: robots.txt por defecto
- **GIVEN** `seo.robots_txt` vacio
- **WHEN** se pide `GET /robots.txt`
- **THEN** el cuerpo es el defecto actual con la URL de sitemap del sitio

#### Scenario: robots.txt personalizado
- **GIVEN** `seo.robots_txt` = "User-agent: *\nDisallow: /borrador/"
- **WHEN** se pide `GET /robots.txt`
- **THEN** el cuerpo es exactamente ese contenido (con newline final)
