# OpenSpec Change Proposal: Series-Episodes Refactor

## Intent

Transformar el modelo de datos actual plano (`posts` con 7 `post_type` discriminados) a un modelo jerárquico **Series → Episodios** con 3 tipos de serie (`post`, `podcast`, `show`), manteniendo compatibilidad total con URLs existentes, SEO, búsqueda unificada, comentarios federados (Mastodon) y página de contacto simple.

## Scope

### Incluido
- **Esquema BD**: Nuevas tablas `series`, `episodes`, `pages`, `comments`; FTS5 unificado `episodes_fts`; extensión `redirects` con `series_id` + `pattern`.
- **Migración**: SQLx migration única transaccional (UP/DOWN) que mapea los 7 `post_type` actuales al nuevo modelo.
- **Backend Rust**: Modelos, repositorios, handlers públicos SSR (MiniJinja), admin API REST (JSON), middleware redirects, utilidades (números de episodio, Markdown, JSON-LD, Mastodon).
- **Admin UI (React 19 + Ant Design v6)**: 9 páginas, 6 componentes clave, responsive Drawer/Sider, hooks y API client.
- **Página de contacto**: Opción A simple (honeypot, rate-limit, webhook/SMTP, template HTMX).
- **Comentarios + Federación**: CRUD en admin, hilos, estados, federación Mastodon (envío/recepción).
- **Tests**: Caracterización legacy + 10 nuevos tests RED/GREEN (Rust + frontend + migración).

### Excluido
- Cambios en autenticación (Pocket ID OIDC) — se mantiene `skribo_session` cookie.
- Cambios en despliegue/contenedores — binario único inmutable sigue igual.
- MCP (HTTP `/mcp` + `mcp-stdio`) — sin cambios.
- Umami analytics — sin cambios.

## Impact

### Archivos nuevos (~45)
- `migrations/20261216000000_series_episodes_refactor.up.sql` + `.down.sql`
- `src/models/{series,episode,page,comment,meta}.rs`
- `src/repositories/{series,episode,page,comment,redirect}_repo.rs`
- `src/handlers/public/{series,episode,page,search,contact,sitemap,feed}.rs`
- `src/handlers/admin/{series,episodes,pages,comments,redirects,settings}.rs`
- `src/middleware/redirect.rs`
- `src/utils/{episode_number,markdown,json_ld,mastodon}.rs`
- `src/events/comment.rs`
- `templates/{series,episode,contact}.html.j2` + actualizaciones base/index/search/sitemap/feeds
- `admin-ui/src/pages/{SeriesList,SeriesDetail,EpisodesList,EpisodeEditor,PagesList,PageEditor,CommentsDashboard,RedirectsList,Settings}.tsx`
- `admin-ui/src/components/{SeriesTypeSelector,EpisodeMetaForm,SeasonEpisodeTable,CommentThread,RedirectPatternBuilder,MarkdownEditor}.tsx`
- `admin-ui/src/api/{series,episodes,pages,comments,redirects,settings}.ts`
- `admin-ui/src/hooks/{useSeries,useEpisodes,useComments}.ts`
- `tests/{legacy_posts,legacy_admin_api,series_repo,episode_repo,episode_numbering,comment_repo,page_repo,redirect_middleware,contact_handler,migration,json_ld,sitemap_feeds}.rs`
- `admin-ui/src/**/*.test.tsx`
- `docs/{series-episodes-model,comments-federation,contact-page}.md`
- `docs/adr/001-series-episodes-model.md`

### Archivos eliminados
- `src/models/post.rs` (y relacionados `podcast_episode.rs`, `software_profile.rs`)
- `src/repositories/{post,podcast_episode,software_profile}_repo.rs`
- `src/handlers/public/post.rs` (handlers legacy)
- `admin-ui/src/pages/Posts*.tsx` (vistas legacy)
- Tablas BD: `posts`, `podcast_episodes`, `software_profiles` (tras migración)

### Breaking Changes
- **Esquema BD**: Incompatible con versión anterior — requiere migración obligatoria.
- **Rutas públicas**: Patrones cambian (ej: `/blog/<slug>/` → `/blog/<slug>/` se mantiene, pero `/tutorial/<slug>/` → `/<series_slug>/episodio/<slug>/`).
- **Admin API**: Endpoints `/api/admin/posts/*` → `/api/admin/series/*` + `/api/admin/episodes/*`.
- **Admin UI**: Navegación "Posts" → "Series" + "Episodios".

### Migración de Datos
- 0 datos en producción (usuario confirma "no estoy utilizando skribo").
- Migración UP transaccional, verificable con tests `migration.rs`.
- Rollback DOWN probado en tests.

## Acceptance Criteria

Ver [PLAN-001.md §11](PLAN-001.md#11-criterios-de-aceptacion-definition-of-done) — 12 criterios medibles incluyendo:
- Migración UP/DOWN idempotente
- `cargo test` + `cargo clippy -- -D warnings` + `cargo fmt --check` pasan
- Admin UI `npm run build` + `npx tsc --noEmit` + `npm test` pasan
- Binario release sirve todas las rutas públicas + admin
- Comentarios federados Mastodon (si configurado)
- Redirects con patterns por serie funcionan
- Documentación `docs/` actualizada

## Timeline

Estimación: **5-7 sesiones TDD** (módulos secuenciales §10 del plan).
- Sesión 1: Migración + Modelos + Repos + Tests caracterización
- Sesión 2: FTS5 + Search + Handlers públicos SSR
- Sesión 3: Redirects + Comentarios + Federación
- Sesión 4: Contacto + Sitemap/Feeds/JSON-LD
- Sesión 5: Admin API + Admin UI
- Sesión 6: Limpieza + Suite completa + Verificación E2E

## References

- Plan completo: `PLAN-001.md`
- Issue GitHub: `#<por-crear>`
- ADR: `docs/adr/001-series-episodes-model.md` (a crear tras aprobación)

## Recorte de alcance (2026-12-18)

Las fases 7–9 (Admin API, admin-ui y verificación final) y sus deltas de spec (`admin_api.md`, `admin_ui.md`) se movieron a un change nuevo: `openspec/changes/admin-api-ui-series-episodes/`. Este change queda limitado al slice público (fases 0–6), completo y verificado (766 passed / 0 failed en `cargo test`), y se archiva tras el merge del PR #84 a `development`.