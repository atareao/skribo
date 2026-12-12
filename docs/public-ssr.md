# Public SSR (public-ssr)

**Qué es:** La zona pública de Skribo se renderiza en servidor (SSR) con MiniJinja: home paginada, detalle de los 7 `post_type`, taxonomías, búsqueda y 404 renderizada. Es la mitad «solo lectura» del binario único; el panel `/admin` (SPA React) es la otra zona y no comparte este motor. Sin PHP ni Node en runtime: el HTML sale ya compuesto del binario.

**Ficheros implicados:** `src/public/handlers.rs` (rutas y handlers), `src/public/db.rs` (consultas de lectura), `src/public/templates.rs` (construcción del entorno MiniJinja), `src/web.rs` (`AppState.ui`), `templates/` (`base`, `home`, `detail`, `chapter`, `tutorial`, `podcast`, `software`, `taxonomy`, `search`, `404`), `static/css/main.css`, `static/js/public.js`.

**Cómo funciona:**
- El motor se construye una sola vez en `AppState.ui: Arc<Environment<'static>>` con **autoescape HTML activado** (`build_environment` en `templates.rs`). Todo dato interpolado se escapa por defecto; solo hay dos salidas explícitas con `|safe`: `post.content_html` y el bloque JSON-LD (ya escapado para contexto HTML, ver `docs/structured-data.md`).
- Las plantillas de `templates/` y los assets de `static/` se **incrustan en el binario** con rust-embed: no se leen ficheros del disco en runtime y el despliegue es un único artefacto inmutable.
- `static/` es Mobile-First y el JS propio (`static/js/public.js`) se mantiene **< 3 KB**: sin frameworks en la zona pública.
- Mapa de rutas públicas (todas con barra final, ver `docs/url-invariants.md`):

  | Ruta | Handler |
  |---|---|
  | `/` | `home` (paginada) |
  | `/post/{slug}/`, `/page/{slug}/`, `/note/{slug}/` | detalle por tipo |
  | `/tutorial/{slug}/`, `/tutorial/{slug}/{chapter}/` | índice y capítulo (orden `chapter_order`) |
  | `/podcast/{slug}/`, `/software/{slug}/` | detalle con metadatos 1:1 (`podcast_episodes` / `software_profiles`) |
  | `/category/{slug}/`, `/tag/{slug}/`, `/series/{slug}/` | taxonomías |
  | `/search/` | búsqueda |
  | `/static/{*path}` | assets embebidos |

- **Solo `published` + `public`**: todas las lecturas van por `db::get_published_public_*` sobre el `read_pool`. Un borrador, una contraseña o un slug inexistente resuelven a la **404 renderizada** con plantilla, nunca a un detalle vacío.
- `content_html` se renderiza **precompilado** (pipeline Markdown al guardar: comrak + syntect + ammonia). La zona pública nunca parsea Markdown por request; tras cambiar ese pipeline hay que ejecutar `skribo reindex`.

**Variables/Config:** Sin flags nuevos. Título, descripción, `site_url`, autor y posts por página vienen de la tabla `settings` (`general.site_title`, `general.site_description`, `general.site_url`, `general.author_name`, `general.posts_per_page`), recargados en caliente vía `ArcSwap<RuntimeConfig>`. Arranque: solo las `SKRIBO_*` documentadas en el AGENTS del repo.

**Cómo habilitar/desplegar:** Ningún paso extra: `cargo build --release` incrusta plantillas y estáticos. (El panel admin sí exige `npm run build` previo en `admin-ui/`; la zona pública no depende de él.) Verificar con `cargo run -- serve` y pedir `/`.

**Decisiones:**
- MiniJinja con autoescape siempre ON: la seguridad por defecto es «escapar salvo `|safe` explícito», y los dos `|safe` están justificados (HTML ya saneado al guardar; JSON-LD pre-escapado).
- Lecturas públicas exclusivamente por `read_pool` (16, read-only); el `write_pool` queda para mutaciones del admin.
- Una plantilla por superficie (home/detalle/taxonomía/404…) compartiendo `base.html`, para que el SEO on-page viva en un solo sitio.

**Follow-ups:** Panel admin completo (SPA) e integraciones/MCP en fases siguientes; la zona pública no cambia con ellas salvo nuevos `post_type` o superficies.
