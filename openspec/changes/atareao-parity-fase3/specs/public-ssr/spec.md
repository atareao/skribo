# public-ssr delta — atareao-parity-fase3

## ADDED Requirements

### Requirement: Tema del sitio — oscuro por defecto con toggle

El SSR público SHALL usar tema oscuro por defecto con conmutador manual, con
paridad del sitio real:

- `<html>` SHALL llevar `data-theme="dark"` por defecto.
- Un script inline en `<head>` (ejecutado antes del paint) SHALL resolver el
  tema así: cookie `atareao-theme` → localStorage `atareao-theme` → default
  `dark`, y SHALL aplicar el resultado al atributo `data-theme`.
- La cabecera SHALL incluir un botón de toggle que SHALL conmutar
  `dark`/`light`, persistir la elección en cookie y localStorage, y exponer
  estado accesible (`aria-pressed` o equivalente).
- Los CSS estáticos del sitio (`static/css/site.css`, `static/css/podcast.css`)
  SHALL definir paletas explícitas para `[data-theme="dark"]` y
  `[data-theme="light"]`, de modo que ganen por orden de enlace al CSS global
  servido desde settings. El CSS global (`main.css`, seed v1 de la tabla
  `settings`) SHALL quedar intacto (invariante `seed v1 == FALLBACK_CSS`).

#### Scenario: Default oscuro sin preferencia guardada
- **GIVEN** una petición sin cookie `atareao-theme`
- **WHEN** se renderiza cualquier página pública
- **THEN** el HTML incluye `data-theme="dark"` y el script de resolución de
  tema en `<head>`

#### Scenario: Preferencia guardada se respeta
- **GIVEN** una petición con cookie `atareao-theme=light`
- **WHEN** se renderiza una página pública
- **THEN** el script de `<head>` aplica `light` (el HTML emite `data-theme="dark"`
  como default estático; el script lo corrige antes del paint)

### Requirement: Chrome del sitio — navegación y pie

Todas las páginas públicas SHALL compartir cabecera y pie con paridad del
sitio real:

- **Nav**: caja de búsqueda desplegable (form `GET /search/` con input
  `name="q"`) + items con icono SVG: **Podcast, Blog, Contactar, Quién soy**.
  El item de la sección actual SHALL marcarse como activo. **Tools y
  Tutoriales SHALL estar excluidos** hasta que existan sus secciones (issue
  #147); Aplicaciones SHALL estar fuera del nav (sigue siendo CTA de home).
  En móvil SHALL colapsar (hamburguesa) con `aria-expanded`.
- **Pie** (`footer.site-footer`), 3 columnas:
  - **legal**: icono CC BY → `creativecommons.org/licenses/by/4.0/`,
    «© 2010 – 2026», «Lorenzo Carbonell» → `lorenzocarbonell.com`, LinkedIn →
    `linkedin.com/in/lorenzocarbonell/`.
  - **Escucha**: RSS podcast (`anchor.fm/s/5a5b39c/podcast/rss`), YouTube,
    iVoox, Spotify, Apple Podcasts.
  - **Sígueme**: RSS del sitio (`/feed/`), Telegram, X, Mastodon, GitHub.

El JS propio total del sitio (`static/js/public.js`) SHALL permanecer por
debajo de 3 KB.

#### Scenario: Nav sin secciones inexistentes
- **WHEN** se renderiza cualquier página pública
- **THEN** el nav contiene Podcast, Blog, Contactar y Quién soy
- **AND** no contiene enlaces a `/tools/` ni `/tutoriales/`

#### Scenario: Footer con columnas reales
- **WHEN** se renderiza cualquier página pública
- **THEN** el pie incluye las columnas legal (CC BY + © 2010 – 2026 +
  lorenzocarbonell.com + LinkedIn), Escucha (5 plataformas) y Sígueme (5
  canales), y el enlace de RSS del sitio apunta a `/feed/`

### Requirement: Home del sitio

La home (`GET /`) SHALL renderizar, con paridad del sitio real:

- **Hero**: h1 con el nombre del sitio + párrafo de introducción
  (`general.site_description` de settings).
- **CTAs**: botones **Podcast** → `/podcast/` y **Aplicaciones** →
  `/aplicaciones/`. El CTA **Tutoriales SHALL estar excluido** hasta que exista
  la sección (issue #147).
- **«Lo último...»**: las 2 entradas publicadas más recientes (cualquier
  serie/tipo con publicación) renderizadas como tarjetas `podcast-card`
  (mismo markup que el listado podcast). No SHALL mostrarse fechas ISO crudas.

#### Scenario: Home con hero, CTAs y lo último
- **GIVEN** el sitio con episodios publicados
- **WHEN** se pide `GET /`
- **THEN** la respuesta incluye el h1 del sitio, la intro, los CTAs a
  `/podcast/` y `/aplicaciones/`, y una sección «Lo último...» con 2 tarjetas
- **AND** no incluye enlaces a `/tutoriales/`
- **AND** no incluye fechas en formato ISO 8601 visibles