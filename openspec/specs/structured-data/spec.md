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

### Requirement: Plantilla de título configurable
El `<title>` publico SHALL componerse con `compose_title(seo.title_template, page_title, site_name)` en `seo.rs`: placeholders `{page_title}` y `{site_name}`; si `page_title` esta vacio/ausente (home) el resultado SHALL ser solo el nombre del sitio; si la plantilla esta vacia, carece de ambos placeholders, o contiene CR/LF, SHALL usarse el defecto `{page_title} - {site_name}`. Con el defecto y una pagina normal, el titulo SHALL ser identico al anterior.

#### Scenario: Título con plantilla por defecto
- **GIVEN** plantilla por defecto y pagina "Hola"
- **WHEN** se compone el titulo
- **THEN** es "Hola - <site_name>", igual que antes

#### Scenario: Título sin página (home)
- **GIVEN** `page_title` vacio
- **WHEN** se compone el titulo
- **THEN** es solo `<site_name>` (sin separador ni duplicado)

#### Scenario: Plantilla personalizada
- **GIVEN** plantilla "{site_name} | {page_title}"
- **WHEN** se compone para "Hola"
- **THEN** es "<site_name> | Hola"

#### Scenario: Plantilla invalida cae al defecto
- **GIVEN** plantilla sin placeholders o con CR/LF
- **WHEN** se compone el titulo
- **THEN** se usa la plantilla por defecto

### Requirement: Metas de verificación de buscadores
`base.html` SHALL emitir `<meta name="google-site-verification">` y `<meta name="msvalidate.01">` solo cuando su setting `seo.*` correspondiente sea un token valido (sin espacios, `<>"` ni caracteres de control), con el valor escapado por autoescape.

#### Scenario: Verificación configurada
- **GIVEN** `seo.google_site_verification` = "abc123"
- **WHEN** se renderiza cualquier pagina publica
- **THEN** el HTML incluye la meta con ese content

#### Scenario: Verificación ausente o invalida
- **GIVEN** el setting vacio o con espacios/comillas
- **WHEN** se renderiza
- **THEN** la meta no se emite

### Requirement: Inyección condicional de Umami
`base.html` SHALL incluir el script de Umami (`<script defer src="..." data-website-id="...">`) solo si `umami.enabled` es true, `umami.script_url` es una URL http/https valida y `umami.website_id` no esta vacio. En cualquier otro caso SHALL no emitirse ningun script (comportamiento actual).

#### Scenario: Umami activo y valido
- **GIVEN** Umami habilitado con script_url y website_id validos
- **WHEN** se renderiza una pagina publica
- **THEN** el HTML incluye el script con ambos atributos escapados

#### Scenario: Umami desactivado o incompleto
- **GIVEN** Umami deshabilitado o sin website_id/script valido
- **WHEN** se renderiza
- **THEN** el HTML no incluye ningun rastro del script
