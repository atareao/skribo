# Spec Delta

## MODIFIED Requirements

### Requirement: Categorías de configuración
Los settings SHALL agruparse en categorías: `general`, `auth`, `mcp`, `media`, `matrix`, `valet`, `mastodon`, `opengist`, `umami`, `mail` y `seo`. La UI SHALL presentar pestañas por categoría.

#### Scenario: GET /api/admin/settings devuelve estructura por categorías
- **WHEN** se solicita la configuración completa
- **THEN** la respuesta agrupa settings por `category` con metadatos de cada uno

#### Scenario: Categoría SEO presente tras persistir un valor
- **GIVEN** se guarda `seo.title_template`
- **WHEN** se recarga la configuración
- **THEN** `RuntimeConfig.seo.title_template` refleja el valor (sin recargar el proceso)

## ADDED Requirements

### Requirement: Settings SEO globales
`RuntimeConfig` SHALL incluir `seo: SeoSettings` con campos `robots_txt`, `google_site_verification`, `bing_site_verification` y `title_template` (defecto `{page_title} - {site_name}`), ninguno secreto. SHALL cargarse desde la tabla `settings` (claves `seo.*`) con recarga en caliente.

#### Scenario: Defaults SEO
- **GIVEN** una BD sin claves `seo.*`
- **WHEN** arranca el servidor
- **THEN** `seo.title_template` es el defecto y el resto estan vacios
