# TDD Task Checklist: Admin API + Admin UI (Series/Episodios)

> Origen: fases 7–9 del change `series-episodes-refactor` (movidas 2026-12-18).
> T9.1–T9.3 ya verificadas en CLI el 2026-12-18 sobre el slice público (fmt/clippy limpios; suite 766/0) — re-verificar al cerrar este change.
> Antes de implementar: abrir GitHub Issue y crear plan numerado en `plans/PLAN-NNN.md`.

## Phase 7: Admin API

- [x] **T7.1** Implement Series endpoints (CRUD + reorder)
- [x] **T7.2** Implement Episodes endpoints (CRUD + publish + reorder)
- [x] **T7.3** Implement Pages endpoints (CRUD)
- [x] **T7.4** Implement Comments endpoints (list, approve, spam, reply, delete)
- [x] **T7.5** Implement Redirects endpoints (CRUD with pattern)
- [x] **T7.6** Implement Settings endpoints (GET/PUT, secrets masked)
- [x] **T7.7** Write `tests/admin_api.rs` (all endpoints, auth, validation)
- [x] **T7.8** Run tests → RED → GREEN

## Phase 8: Admin UI (React 19 + Ant Design v6)

### 8.1 Infrastructure
- [x] **T8.1** Create API client (`admin-ui/src/api/*.ts`) with React Query hooks
- [x] **T8.2** Create hooks (`useSeries`, `useEpisodes`, `useComments`, etc.)
- [x] **T8.3** Configure React Router v6 routes (Drawer/Sider responsive)

### 8.2 Pages
- [x] **T8.4** `SeriesList` (Table/List, filters, pagination, create Drawer/Modal)
- [x] **T8.5** `SeriesDetail` (Tabs: General, Intro, Episodios, SEO, Comentarios)
- [ ] **T8.6** `EpisodesList` (SeasonEpisodeTable, drag-drop reorder, inline status)
- [ ] **T8.7** `EpisodeEditor` (Tabs: Contenido, Metadatos, SEO, Publicación)
- [ ] **T8.8** `PagesList` + `PageEditor`
- [ ] **T8.9** `CommentsDashboard` (global filters, bulk actions, thread modal)
- [ ] **T8.10** `RedirectsList` + Editor (RedirectPatternBuilder)
- [ ] **T8.11** `SettingsForm` (sections, masked secrets)

### 8.3 Components
- [x] **T8.12** `SeriesTypeSelector` (radio → changes visible meta fields)
- [x] **T8.13** `EpisodeMetaForm` (dynamic per type: Audio/Video/Software + Gist + TOC + Custom)
- [x] **T8.14** `MarkdownEditor` (textarea + preview + toolbar)
- [x] **T8.15** `SeasonEpisodeTable` (grouped, drag-drop, virtualized)
- [x] **T8.16** `CommentThread` (tree view, reply forms)
- [x] **T8.17** `RedirectPatternBuilder` (placeholder helper + live preview)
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

