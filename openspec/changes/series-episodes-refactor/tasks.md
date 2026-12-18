# TDD Task Checklist: Series-Episodes Refactor

## Phase 0: Legacy Characterization (Pre-TDD)

- [ ] **T0.1** Write `tests/legacy_posts.rs` — snapshot tests for current `posts` queries (7 post_types, FTS, redirects)
- [ ] **T0.2** Write `tests/legacy_admin_api.rs` — snapshot tests for current admin endpoints
- [ ] **T0.3** Run `cargo test` → verify all GREEN (baseline)

## Phase 1: Database Migration + Models + Repos

### 1.1 Migration
- [x] **T1.1** Create `migrations/20261216000000_series_episodes_refactor.up.sql` per spec
- [x] **T1.2** Create `.down.sql` rollback
- [x] **T1.3** Write `tests/migration.rs`:
  - [ ] Apply UP → verify table counts, indexes, FTS triggers
  - [ ] Verify data mapping per spec (§2.1 PLAN)
  - [ ] Apply DOWN → verify legacy schema restored exactly
- [x] **T1.4** Run `cargo test migration` → RED → GREEN

### 1.2 Models
- [x] **T1.5** Create `src/models/series.rs` (`Series`, `SeriesType`, `SeriesStatus`)
- [x] **T1.6** Create `src/models/episode.rs` (`Episode`, `EpisodeStatus`, `EpisodeMeta` + sub-structs)
- [x] **T1.7** Create `src/models/page.rs` (`Page`, `PageStatus`)
- [x] **T1.8** Create `src/models/comment.rs` (`Comment`, `CommentStatus`, `CommentThread`)
- [x] **T1.9** Create `src/models/meta.rs` (re-exports + serde helpers)
- [x] **T1.10** Write `tests/series_repo.rs` (CRUD, list_by_type, find_by_slug)
- [x] **T1.11** Write `tests/episode_repo.rs` (CRUD, find_by_number, find_by_slug, FTS search)
- [x] **T1.12** Write `tests/episode_numbering.rs` (auto-number, concurrency, season default)
- [x] **T1.13** Write `tests/page_repo.rs` (CRUD, slug global unique)
- [x] **T1.14** Write `tests/comment_repo.rs` (thread, status transitions, mastodon fields)
- [x] **T1.15** Run model/repo tests → RED → GREEN → REFACTOR

### 1.3 Repositories
- [x] **T1.16** Implement `SeriesRepo` (sqlx queries + `ArcSwap<RuntimeConfig>` for settings)
- [x] **T1.17** Implement `EpisodeRepo` (incl. `search_fts`, `next_number`)
- [x] **T1.18** Implement `PageRepo`
- [x] **T1.19** Implement `CommentRepo` (incl. `get_thread` recursive CTE)
- [x] **T1.20** Implement `RedirectRepo` (with pattern resolution helper)
- [x] **T1.21** Run all repo tests → GREEN

## Phase 2: FTS5 + Search Handler

- [x] **T2.1** Verify `episodes_fts` triggers fire on episode CRUD (integration test)
- [x] **T2.2** Implement `EpisodeRepo::search_fts(query, offset, limit)` → `Paginated<EpisodeWithSeries>`
- [x] **T2.3** Write `tests/search_fts.rs` (unified results, highlight, pagination)
- [x] **T2.4** Implement `search` handler (public SSR)
- [x] **T2.5** Create `templates/search.html.j2` (results + pagination + highlight)
- [x] **T2.6** Run search tests → RED → GREEN

## Phase 3: Public SSR Handlers (Series, Episodes, Pages)

### 3.1 Series & Episode Detail
- [x] **T3.1** Implement `series_detail` handler (intro + paginated episodes)
- [x] **T3.2** Implement `episode_detail` handler (slug OR number resolution)
- [x] **T3.3** Create `templates/series.html.j2` (intro + episode list grouped by season)
- [x] **T3.4** Create `templates/episode.html.j2` (content + JSON-LD + comments + form)
- [x] **T3.5** Implement `page_detail` handler
- [x] **T3.7** Write integration tests for each handler (HTML snapshot + JSON-LD validation)

### 3.2 Home, Sitemap, Feeds
- [x] **T3.8** Update `index` handler (latest 10 cross-series episodes)
- [x] **T3.9** Implement `sitemap_index`, `sitemap_series` handlers
- [x] **T3.10** Implement `rss_feed`, `atom_feed`, `podcast_feed` handlers
- [x] **T3.11** Update templates: `sitemap.xml.j2`, `rss.xml.j2`, `podcast.xml.j2`
- [x] **T3.12** Write `tests/sitemap_feeds.rs` (XML structure, all content types included)

### 3.3 JSON-LD Generation
- [x] **T3.13** Create `src/utils/json_ld.rs` (`generate_json_ld(series, episode) -> String`)
- [x] **T3.14** Write `tests/json_ld.rs` (BlogPosting, PodcastEpisode, VideoObject, SoftwareApplication)
- [x] **T3.15** Integrate into `episode_detail` template

## Phase 4: Redirects Middleware

- [x] **T4.1** Implement `RedirectMiddleware` (priority: series-specific → global → trailing slash)
- [x] **T4.2** Implement pattern resolution (`{number}`, `{slug}`, `{season}`, `{series_slug}`)
- [x] **T4.3** Write `tests/redirect_middleware.rs` (all scenarios from spec)
- [x] **T4.4** Register middleware in router (before 404)
- [x] **T4.5** Run tests → RED → GREEN

Notas de implementación (2026-12-17):

- Alineación con la spec: el escenario "Pattern con season" usa `to_path="/blog/{slug}/"` coherente con los 4 placeholders soportados (`{number}`, `{slug}`, `{season}`, `{series_slug}`). El test `test_pattern_with_season` (`tests/redirect_middleware.rs`) ya cubre la captura de `{season}`+`{number}` y la resolución DB de `{slug}` vía el episodio correspondiente. No hay desviación; la spec se ajusta al conjunto definido de placeholders.
- El middleware se registró en `src/web.rs` tras `trailing_slash_middleware`, con exenciones de `/api*`, `/admin*`, `/mcp` (configurable), `/health` y ficheros con extensión (`is_exempt_with_mcp`). El `public_fallback` se mantiene como última defensa con resolución DB-aware antes del 404, cumpliendo la invariante de nunca 404 sin consultar redirects.

## Phase 5: Comments + Mastodon Federation

- [x] **T5.1** Implement `CommentRepo` (thread CTE, status transitions)
- [x] **T5.2** Implement comment handlers (public: form submit; admin: approve/spam/reply/delete)
- [x] **T5.3** Create `src/events/comment.rs` (`Event::CommentCreated/Approved`)
- [x] **T5.4** Implement `federate_comment_to_mastodon` handler (ActivityPub Create/Note)
- [x] **T5.5** Update inbox handler for `Create/Note` → `CommentRepo::create_from_activitypub`
- [x] **T5.6** Write `tests/comment_federation.rs` (local approve → federate, inbound → create)
- [x] **T5.7** Integrate comment thread in `episode.html.j2` + `series.html.j2` (intro)

## Phase 6: Contact Page

- [x] **T6.1** Implement `contact_get` + `contact_post` handlers
- [x] **T6.2** Create `templates/contact.html.j2` (HTMX form + honeypot)
- [x] **T6.3** Implement rate-limiter (DashMap + TTL)
- [x] **T6.4** Implement webhook sender + SMTP sender (lettre)
- [x] **T6.5** Write `tests/contact_handler.rs` (honeypot, rate-limit, webhook, SMTP, validation)
- [x] **T6.6** Run tests → RED → GREEN

## Phase 7: Admin API

- [ ] **T7.1** Implement Series endpoints (CRUD + reorder)
- [ ] **T7.2** Implement Episodes endpoints (CRUD + publish + reorder)
- [ ] **T7.3** Implement Pages endpoints (CRUD)
- [ ] **T7.4** Implement Comments endpoints (list, approve, spam, reply, delete)
- [ ] **T7.5** Implement Redirects endpoints (CRUD with pattern)
- [ ] **T7.6** Implement Settings endpoints (GET/PUT, secrets masked)
- [ ] **T7.7** Write `tests/admin_api.rs` (all endpoints, auth, validation)
- [ ] **T7.8** Run tests → RED → GREEN

## Phase 8: Admin UI (React 19 + Ant Design v6)

### 8.1 Infrastructure
- [ ] **T8.1** Create API client (`admin-ui/src/api/*.ts`) with React Query hooks
- [ ] **T8.2** Create hooks (`useSeries`, `useEpisodes`, `useComments`, etc.)
- [ ] **T8.3** Configure React Router v6 routes (Drawer/Sider responsive)

### 8.2 Pages
- [ ] **T8.4** `SeriesList` (Table/List, filters, pagination, create Drawer/Modal)
- [ ] **T8.5** `SeriesDetail` (Tabs: General, Intro, Episodios, SEO, Comentarios)
- [ ] **T8.6** `EpisodesList` (SeasonEpisodeTable, drag-drop reorder, inline status)
- [ ] **T8.7** `EpisodeEditor` (Tabs: Contenido, Metadatos, SEO, Publicación)
- [ ] **T8.8** `PagesList` + `PageEditor`
- [ ] **T8.9** `CommentsDashboard` (global filters, bulk actions, thread modal)
- [ ] **T8.10** `RedirectsList` + Editor (RedirectPatternBuilder)
- [ ] **T8.11** `SettingsForm` (sections, masked secrets)

### 8.3 Components
- [ ] **T8.12** `SeriesTypeSelector` (radio → changes visible meta fields)
- [ ] **T8.13** `EpisodeMetaForm` (dynamic per type: Audio/Video/Software + Gist + TOC + Custom)
- [ ] **T8.14** `MarkdownEditor` (textarea + preview + toolbar)
- [ ] **T8.15** `SeasonEpisodeTable` (grouped, drag-drop, virtualized)
- [ ] **T8.16** `CommentThread` (tree view, reply forms)
- [ ] **T8.17** `RedirectPatternBuilder` (placeholder helper + live preview)
- [ ] **T8.18** Responsive: Drawer (<768px) / Sider+Modal (≥768px)

### 8.4 Tests & Build
- [ ] **T8.19** Write vitest tests for key components (render, interactions, validation)
- [ ] **T8.20** Run `npm run build` + `npx tsc --noEmit` + `npm test` → all pass

## Phase 9: Final Verification

- [ ] **T9.1** `cargo clippy -- -D warnings` → 0 warnings
- [ ] **T9.2** `cargo fmt --check` → pass
- [ ] **T9.3** `cargo test` (all) → 100% pass
- [ ] **T9.4** `cargo build --release` → binary runs
- [ ] **T9.5** Manual E2E verification (all acceptance criteria §11 PLAN):
  - [ ] `/` → index
  - [ ] `/blog/`, `/blog/post-slug/` → SSR
  - [ ] `/podcast/atareao/episodio/42/` → number-based
  - [ ] `/docker/episodio/01-intro/` → slug-based
  - [ ] `/contacto/` GET/POST → webhook/SMTP
  - [ ] `/buscar/?q=docker` → FTS results
  - [ ] `/sitemap.xml`, `/feed.xml`, `/podcast/atareao.xml` → valid
  - [ ] `/admin` → SPA loads, CRUD works
  - [ ] Comments: approve → federate (if configured)
  - [ ] Redirects: pattern `{number}` → `{slug}` works
- [ ] **T9.6** Update docs: `docs/series-episodes-model.md`, `docs/comments-federation.md`, `docs/contact-page.md`, `docs/adr/001-series-episodes-model.md`
- [ ] **T9.7** Create GitHub Issue, link to PR
- [ ] **T9.8** Archive plan: `mv PLAN-001.md plans/PLAN-001-ARCHIVED.md`

---

## Task Dependencies (Critical Path)

```
T0.1-T0.3 (Legacy) 
  → T1.1-T1.4 (Migration) 
    → T1.5-T1.21 (Models + Repos) 
      → T2.1-T2.6 (FTS + Search)
      → T3.1-T3.15 (Public SSR + JSON-LD + Sitemap/Feeds)
      → T4.1-T4.5 (Redirects)
      → T5.1-T5.7 (Comments + Federation)
      → T6.1-T6.6 (Contact)
      → T7.1-T7.8 (Admin API)
        → T8.1-T8.20 (Admin UI)
          → T9.1-T9.8 (Final Verification)
```

## Parallelizable Groups

- **Group A** (after T1.21): T2, T3, T4, T5, T6 can run in parallel (different handlers)
- **Group B** (after T7.8): T8.1-T8.18 (UI pages/components parallel)
- **Group C** (after T8.20): T9.1-T9.6 (lint, test, build, docs parallel)

## Notas de implementación — Fase 3 (2026-12-17)

Las tareas T3.8–T3.15 quedaron implementadas con estas desviaciones respecto al enunciado original (todas aprobadas por el usuario):

- **T3.11**: los sitemaps y feeds se generan como `String` en Rust (`src/public/sitemap.rs`); NO hay plantillas `sitemap.xml.j2` / `rss.xml.j2` / `podcast.xml.j2`. El único template tocado es `templates/home.html`.
- **T3.13**: el módulo JSON-LD vive en `src/json_ld.rs` (módulo plano), no en `src/utils/json_ld.rs`.
- **T3.14**: `SoftwareApplication` se descartó por decisión del usuario; tipos soportados: `BlogPosting` (post), `PodcastEpisode` (podcast), `VideoObject` (show). Los tests viven en `#[cfg(test)]` de `src/json_ld.rs`.
- **T3.12**: el fichero de tests es `tests/sitemap_feeds_test.rs` (nombre preexistente en el repo), no `tests/sitemap_feeds.rs`.
- **T3.9 / T3.10**: el feed de podcast se sirve **por serie** en `/<serie>.xml` y se retira la ruta legacy `/podcast/feed.xml`; al no soportar `matchit 0.8.4` sufijos dinámicos, la ruta se resuelve en `public_fallback`. Se retira la caché RAM del sitemap (generación bajo demanda).
