# Spec Delta: Resolución pública genérica de series por slug

## ADDED Requirements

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
