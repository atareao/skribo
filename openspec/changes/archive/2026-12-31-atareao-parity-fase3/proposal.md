# OpenSpec Change Proposal: atareao-parity-fase3

> Issue: #146 · Plan: plans/PLAN-048.md · Gap tools/tutoriales: #147 (fuera de alcance)

## Why

El sitio **real** de atareao.es (WordPress + `atareao-theme` v1.30.0 + plugin
`atareao-functionality` v1.33.1, accesible vía
`curl --resolve atareao.es:443:173.249.22.2`) no se parece a la referencia wprs
local contra la que se construyó la paridad (#143/#144/#145). El diff completo
(real-vs-skribo, capturas `/tmp/real-*.html` vs `/tmp/skribo-*.html`) se hizo en
la sesión 2026-12-30 y el usuario aprobó **paridad total** (opciones A–F = 1):

- **A** Listado por temporadas · **B** Tarjetas reales · **C** Dark por defecto +
  toggle · **D** Nav y footer reales · **E** Home real · **F** Detalle real.
- **G=2**: `/tools/` y `/tutoriales/` fuera → issue #147.

## Hallazgos que refinan el diff (verificados contra el real)

1. **Paginación dentro de temporada**: el real pagina **50/episodio-página** y
   la paginación dentro de temporada es `/podcast/page/{n}/?season={m}`
   (verificado: T8 = 102 episodios → `page/2?season=8`, `page/3?season=8`;
   T1 = 105 → 3 páginas). `/podcast/` = temporada actual (T9, 34 → 1 página).
   `rel=next` del head apuntan a `page/N` (artefacto SEO Framework).
2. **`/podcast/page/N/` fuera de rango = 200 vacío** («No se encontró nada») en
   el real — bug del tema que NO se replica (ver D2).
3. **Prev/next del real = por número** (badges 818/820 en #819 publicado 03-ago;
   835/837 en #836) — no por fecha. skribo #143 usa fecha → se cambia a
   número (temporada→número, sin-envolver).
4. **Canonical fijo** `/podcast/` en el real, incluso con `?season=N` y `page/N`.
5. **Datos** (ver `tasks.md` Fase 0): los seasons de skribo coinciden con el real
   para #1–859; hay 2 episodios de prueba publicados (#860 «Prueba podcast»,
   #861 «E2E episodio de prueba», season 1) que ensucian T1; y faltan los 2
   últimos episodios del real (#860 Dockge/Dockrs, #861 Ling-Harness, publicados
   en WP el 28-dic, posteriores a la copia de la BD). Además #819 tiene
   `published_at` 2026-12-28 en skribo vs 2026-08-03 en el real. **Esto son
   decisiones del usuario, no código de paridad** — se reportan, no se tocan sin
   aprobación.

## What Changes

### Fase 1 — Chrome del sitio (PR 1)

1. **Tema (C)**: `<html lang="es" data-theme="dark">` + script inline pre-paint
   que lee cookie/localStorage `atareao-theme` (default `dark`) + botón toggle en
   la cabecera. CSS: `static/css/site.css` y `static/css/podcast.css` ganan
   selectores explícitos `[data-theme="dark"]` / `[data-theme="light"]` (reemplazan
   sus bloques `prefers-color-scheme`; ganan por orden de enlace al CSS global).
   **`main.css`/global NO se toca** (invariante `seed v1 == FALLBACK_CSS`); su
   bloque `prefers-color-scheme` queda siempre sobrescrito por site.css.
2. **Nav (D)**: `nav` con iconos SVG + caja de búsqueda (form → `/search/?q=`,
   input `name="q"`) + items **Podcast, Blog, Contactar, Quién soy** (Tools y
   Tutoriales excluidos hasta #147; Aplicaciones sale del nav pero sigue como CTA
   de home). Estado activo por pathname (como hoy en `public.js`). Mantener
   hamburguesa móvil. JS propio total < 3 KB (regla del repo).
3. **Footer (D)**: 3 columnas reales — **legal** (icono CC BY →
   creativecommons.org/licenses/by/4.0/, «© 2010 – 2026», «Lorenzo Carbonell» →
   lorenzocarbonell.com, LinkedIn) · **Escucha** (RSS podcast anchor.fm, YouTube,
   iVoox, Spotify, Apple Podcasts) · **Sígueme** (RSS del sitio, Telegram, X,
   Mastodon, GitHub). Enlaces externos fijos (hardcode, como hoy). «RSS del
   sitio» → `/feed/` (nueva ruta, ver 5).
4. **Home (E)**: hero (h1 nombre del sitio + intro = `site_description` de
   settings) + CTAs **Podcast** → `/podcast/` y **Aplicaciones** →
   `/aplicaciones/` (Tutoriales excluido, #147) + sección «Lo último...» con las
   2 entradas publicadas más recientes renderizadas como tarjetas
   `podcast-card` (mismo markup que el listado). Fuera la fecha ISO cruda.
5. **Ruta `/feed/`**: `GET /feed/` sirve el mismo RSS que `/feed.xml`
   (preserva la URL WP para el footer y feeds externos).

### Fase 2 — Listado por temporadas + tarjetas (PR 2)

1. **Modelo de temporada (A)** para series de tipo `podcast`:
   - `/<slug>/` → temporada **más reciente** (mayor `season` con episodios
     publicados), orden **número DESC**.
   - `?season={n}` → episodios de esa temporada, número DESC.
   - **50 por página**; paginación dentro de temporada:
     `/<slug>/page/{p}/?season={n}` (ruta de 3 segmentos + query).
   - **Canonical siempre `/<slug>/`** (base), en todas las variantes.
   - Nav de temporadas: dropdown `<select>` (T_max…T_1, `onchange` navega),
     prev/next temporada (`?season=n±1`, deshabilitado en extremos) y
     «N episodios» (recuento de la temporada visible).
   - Cabecera: `<h1>Podcasts</h1>` + intro «El podcast de Linux y Open Source —
     Temporada {n}» (texto real; ¿hardcode o series description? → hardcode del
     texto real, la serie podcast es la del sitio).
2. **Tarjetas (B)**: `<article class="podcast-card" data-url="…">` con
   - thumb **150x150** (variante `-150x150.jpg` del fichero destacado si existe
     en disco; fallback a la URL actual 1200x1200; sin imagen → tarjeta solo
     texto, sin overlay),
   - **overlay con el nº de episodio** (`episode-number-overlay`),
   - título enlace, **fecha con día de semana** («lunes, 28 de diciembre de
     2026», español; sin `<time>` visible según el real — mantener `<time>`
     con datetime machine-readable + texto con día de semana),
   - extracto + **botón toggle-player** que muestra un contenedor de reproductor
     inline (`<audio>` con `meta.audio.url`, mismos controles mínimos que el
     detalle).
3. **URLs legacy (D2)**: `/<slug>/page/{p}/` **sin** `?season` y `?page={n}` →
   **301** a `/<slug>/` (el real da 200 vacío = bug; no se replica; 301 preserva
   cualquier enlace interno). La paginación plana 10/página (#144) queda
   **retirada** para series podcast (las series no-podcast conservan su
   comportamiento actual).
4. Tests: actualizar `podcast_parity_test` (10 tests: grid/paginación viejos →
   nuevo spec), `public_series_episode` (hrefs), nuevos tests de temporada.

### Fase 3 — Detalle de episodio (PR 3)

1. **Meta (F)**: sustituir «Temporada X · Episodio Y · Duración: H:MM:SS» por la
   línea real: `<time>` «jueves, 01 de octubre de 2026» (día de semana) · autor
   «atareao» (texto sin enlace — skribo no tiene ruta de autor; desviación
   anotada) · «**Duración:** HH:MM:SS» (cero inicial, sólo si `meta.audio`
   tiene duración) · enlace a comentarios con count.
2. **Reproductor (F)**: player custom en el detalle — `<audio preload="metadata">`
   + controles (play/pausa, barra de progreso clicable, tiempo actual/total,
   volumen), fuente `meta.audio.url` (mismo anchor.fm del real). JS vanilla
   compartido con el player inline de las tarjetas (módulo único en `public.js`,
   presupuesto < 3 KB total medido y reportado).
3. **Prev/next (F)**: nav rico «Anterior»/«Siguiente» con **badge de nº de
   episodio** + título + extracto; adyacencia **por número** (temporada→número,
   sin-envolver) — cambia el criterio de #143 (fecha → número); actualizar test
   dedicado. `rel=prev/next` se mantienen.
4. **Comentarios (F)**: fecha con día de semana + hora («sábado, 03 de octubre de
   2026 a las 12:46»); honeypot en el formulario (`atareao_comment_hp`-style,
   campo oculto `website`/`hp`); avatar de iniciales se mantiene (ya similar);
   gravatar y captcha **fuera** (sin infraestructura; la moderación + honeypot
   cubren el spam básico).
5. Imagen destacada del detalle: mantener 1200x1200 (el real sirve 1024; la
   variante mostrada es COSA de CSS — paridad visual por tamaño renderizado).

## Impact

### Specs afectadas
- `public_handlers` — ADDED: listado por temporadas, tarjetas, detalle paridad
  (meta/player/prev-next/comentarios), `/feed/`. MODIFIED: resolución del
  resolutor genérico para landings podcast (paginación plana → temporadas).
- `public-ssr` — ADDED: tema oscuro por defecto + toggle, chrome (nav/footer),
  home.

### Código afectado (lista, no edición)
- `src/public/handlers.rs` (landing podcast, page/N, feed, home),
  `src/public/seo.rs` (canonical fijo base), `src/content/episode_repo.rs`
  (vecinos por número ya existe `get_neighbors`; listado por temporada),
  `templates/{series,episode,home,base}.html`, `static/css/{site,podcast}.css`,
  `static/js/public.js`, `src/web.rs` (ruta `/feed/`).
- Tests: `tests/podcast_parity_test.rs`, `tests/public_series_episode.rs`,
  `tests/site_chrome_test.rs`, `tests/url_invariants_test.rs` (301 page/N),
  nuevos `tests/feed_route_test.rs` (o similar).

### Fuera de alcance
- `/tools/`, `/tutoriales/` (#147).
- Sincronización de contenido (episodios #860/#861 del real faltantes; fechas de
  #819; episodios de prueba) → decisiones del usuario, se reportan al cierre.
- Captcha de comentarios, gravatar, ruta de autor pública.
- admin-ui (sin cambios; el editor de episodios ya tiene season/number).