# Spec Delta

## ADDED Requirements

### Requirement: Campos SEO en el panel de ajustes
La pestana `SEO` de Settings SHALL mostrar `seo.robots_txt` (multilinea, textarea), `seo.google_site_verification`, `seo.bing_site_verification` y `seo.title_template`, con etiqueta y tooltip desde el catalogo (`catalog.ts`: entrada de categoria y `SETTING_META` para las 4 claves). Los valores SHALL persistirse via `PUT /api/admin/settings` como el resto de settings no secretos.

#### Scenario: Edición y guardado de robots.txt
- **GIVEN** el usuario en Settings, pestana SEO
- **WHEN** escribe el contenido de robots.txt y guarda
- **THEN** el valor se persiste y `GET /robots.txt` lo refleja sin reiniciar

#### Scenario: Ayuda de plantilla de título
- **GIVEN** el campo `seo.title_template`
- **WHEN** se muestra su tooltip
- **THEN** explica los placeholders `{page_title}` y `{site_name}` y el defecto
