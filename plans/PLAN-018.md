# PLAN-018 — SEO global ampliado (robots.txt, verificación, título, Umami)

- **Issue:** #60 (https://github.com/atareao/skribo/issues/60)
- **Change OpenSpec:** `openspec/changes/site-seo-global/` (deltas sobre `dynamic-config`, `sitemap-feeds`, `structured-data`, `admin-settings`)
- **Rama:** `feature/site-seo-global`
- **Estado:** OpenSpec redactado — pendiente de aprobación para TDD
- **Docs:** actualizar `docs/seo.md`

## Objetivo
Hacer editable desde Settings el SEO global: `robots.txt` propio, metas de verificación (Google/Bing), plantilla de título y cablear la inyección de Umami (ya configurable pero no inyectado). Retrocompatible: sin valores nuevos, salida pública idéntica.

## Estado actual (diagnóstico, verificado)
- `robots.txt` existe (`src/web.rs` ruta, `src/public/sitemap.rs:robots_txt`) pero **hardcoded** (`Allow: /` + Sitemap).
- Umami configurable (`umami.enabled/script_url/website_id` en `src/config/settings.rs` y `admin-ui/src/settings/catalog.ts`) pero **nunca se inyecta** en `templates/`.
- `<title>` hardcoded en `templates/base.html:6` (`{page_title} - {site_name}`); `resolve_seo` devuelve `page_title` y los handlers lo pasan sin plantilla configurable.
- Sin metas `google-site-verification` / `msvalidate.01`. No existe categoría/struct `seo` en settings.
- Settings dinámicos: `ArcSwap<RuntimeConfig>` + tabla `settings` (categorías, no secretos, PUT admin) + panel con pestañas y `catalog.ts`.

## Alcance
- **Settings** (categoría `seo`, no secretos): `seo.robots_txt`, `seo.google_site_verification`, `seo.bing_site_verification`, `seo.title_template` (default `{page_title} - {site_name}`).
- **robots.txt**: servir `seo.robots_txt` si no vacío (trim + newline final); si vacío, defecto actual.
- **Título**: `compose_title(template, page_title, site_name)` (placeholders `{page_title}`/`{site_name}`; fallback al defecto si plantilla vacía, sin ambos placeholders o con CR/LF; home = solo `site_name`); `base.html` emite `<title>{{ full_title }}</title>`.
- **Verificación**: metas condicionales en `base.html`; tokens inválidos (espacios, `<>"`, control) no se emiten.
- **Analytics**: inyectar Umami solo si `enabled` y `script_url` http/https válida y `website_id` no vacío; atributos escapados.
- **Panel**: `catalog.ts` (categoría SEO + 4 claves con label/tooltip) y textarea para `seo.robots_txt` en `Settings.tsx`.

## No-goals
- Otros proveedores (Plausible/GA) — follow-up. Preview SERP. Plantillas separadas por tipo de página.

## Metodología
Issue (#60) → change OpenSpec → spec (aprobada) → TDD RED→GREEN→REFACTOR → auditoría (`@rust-reviewer` + `@react-reviewer`) → `openspec archive` → PR a `development`. **Nota:** consolidar/archivar specs y hacer commit ANTES del merge (el archive mueve ficheros; no dejar copias sin archivar duplicadas).

## Tareas
1. RED: tests Rust (`compose_title`, robots, metas verificación, Umami inyectado/omitido, defaults/recarga `seo.*`, retrocompat) y frontend (catalogo + textarea). Rojos.
2. GREEN: `SeoSettings` + descriptores API + mapeo; `compose_title`/validadores; contextos handlers; `base.html`; `robots_txt`; panel. Gates verdes.
3. REFACTOR: helper único de contexto SEO en handlers.
4. Cierre: auditorías, `docs/seo.md`, `openspec archive` (commit antes del merge).

## Criterios de aceptación
- Sin settings SEO nuevos, salida pública idéntica (robots por defecto, mismo título, sin metas nuevas, sin script si Umami off).
- Con valores, robots/título/metas/script reflejan el override; recarga en caliente.
- Gates verdes: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run`, `npx tsc --noEmit`, `npm run lint`, `npm run build`.