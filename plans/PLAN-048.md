# PLAN-048 — atareao-parity-fase3

## Resumen

Paridad visual total con el sitio **real** de atareao.es (WordPress +
atareao-theme v1.30.0, verificable vía `curl --resolve atareao.es:443:173.249.22.2`),
que difiere de la referencia wprs local usada en #143/#144/#145. Alcance
aprobado por el usuario (A–F = 1): listado por temporadas, tarjetas reales,
dark por defecto + toggle, nav/footer reales, home real y detalle real
(meta + player + prev/next por número + comentarios). `/tools/` y `/tutoriales/`
fuera (issue #147).

## Decisiones

- **D1 Modelo de listado** (real, verificado): temporada por defecto (la más
  reciente), `?season=N`, **50/página**, paginación dentro de temporada
  `/podcast/page/{p}/?season={n}`, **canonical fijo `/<slug>/`**, nav de
  temporadas (dropdown + prev/next + «N episodios»). Orden número DESC.
- **D2 URLs legacy**: `page/{p}` sin season, `?page=N` y fuera de rango →
  **301** a la base (el real devuelve 200 vacío — bug del tema, no se replica).
  Paginación plana 10/página retirada solo para series podcast.
- **D3 Tema**: `data-theme="dark"` default + script pre-paint
  (cookie/localStorage `atareao-theme`) + toggle en cabecera. Paletas
  explícitas `[data-theme]` en `site.css`/`podcast.css` (ganan por orden de
  enlace al CSS global). **`main.css`/global intacto** (invariante seed v1 ==
  FALLBACK_CSS).
- **D4 Nav/footer reales**: nav iconos + búsqueda (`/search/?q=`) + Podcast/
  Blog/Contactar/Quién soy (Tools/Tutoriales excluidos → #147; Aplicaciones
  fuera del nav). Footer 3 columnas: legal (CC BY, © 2010 – 2026,
  lorenzocarbonell.com, LinkedIn) / Escucha (anchor.fm, YouTube, iVoox,
  Spotify, Apple) / Sígueme (`/feed/`, Telegram, X, Mastodon, GitHub).
- **D5 Home**: hero (h1 + `site_description`) + CTAs Podcast/Aplicaciones +
  «Lo último...» (2 tarjetas `podcast-card`). Fuera fecha ISO.
- **D6 Detalle**: meta real (time día de semana, autor «atareao» texto plano,
  Duración HH:MM:SS cero-inicial si hay `meta.audio.duration`, count
  comentarios), player custom (`meta.audio.url`, controles play/progreso/tiempo/
  volumen, JS compartido con el toggle-player de tarjetas), prev/next con
  badge nº + extracto **por número** (cambia el criterio de #143: fecha →
  número; evidencia real: badges 818/820 y 835/837), comentarios con hora +
  honeypot. Fuera: captcha, gravatar, ruta de autor.
- **D7 Tarjetas**: thumb 150x150 (variante `-150x150` con existence-check,
  fallback 1200) + overlay nº episodio + fecha día de semana ES + extracto +
  toggle-player inline. Sin imagen → solo texto sin overlay.
- **D8 `/feed/`**: nueva ruta → mismo RSS que `/feed.xml` (URL del footer real).
- **D9 JS budget**: `public.js` total < 3 KB (toggle + player vanilla); medir
  y reportar en cada PR.
- **D10 Datos (NO tocar sin aprobación del usuario)**: episodios de prueba
  publicados #860/#861 (season 1) ensucian T1; faltan #860 Dockge/Dockrs y
  #861 Ling-Harness del real (404 hasta re-sync WXR); #819 `published_at`
  2026-12-28 (skribo) vs 2026-08-03 (real). Se reportan, decisions del usuario.

## Fases (PRs a `development`)

1. **PR 1 — Chrome**: tema (D3), nav/footer (D4), home (D5), `/feed/` (D8).
2. **PR 2 — Listado**: temporadas + 50/página + nav temporadas + 301 legacy
   (D1, D2) + tarjetas (D7).
3. **PR 3 — Detalle**: meta, player, prev/next por número, comentarios
   (D6).

Cada PR: TDD red-green, gates (`cargo fmt --check`, `cargo clippy --all-targets
-D warnings`, `cargo test`), deploy local (backup → build → fría `:18081` →
restart `:18080` → verify), `HANDOFF.md` actualizado.

## Criterios de aceptación

- `/podcast/` = temporada más reciente (número DESC, 50/página), canonical
  fijo, nav de temporadas operativo; `?season=N` y `page/{p}?season={n}`
  funcionan; legacy `page/{p}` sin season y `?page=N` → 301.
- Tarjetas con markup real (thumb 150 + overlay nº + fecha día de semana +
  toggle-player).
- Tema oscuro por defecto + toggle persistente; `main.css` intacto
  (`test_seed_global_matches_fallback_css` verde).
- Nav/footer/home con paridad real (sin Tools/Tutoriales/Aplicaciones-en-nav).
- Detalle con meta real, player funcional, prev/next por número con badges y
  comentarios con hora + honeypot.
- `/feed/` 200 = `/feed.xml`.
- `public.js` < 3 KB (medido).
- Suite completa verde; `openspec validate` OK.