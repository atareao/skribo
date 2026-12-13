# Tasks

## 1. RED — tests que fijan el comportamiento
- [x] 1.1 Rust unit (`src/public/seo.rs`): `compose_title` — defecto identico al actual, home sin duplicado, plantilla custom, invalidas (sin placeholders, CR/LF, vacia) caen al defecto.
- [x] 1.2 Rust integracion (`tests/public_ssr_seo_test.rs`): robots.txt defecto vs custom; metas verificacion (presente/ausente/invalida); Umami (activo valido emite script, desactivado/incompleto no); titulo con plantilla custom y defecto; retrocompat sin settings nuevos.
- [x] 1.3 Rust settings (`src/config/settings.rs`): defaults `seo.*` y recarga en caliente.
- [x] 1.4 Frontend: catalogo SEO (categoria + 4 claves con label/tooltip) y textarea para `seo.robots_txt`. `npx vitest run` → RED.

## 2. GREEN — implementacion minima
- [x] 2.1 `src/config/settings.rs`: `SeoSettings` (robots_txt, google/bing verification, title_template) en RuntimeConfig + carga desde `seo.*` + Debug.
- [x] 2.2 `src/api.rs`: descriptores de las 4 claves `seo.*` (no secretas) + `setting_value_for_key` + defaults en setup si aplica el patron existente.
- [x] 2.3 `src/public/seo.rs`: `compose_title` puro; constantes/validadores de token de verificacion y de URL Umami reutilizables.
- [x] 2.4 `src/public/handlers.rs`: contextos con `full_title` (compuesto), `google_site_verification`, `bing_site_verification`, `umami_script_url`/`umami_website_id` (solo si validos) en todos los renders publicos (home, detalle, listados, taxonomias, busqueda, 404).
- [x] 2.5 `templates/base.html`: `<title>{{ full_title }}</title>`; metas de verificacion y script Umami condicionales.
- [x] 2.6 `src/public/sitemap.rs`: `robots_txt` sirve custom si no vacio, defecto en caso contrario.
- [x] 2.7 `admin-ui`: `catalog.ts` (categoria SEO + SETTING_META) y textarea multinea para `seo.robots_txt` en `Settings.tsx`.
- [x] 2.8 Gates: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run`, `npx tsc --noEmit`, `npm run lint`, `npm run build`.

## 3. REFACTOR — limpieza
- [x] 3.1 Helper unico de contexto SEO en handlers (sin repetir el ensamblado en cada render).

## 4. Cierre
- [x] 4.1 Auditoria `@rust-reviewer` + `@react-reviewer`; resolver hallazgos.
- [x] 4.2 Actualizar `docs/seo.md` (seccion global).
- [x] 4.3 `openspec validate site-seo-global` y `openspec archive site-seo-global` (commit ANTES del merge: el archive mueve ficheros, no dejar copias sin archivar duplicadas).
