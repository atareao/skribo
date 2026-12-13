# structured-data Specification

## Purpose
Implement JSON-LD typing by `post_type` and SHALL ensure standard SEO meta tags (title, canonical, OG/Twitter) for enhanced search engine visibility.

## Requirements

### Requirement: JSON-LD Typing
JSON-LD SHALL be typed by `post_type` (Article/WebPage/NotePage/HowTo/Chapter/PodcastEpisode/SoftwareApplication) with required fields for each type.

#### Scenario: Podcast Episode JSON-LD
- **GIVEN** A podcast episode exists
- **WHEN** The detail page is rendered
- **THEN** Valid JSON-LD of type `PodcastEpisode` is present, including required fields

#### Scenario: Tutorial JSON-LD
- **GIVEN** A tutorial exists
- **WHEN** The tutorial page is rendered
- **THEN** Valid JSON-LD of type `HowTo` and `Chapter` is present

### Requirement: Canonical URL SHALL
The canonical meta tag SHALL be present and absolute, derived from `general.site_url`, y SHALL respetar el override `canonical_url` del post cuando esté presente.

#### Scenario: Canonical URL
- **GIVEN** The site has a defined `general.site_url`
- **WHEN** A page is rendered
- **THEN** The canonical meta tag is present and absolute

#### Scenario: Canonical override
- **GIVEN** un post con `canonical_url` = "https://example.com/otra/"
- **WHEN** se renderiza su página
- **THEN** `<link rel="canonical">` usa ese valor

### Requirement: OpenGraph/Twitter Cards SHALL
OpenGraph and Twitter cards SHALL be generated using el override por post cuando exista y, en su defecto, el `summary`/título derivados. `og:image` SHALL tomarse de `og_image_id` y, en su defecto, de la imagen destacada.

#### Scenario: OpenGraph/Twitter Cards
- **GIVEN** A post has a `summary`
- **WHEN** The page is rendered
- **THEN** OpenGraph and Twitter cards are generated using the `summary` field

#### Scenario: OpenGraph con override
- **GIVEN** un post con `og_title`, `og_description` y `og_image_id`
- **WHEN** se renderiza su página
- **THEN** `og:*` y `twitter:*` usan esos valores y `og:image` apunta a la imagen indicada

### Requirement: Robots meta
La página de detalle SHALL emitir `<meta name="robots">` únicamente cuando el post tenga `robots_noindex` activo, con valor `noindex, nofollow`; sin él, no SHALL emitirse la etiqueta.

#### Scenario: Post con noindex
- **GIVEN** un post con `robots_noindex` = 1
- **WHEN** se renderiza su página
- **THEN** el HTML incluye `<meta name="robots" content="noindex, nofollow">`

#### Scenario: Post indexable
- **GIVEN** un post con `robots_noindex` = 0
- **WHEN** se renderiza su página
- **THEN** el HTML no incluye la etiqueta `robots`
