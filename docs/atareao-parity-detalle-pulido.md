# Paridad atareao.es — lote de pulido del detalle de episodio

**Qué es:** continuación post-fase-3 de la paridad visual con el sitio **real** de atareao.es. Tras comparar `/podcast/ia-local-o-ia-remota-exprime-ambas-al-maximo/` (skribo vs real) se aprobaron 9 puntos de pulido del **detalle de episodio**. PR #152 (lote) + PR #153 (fix del breadcrumb). Sin issue propio (continúa el #146 ya cerrado); sin change OpenSpec formal (lote interactivo).

**Ficheros implicados:**
- DB: `migrations/20261231000000_episode_views.{up,down}.sql` (`episodes.views INTEGER NOT NULL DEFAULT 0` + tabla `episode_view_log (episode_id, ip_hash, day)` UNIQUE + índice).
- Repo: `src/content/episode_repo.rs` (`record_view`).
- Handler: `src/public/handlers.rs` (`episode_detail_public` ahora `pub(crate)`; `record_view` best-effort; `percent_encode` + URLs de share; ctx `views`/`share_x`/`share_mastodon`/`share_telegram`).
- Templates: `templates/podcast.html` (reestructurado: article-card + header real), `templates/base.html` (sprite `#share` + botón `#back-to-top`).
- CSS: `static/css/podcast.css` (card `.podcast-single`, breadcrumb, views, share, comments-area/title, post-thumbnail 200×200), `static/css/site.css` (back-to-top + **code styling**: terminal + inline).
- JS: `static/js/public.js` (back-to-top + share nativo; **3004 B** < 3 KB).
- Tests: `tests/podcast_parity_test.rs` (+5 → 26).

**Cómo funciona:**
- **Views con dedup por IP/día**: en cada GET del detalle, `episode_detail_public` calcula `client_ip` (respeta `SKRIBO_TRUST_PROXY`) → `hash_ip(ip, site_url)` (SHA-256, nunca se guarda la IP en claro) + día UTC → `record_view` sobre el write_pool. `record_view` hace `INSERT OR IGNORE` en `episode_view_log`; **solo si** `rows_affected() > 0` (primera view del día para esa IP) suma `episodes.views += 1` y devuelve el contador vigente (SELECT en el mismo pool → visibilidad garantizada). Best-effort: si falla, `warn!` + `views = 0` y el span `atareao-views` se oculta (`{% if views and views > 0 %}`). No se añadió `views` al modelo `Episode` ni a `EPISODE_COLUMNS` (SELECT aparte, menos invasivo).
- **Header real** (orden del theme real): `h1` → views → `nav.entry-breadcrumb` (`breadcrumb-home` → `/podcast/` con el título de la serie; `podcast-season` → `/podcast/?season=N`, sólo si `season > 0`) → `entry-meta` (fase 3) → `entry-share` (X / Mastodon / Telegram + botón nativo). Las URLs de share se construyen en el handler con `percent_encode` propio (RFC 3986, UTF-8 byte a byte) porque MiniJinja no trae `url_encode`.
- **Cards**: el `<article class="episode-detail podcast-single">` es la card; `nav.post-navigation` y `div#comments.comments-area` pasaron a ser **hermanas** (fuera del article), como el real. `comments-area` lleva un `comments-title` real («N comentario(s) en "título"»). La imagen destacada se muestra 200×200 con float (`.podcast-single .post-thumbnail`).
- **Code styling** (en `site.css`, no en `main.css`): los bloques `<pre>` se ven como un **terminal Ubuntu** (fondo `#300a24`, barra de título con `::before`, los tres dots con `::after`) y el `code` inline (`:not(pre) > code`) usa una caja sutil tematizada con variables (`--color-background`, `--color-border`, `--color-text`, `--font-mono`), por lo que se adapta a `data-theme`. `site.css` se enlaza después que `main.css`, así que gana la cascade sin tocar la invariante del seed global.
- **Ir-arriba**: botón `#back-to-top` en `base.html` (tras el footer); `public.js` conmuta `.show` al pasar `scrollY > 400` y hace scroll suave al cliquear. El share nativo usa `navigator.share` con fallback a clipboard + toast.

**Decisiones y desviaciones:**
- **D3 = `site.css`** (no `main.css` + re-seed): evita tocar la invariante `test_seed_global_matches_fallback_css` (seed 'global' v1 == `FALLBACK_CSS`), reutiliza las variables de tema de `site.css` y aprovecha que carga después (gana la cascade). `main.css` queda intacto.
- **Colores de sintaxis omitidos**: el theme real pinta `.keyword`/`.string`/`.comment`…, pero el pipeline syntect de skribo (`SyntectAdapter::new(None)`) sólo emite spans `text plain`/`meta` (comprobado sobre las 30 episodios: cero token classes). Portar esos colores sería CSS muerto; el terminal + el color base cubren el aspecto. Si algún día se quiere highlighting real, toca el pipeline de Markdown (fuera de este lote).
- **JS budget**: `public.js` recortado a 3004 B (< 3 KB por fichero) recortando comentarios al mínimo; `player.js` (2751 B) intacto.
- **Bug del breadcrumb (fix #153)**: la plantilla usaba `series_slug`/`series_title` (variables planas inexistentes en el ctx) en vez del objeto anidado `series.slug`/`series.title` (convención de `episode.html`), así que el breadcrumb renderizaba `<a href="//"></a>` vacío. El test `>Podcast<` lo tapaba porque matcheaba el label «Podcast» de la nav de `base.html`; se reforzó a aserciones específicas del breadcrumb.

**Variables/Config:** ninguna nueva. Usa `general.site_url` (para `hash_ip` y canonical) y `SKRIBO_TRUST_PROXY` (ya existente) para la IP del cliente. **Go-live**: con proxy delante hará falta `SKRIBO_TRUST_PROXY=true`, si no `client_ip` verá la IP del proxy y el dedup de views agrupará a todos los visitantes.

**Cómo habilitar/desplegar:** la migración `20261231000000_episode_views` se aplica sola al arrancar (`sqlx::migrate!`). Plantillas y CSS/JS van incrustados (rust-embed); `admin-ui` no interviene. Desplegado el 2026-12-31 (backup `skribo-predeploy-20261231-092544.db`, prod PID 3566016 en `:18080`).

---

## Lote post-pulido — views junto a comentarios + TOC desplegable (PR #154)

**Qué es:** continuación menor del lote anterior (mismos días). Dos ajustes del detalle de episodio pedidos por el usuario:

- **Views junto al contador de comentarios**: el span `.atareao-views` (ojo + contador) se movió de su posición tras el `<h1>` (la del theme real) a dentro de `div.entry-meta`, justo después de `entry-comments`. **Desviación deliberada** respecto al real (que las pone tras el h1), por indicación del usuario; documentada en `templates/podcast.html` y fijada por un test de orden (`entry-comments` < `atareao-views` < `entry-share`).
- **TOC desplegable**: el pipeline de Markdown (`src/markdown.rs`) pasó de anteponer `<nav class="toc">` (siempre visible) a `<details class="toc">` **cerrado por defecto** con `<summary>Índice del contenido</summary>` — desplegable nativo, sin JS. El real de atareao.es no lleva TOC; el desplegable es el término medio (navegación en episodios largos sin ruido visual). CSS tematizado en `static/css/site.css` (sección «Tabla de contenidos»: flecha ▸ que rota 90º al abrir, `ul` sin bullets, indentación por nivel `.toc-level-N`).

**Obligatorio tras este cambio:** `skribo reindex` — recompila `content_html` desde `content_md` con el nuevo pipeline (`reindex_all` usa `render_markdown`). Sin el reindex, los episodios existentes siguen sirviendo el `<nav class="toc">` viejo. Aplicado en el deploy (3178 items).

**Ficheros implicados:** `src/markdown.rs` (wrapper TOC + `test_toc_is_collapsible_details`), `static/css/site.css` (sección TOC), `templates/podcast.html` (views movidas), `tests/podcast_parity_test.rs` (aserción de orden).

**Tests:** `test_toc_is_collapsible_details` (RED→GREEN) + aserción de orden en `detalle_podcast_header_lleva_views_breadcrumb_y_share`. Suite **791/791**, fmt+clippy limpios.

**Pendiente relacionado (issue #155):** la descripción SEO de las cards (`podcast-description`) sale vacía porque los 861 episodios publicados tienen `excerpt` y `seo_description` a `NULL` (el import WXR de `src/import/` no mapea esos postmeta). El usuario decidió hacer una **nueva importación WXR** que los mapee, más adelante. El slot de la card ya existe (`templates/series.html`); la meta del detalle ya hace `seo_description → excerpt → site_description`.

**Despliegue:** 2026-12-31 13:20 (backup `skribo-predeploy-20261231-131601.db`, reindex en fría y prod, prod PID **149008** en `:18080`, setsid).