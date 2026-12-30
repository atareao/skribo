# TDD Task Checklist: atareao-parity-fase3

> Issue: #146 · Plan: plans/PLAN-048.md · Gap tools/tutoriales: #147 (fuera).
> Estrategia: 3 PRs faseados a `development` (gitmoji, `gh pr merge --merge`,
> sin borrar ramas). Gates por PR: `cargo fmt --check` +
> `cargo clippy --all-targets -- -D warnings` + `cargo test` + deploy local
> (backup → build → fría `:18081` → restart `:18080` → verify → HANDOFF.md).

## Fase 0 — Reporte de datos (sin cambios en BD sin aprobación)
- [x] T0.1 Reportar al usuario (en el PR 1 o al cierre): episodios de prueba
  publicados #860/#861 (season 1) ensucian T1; faltan del real #860
  Dockge/Dockrs y #861 Ling-Harness (URLs 404 hasta re-sync); #819 con
  `published_at` 2026-12-28 (skribo) vs 2026-08-03 (real). **No tocar datos.**
  (2026-12-30: reportado; el usuario decidió obvialos — no se tocará sin aprobación nueva.)

## Fase 1 — Chrome del sitio (PR 1)
- [x] T1.1 RED: tests en `tests/site_chrome_test.rs` — `data-theme="dark"` en
  `<html>`, script de toggle presente, cookie/localStorage `atareao-theme`;
  nav real (iconos, buscador → `/search/?q=`, items Podcast/Blog/Contactar/
  Quién soy, sin Aplicaciones/Tools/Tutoriales); footer 3 columnas reales
  (legal CC BY + © 2010 – 2026 + lorenzocarbonell.com + LinkedIn; Escucha 5
  plataformas; Sígueme 5); home con hero + CTAs Podcast/Aplicaciones +
  «Lo último...» (2 tarjetas, sin fecha ISO).
- [x] T1.2 `templates/base.html`: `data-theme="dark"` + script inline pre-paint
  (cookie → localStorage → default dark) + botón toggle en cabecera; nav y
  footer con markup/columnas reales (iconos SVG inline).
- [x] T1.3 `static/css/site.css` + `podcast.css`: bloques explícitos
  `[data-theme="dark"]` (default) y `[data-theme="light"]` (paletas actuales);
  fuera `prefers-color-scheme` de esos dos ficheros. **`main.css`/global intacto
  (invariante seed v1 == FALLBACK_CSS).** Toggle: JS en `public.js`
  (persistencia cookie+localStorage, swap atributo, aria-pressed).
- [x] T1.4 `templates/home.html`: hero (h1 + `site_description`), CTAs,
  «Lo último...» con las 2 más recientes como tarjetas `podcast-card`
  (contexto del handler home: top-2 publicados).
- [x] T1.5 Ruta `GET /feed/` → mismo RSS que `/feed.xml` (`src/web.rs` +
  handler); test 200 + content-type. Actualizar `url_invariants` si aplica.
- [x] T1.6 Presupuesto JS: medir `public.js` (+toggle) < 3 KB; reportar.
- [x] T1.7 GREEN: suite completa + fmt + clippy; actualizar `site_chrome_test`
  (aserciones negativas de #145 siguen: sin /tools/ ni /tutoriales/).
- [x] T1.8 PR 1 → merge → deploy local → verify → HANDOFF.md.

## Fase 2 — Listado por temporadas + tarjetas (PR 2)
- [x] T2.1 RED: `tests/podcast_parity_test.rs` reescrito al nuevo spec:
  - `/podcast/` = temporada más reciente, número DESC, 50/página, canonical
    `/podcast/` fijo, nav de temporadas (dropdown T9…T1 + prev/next +
    «N episodios»), h1 «Podcasts» + intro «… — Temporada 9».
  - `?season=1` filtra; `page/2?season=N` pagina dentro de temporada;
    `page/N` sin season y `?page=N` → **301** `/podcast/`; fuera de rango → 301.
  - Tarjetas: `<article class="podcast-card" data-url>`, thumb 150x150 (fallback
    1200), overlay nº, fecha con día de semana («lunes, 28 de diciembre de
    2026»), extracto, botón toggle-player + contenedor `<audio>`.
  - Fixture con ≥ 60 episodios en 2 temporadas para probar 50/página + 2º página.
- [x] T2.2 Backend: `episode_repo` — listado por temporada (orden número DESC,
  limit 50/offset), temporada actual (max season publicado), vecinos de
  temporada (prev/next season), recuento por temporada. Handler landing
  podcast: parseo `?season`, `page/{p}` + season, 301 para
  `page/N` sin season / `?page=N` / fuera de rango. (2026-12-30: el canonical
  NO es base fijo — paridad real: base en `/<slug>/` y `?season=N`, propia en
  `/page/{p}/`; spec delta corregido.)
- [x] T2.3 Templates: `series.html` rama podcast — markup tarjetas real
  (`article.podcast-card`, `data-url`, `podcast-archive-layout`, thumb +
  overlay, `podcast-date` con día de semana, `podcast-description`,
  `toggle-player-btn` + `podcast-player-container`), nav de temporadas
  (`page-navigation`, `season-dropdown`, `season-info`), cabecera
  (`page-header` + `archive-intro`). Formatores: día de semana ES
  (`format_date_display` gana variante con día de semana).
- [x] T2.4 CSS: `podcast.css` — layout tarjeta real (imagen+info, overlay,
  toggle), nav de temporadas; fuera grid vertical 1/2/3 y paginación numerada
  vieja (solo rama podcast; otras series intactas).
- [x] T2.5 JS: toggle-player en `public.js` (aria-expanded, muestra contenedor;
  compartido con fase 3). (2026-12-30: el `<audio>` va inline en el HTML con
  `preload="metadata"` en vez de lazy-load por JS — más simple y dentro del budget de 3 KB.)
- [x] T2.6 Thumb 150: helper que deriva la variante `-150x150` de
  `featured_image_url` con existence-check en disco (fallback URL original);
  probar con `e854_sqr-150x150.jpg` (existe) y sin imagen.
- [x] T2.7 Actualizar `public_series_episode` (hrefs/paginación) y demás tests
  que asiertan 10/página o `page_numbers`.
- [x] T2.8 GREEN: suite + fmt + clippy; PR 2 → merge → deploy → verify → HANDOFF.

## Fase 3 — Detalle de episodio (PR 3)
- [ ] T3.1 RED: tests de detalle — meta real (time día de semana, autor
  «atareao», «Duración: 00:23:45» cero-inicial sólo si hay duración, count
  comentarios → #comments); player `<audio>` + controles; prev/next con badge
  nº + extracto y **adyacencia por número** (test que reproduzca el cruce
  número/fecha: el vecino por número, no por fecha); comentarios con
  «… a las HH:MM» + honeypot en el form.
- [ ] T3.2 Backend: vecinos por número (`get_neighbors` ya existe season→number;
  retirar uso de `get_neighbors_published` en detalle — o conservarla si la
  usan otros, revisar); contexto: duración HH:MM:SS desde `meta.audio.duration`
  (segundos), autor fijo «atareao», count comentarios.
- [ ] T3.3 `templates/episode.html` (+`podcast.html` si sigue en uso): meta
  real, player custom (markup `atareao-podcast-player`/controles), nav
  prev/next rico con `chapter-number-badge`, comentarios (fecha con hora,
  honeypot oculto en el form + validación server-side que rechace honeypot
  relleno).
- [ ] T3.4 JS player compartido (play/pausa, progreso, tiempo, volumen) en
  `public.js`; medir presupuesto < 3 KB total y reportar.
- [ ] T3.5 CSS detalle: meta, player, nav prev/next (badges), comentarios.
- [ ] T3.6 GREEN: suite + fmt + clippy; PR 3 → merge → deploy → verify → HANDOFF.

## Cierre
- [ ] C.1 `openspec validate` del change; archivar change + PLAN-048 → ARCHIVED.
- [ ] C.2 `docs/atareao-parity-fase3.md`; cerrar issue #146 manualmente
  (`gh issue close 146 --reason completed`); cerrar task list.
- [ ] C.3 Recordar al usuario (go-live): `site_url` → `https://atareao.es`;
  decisions de datos de T0.1; #147 pendiente.