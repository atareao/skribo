# SEO en Skribo

Skribo implementa SEO completo y editable a dos niveles: **global** (sitio) y **por contenido** (post/página/…).

## 1. SEO global (Settings → General)

| Campo | Clave settings | Uso |
|---|---|---|
| Título del sitio | `general.site_title` | `<title>`, `og:site_name`, fallback de meta/OG |
| Descripción del sitio | `general.site_description` | meta description fallback, `og:description` fallback |
| URL del sitio | `general.site_url` | Base para `canonical`, `sitemap.xml`, feeds, `og:url` |

Estos valores se editan en `/admin/settings` (pestaña General) y se recargan en caliente.

## 2. SEO por contenido (Editor → pestaña Ajustes → sección SEO)

Cada post/página/tutorial/… puede sobrescribir los valores derivados:

| Campo | JSON / BD | Derivado si vacío | Emitido en |
|---|---|---|---|
| Meta título | `meta_title` | `post.title` | `<title>`, `og:title`, `twitter:title` |
| Meta descripción | `meta_description` | `summary` → `site_description` | `<meta name="description">`, `og:description`, `twitter:description` |
| Canonical URL | `canonical_url` | `site_url + ruta` | `<link rel="canonical">`, `og:url` |
| OG título | `og_title` | `post.title` | `og:title`, `twitter:title` |
| OG descripción | `og_description` | `meta_description` → `summary` → `site_description` | `og:description`, `twitter:description` |
| OG imagen | `og_image_id` (FK `media_files`) | `featured_media_id` | `og:image`, `twitter:image` |
| No indexar | `robots_noindex` (0/1) | 0 (indexable) | `<meta name="robots" content="noindex, nofollow">` |
| Palabra clave objetivo | `focus_keyword` | — | Reservado (futuro scoring) |

**Precedencia:** override (campo relleno) → derivado (lógica actual). Sin overrides, el HTML es **idéntico** al anterior a esta feature.

## 3. Emisión en plantillas

- `templates/base.html`: `<title>`, meta description, canonical, `og:*`, `twitter:*`, `robots` (condicional).
- JSON-LD tipado por `post_type` (`src/public/seo.rs`): `Article`, `WebPage`, `HowTo`, `Chapter`, `PodcastEpisode`, `SoftwareApplication`, `NotePage`.

## 4. Sitemap y feeds

- `sitemap.xml` (índice + hijos por 10k URLs), `rss.xml`, `atom.xml`, podcast feed (`/podcast/feed.xml`).
- URLs absolutas, canonicalizadas con barra final.

## 5. Redirecciones (301/302)

Tabla `redirects` (sin UI aún, pendiente #2). Consultadas antes de 404; emiten 301/302/307/308.

## 6. API

- `GET/POST/PUT /api/admin/posts` incluye/acepta los 8 campos SEO.
- `AdminPostResponse` (flatten de `Post`) los devuelve en lecturas.

## 7. Migración

`migrations/0005_post_seo.sql` — columnas nullable + FK `og_image_id` + `robots_noindex DEFAULT 0 CHECK (0,1)`.

## 8. Tests

- Unit: `src/public/seo.rs` (precedencia, fallback, robots).
- Integración: `tests/public_ssr_seo_test.rs` (overrides HTTP, retrocompatibilidad).
- Editor: `admin-ui/src/pages/PostEditor.test.tsx` (render, contadores, payload, precarga, fallback).
