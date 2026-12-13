# Proposal: SEO global ampliado

## Why
El SEO por contenido (#55) y las redirecciones (#57) estan mergeados. Queda el SEO **global**: `robots.txt` es hardcoded, Umami es configurable pero nunca se inyecta, el `<title>` es una concatenacion fija en plantilla, y no hay verificacion de buscadores. Todo ello deberia ser editable en `Settings` sin tocar codigo.

## What Changes
- **Settings**: nueva categoria `seo` (`SeoSettings` en `RuntimeConfig`, ninguno secreto): `seo.robots_txt`, `seo.google_site_verification`, `seo.bing_site_verification`, `seo.title_template` (default `{page_title} - {site_name}`).
- **robots.txt** (`src/public/sitemap.rs`): si `seo.robots_txt` no vacio (tras trim) se sirve tal cual (con newline final); si vacio, defecto actual generado.
- **Titulo**: helper puro `compose_title(template, page_title, site_name)` en `src/public/seo.rs`; handlers pasan el titulo ya compuesto; `templates/base.html` emite `<title>{{ full_title }}</title>`. Sin pagina (home): solo nombre del sitio (sin separador ni duplicado).
- **Verificacion**: metas condicionales en `base.html` (`google-site-verification`, `msvalidate.01`); valores invalidos (espacios, `<>"`, control) no se emiten.
- **Analytics**: inyeccion Umami en `base.html` si `enabled` y `script_url` es URL http/https valida y `website_id` no vacio; atributos escapados por autoescape.
- **Panel**: `CATEGORY_LABELS.seo = 'SEO'` + `SETTING_META` para las 4 claves; `robots_txt` multilinea (textarea) en `Settings.tsx`.

## Capabilities

### Modified Capabilities
- `dynamic-config`: nueva categoria `seo` en la lista de categorias.
- `sitemap-feeds`: `robots.txt` editable con fallback al defecto generado.

### Added Capabilities
- `structured-data`: plantilla de titulo configurable, metas de verificacion y scripts de analytics condicionales.
- `admin-settings`: campos SEO editables en el panel (catalogo + textarea).

## Impact
- `src/config/settings.rs`, `src/api.rs` (descriptores + `setting_value_for_key`), `src/public/seo.rs`, `src/public/handlers.rs` (contextos), `src/public/sitemap.rs`, `templates/base.html`, `admin-ui/src/settings/catalog.ts`, `admin-ui/src/pages/Settings.tsx` (+tests).
- Retrocompatible: sin valores SEO nuevos, salida publica identica (salvo posible correccion de duplicado en home si existiera).
- Docs: actualizar `docs/seo.md`.
