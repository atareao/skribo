# Eliminate Model A — Phase 2

## What
Phase 2 of the "eliminate-model-a" effort (issue #106, PR #109). Completes the migration from legacy Model A (`posts` table with 7 `post_type` values + `podcast_episodes` + `software_profiles` + `posts_fts`) to Model B (`series` + `episodes` + `pages` + `comments` + `episodes_fts`).

## Files involved
- Migrations: `migrations/20261216000000_series_episodes_refactor.up.sql` (default page template fix), `migrations/20261223000000_episode_template.{up,down}.sql`, `migrations/20261223000001_episode_extra_fields.{up,down}.sql`
- Models: `src/models/episode.rs` (added `template_name`), `src/models/page.rs` (default template `page.html`)
- Repos: `src/content/episode_repo.rs` (all 24 Episode fields, template_name), `src/content/page_repo.rs`
- API: `src/api/episodes.rs` (template in payload), `src/api/pages.rs` (default template)
- Public: `src/public/handlers.rs` (Model B render paths, template fallback; removed legacy Model A handlers)
- Tests: `tests/api_templates_test.rs` fixed; obsolete Model A test suites removed

## How it works
- Episodes store a `template_name` (default `episode.html`). Public render uses it with fallback to `episode.html` if missing.
- Pages store `template` (default `page.html`). Public render uses it with fallback to `page.html`.
- Schema extended with SEO/OG columns on episodes (`canonical_url`, `og_title`, `og_description`, `robots_noindex`, `focus_keyword`).

## Config / env
No new env vars. Config remains in `settings` table (`ArcSwap<RuntimeConfig>`).

## Deploy / enable
Apply migrations (embedded sqlx migrations run on startup). Re-import WXR via `/admin/setup` on empty DB for clean Model B data (Phase 3/4).

## Decisions
- Kept Model A tables in DB for now (dropped in later migration/phase) but removed Model A code paths.
- Template defaults unified to embedded names (`page.html`, `episode.html`).

## Follow-ups
- Phase 3 (issue #110, PLAN-037): rewrite `src/mcp.rs` to Model B, map CPTs `software`/`aplicaciones`, clean WXR re-import, reindex.
- Create `docs/eliminate-model-a-phase3.md` when Phase 3 closes.
