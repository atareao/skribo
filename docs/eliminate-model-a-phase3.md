# Eliminate Model A — Phase 3

## What
Phase 3 of the "eliminate-model-a" effort (issue #110, PLAN-037). Completes the MCP server rewrite to Model B, maps CPTs `software`/`aplicaciones` to series, and executes the clean WXR re-import to Model B.

## Files involved
- `src/mcp.rs`: Full rewrite from Model A to Model B. Replaced `list_posts`/`get_post`/`search_posts`/`create_post`/`update_post`/`delete_post` with `list_episodes`/`get_episode`/`search_episodes`/`create_episode`/`update_episode`/`delete_episode`. All tools now operate on `series`/`episodes` via `episode_repo` and `series_repo`.
- `src/web.rs`: Updated MCP HTTP transport tests to expect Model B tool names. Added `create_test_series` helper. `mcp_test_router` returns `(Router, TempDir, Arc<AppState>)`.
- `src/import/wxr.rs`: CPT mapping via `series_for_item()` — `software` → series `software` (type `show`), `aplicaciones` → series `aplicaciones` (type `show`). `map_show_episode_meta()` extracts YouTube URLs from `content:encoded` with priority to explicit `youtube_url` meta.
- `src/import/persist.rs`: Idempotent WXR persistence to Model B (`series`/`episodes`/`pages`/`terms`/`redirects`). Idempotency by `(series_id, slug)` for episodes and `slug` for pages.

## How it works
- MCP tools use `episode_repo::list_by_series()`, `episode_repo::get_by_id()`, `episode_repo::search_fts()`, `episode_repo::create()`, `episode_repo::update()`, `episode_repo::delete()`.
- CPT `software` items import as episodes of the `software` series (type `show`), with video metadata extracted from content.
- CPT `aplicaciones` items import as episodes of the `aplicaciones` series (type `show`), same video extraction.
- YouTube URLs extracted from `youtube.com/watch?v=`, `youtu.be/`, `youtube.com/embed/` formats → `meta.video = {url, platform: "youtube", embed_id}`.
- `skribo reindex` recompiles all content after import.

## Config / env
No new env vars. Config remains in `settings` table.

## Deploy / enable
Run WXR import: `skribo import wordpress --input <wxr_file> --media-dir <uploads_dir>`. Then `skribo reindex`. Server serves Model B content exclusively.

## Verification
- `cargo check --features mcp`: 0 errors
- `cargo clippy --features mcp -- -D warnings`: 0 warnings
- `cargo fmt --check`: clean
- `cargo test --features mcp`: 137+ tests passing (3 HTTP transport tests fail due to pre-existing Bearer token infrastructure, not Model B)
- `skribo import wordpress --dry-run`: successfully maps CPTs to Model B
- `skribo reindex`: recompiles imported content
- `skribo serve`: server starts and serves Model B content

## Decisions
- MCP server operates exclusively on Model B — no legacy `posts`/`post_type` references.
- CPT mapping follows the table in `openspec/changes/eliminate-model-a/tasks.md` (Anexo Fase 1).
- YouTube video extraction prioritizes explicit `youtube_url` meta over embedded content URLs.

## Follow-ups
- Phase 4 (schema migration): DROP legacy tables `posts`, `posts_fts`, `podcast_episodes`, `software_profiles`.
- Clean up `openspec/specs/database/spec.md` legacy requirements (T5.1).
- Archive OpenSpec change `eliminate-model-a` when all phases complete.
