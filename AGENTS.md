# AGENTS.md — Skribo

CMS monousuario, binario único en Rust, despliegue soportado: contenedor inmutable.
Sustituye una instalación WordPress preservando URLs y SEO (requisito duro).

## Comandos
- Dev servidor: `cargo run -- serve`
- Release: `cargo build --release`
- **admin-ui ANTES del embed**: `cd admin-ui && npm ci && npm run build` → `admin-ui/dist`.
  `rust-embed` incrusta ese `dist`; sin él el binario sirve el panel vacío. Orden release:
  admin-ui → `cargo build --release`.
- Tests: `cargo test` · uno solo: `cargo test <nombre>`
- Backend lint/fmt: `cargo clippy -- -D warnings` · `cargo fmt --check`
- Frontend: `npx tsc --noEmit` + lint (ver reglas globales)
- Otros subcomandos CLI: `reindex`, `backup --output <ruta>`, `migrate ...`, `check`,
  `reset-auth`, `mcp-stdio`, `sync-mastodon`
- `Justfile` es el task runner: mira sus recetas antes de inventar comandos.

## Arquitectura (no evidente por los nombres de fichero)
- Dos zonas en el mismo binario: **público SSR** (MiniJinja, Mobile-First, JS propio
  < 3 KB, sin React) y **/admin** (SPA React 19 + Ant Design v6). `templates/`,
  `static/` y `admin-ui/dist` se incrustan. Sin PHP ni Node en runtime.
- **Cero ficheros de configuración**: solo las env de arranque `SKRIBO_*`
  (`HOST`, `PORT`, `DB_PATH`, `MEDIA_DIR`, `LOG_LEVEL`, `LOG_FORMAT`, `TRUST_PROXY`).
  NO añadas flags/env/ficheros nuevos: el resto de config vive en la tabla `settings`
  y se recarga en caliente vía `ArcSwap<RuntimeConfig>`.
- Una única tabla `posts` con discriminador `post_type` (7 tipos). Slugs únicos por tipo
  con índices parciales; los capítulos son `UNIQUE(tutorial_id, slug)`.
- Metadatos 1:1 en `podcast_episodes` y `software_profiles`.

## Datos / SQLite
- WAL. `read_pool` (16, read_only) para lecturas públicas; `write_pool` (máx. 1) para
  mutaciones. Toda escritura va por el write_pool; no metas escrituras en el read_pool.
- `content_html` se **precompila al guardar** (comrak + syntect + ammonia, con
  `{{gist:ID}}`, TOC y saneado). No renderices Markdown en cada request.
  Tras cambiar el pipeline de Markdown: `skribo reindex`.
- FTS5 con `tokenize = 'unicode61 remove_diacritics 2'`; mantén `posts_fts` sincronizado.
- Migraciones embebidas con sqlx; no edites el esquema a mano.
- Secretos (`is_secret = 1`) nunca se devuelven en claro: la API responde
  `{"has_value":true,"masked":"•••"}` y conserva el valor previo si el formulario
  se guarda sin tocar el campo enmascarado.

## Rutas / SEO (invariantes)
- Las rutas públicas terminan en `/`; un middleware 301 normaliza las que no
  (excluye `/api/*`, `/admin*` y ficheros con extensión).
- Antes de un 404, consulta `redirects` y emite 301/302/307/308.
- `sitemap.xml` es un índice cacheado en RAM y dividido; feeds RSS/Atom y de podcast
  separados; JSON-LD tipado por `post_type`.

## Integraciones
- Pocket ID (OIDC PKCE) protege `/admin`; cookie firmada `skribo_session`.
  Setup Wizard en `/admin/setup` con BD vacía; `skribo reset-auth` lo reactiva.
- Bus de eventos async → Matrix y Valet. Mastodon sincroniza comentarios federados.
  OpenGist vía `{{gist:ID}}`. Umami sin cookies.
- MCP nativo en dos transportes: HTTP `/mcp` (Bearer) y `skribo mcp-stdio`.

## Convenciones del repo
- Aplican las reglas globales de `~/.config/opencode/AGENTS.md` (OpenSpec + TDD,
  gitflow con gitmoji, issue por feature, `plans/PLAN-NNN.md`, `docs/<feature>.md`).
- Panel admin Mobile-First: `Drawer` en < 768px, `Sider` en escritorio.
- Dev local: lanzar SIEMPRE el backend con el set completo SKRIBO_* (incl. SKRIBO_DB_PATH/SKRIBO_MEDIA_DIR a una BD sembrada fuera de /tmp); OIDC vive en la tabla settings (Setup Wizard), no en env; settings vacía = 'oidc_issuer vacío'.
