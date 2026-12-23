# Phase 2 Tracking — Eliminate Model A (Legacy Posts)

## Status: IN PROGRESS (in `feature/eliminate-model-a-phase2`)

### Completed
- ✅ T2.10: Remove `Post`, `NewPost`, `PostType`, `PodcastMeta`, `SoftwareMeta`, `AdminPostResponse`, `SearchPostsQuery`, `SearchHit` from `src/content/models.rs`
- ✅ T2.1: Delete `src/content/db.rs`; create `src/content/reindex.rs` with Model B reindex (episodes + pages content_html, episodes_fts)
- ✅ T2.1b: Update `src/main.rs` to use `content::reindex::reindex_all()` instead of `content::db::reindex_all_posts()`
- ✅ T2.5: Delete `src/api/posts.rs`; remove `pub mod posts` and routes `/api/admin/posts*` from `src/api.rs`
- ✅ T2.6: Update `src/api/templates.rs::preview_context` to use episodes/pages (Model B) instead of posts
- ✅ Created `src/api/episodes.rs::search_episodes` endpoint using `episodes_fts` (replaces `/api/admin/posts/search`)
- ✅ Updated `src/api.rs` to point `/api/admin/search` to `crate::api::episodes::search_episodes`

### Blocked / Remaining
- ⏸️ **T2.2–T2.4, T2.7–T2.9**: `src/public/handlers.rs` still has 51 compile errors. File is ~1954 lines with both legacy (Model A) and Model B handlers coexisting. Needs major surgery to extract only Model B handlers.

**Strategy for handlers.rs**:
1. Identify and remove all legacy handlers: `post_detail`, `page_detail`, `note_detail`, `podcast_detail`, `software_detail`, `tutorial_index`, `chapter_detail`, `category_detail`, `tag_detail`
2. Remove legacy helpers: `post_card`, `post_url`, `detail_response`, `render_post_detail`, `taxonomy_response`, `resolve_effective_template`
3. Remove import of `use crate::content::models::Post;` and `use super::db;`
4. Keep Model B handlers: `home`, `search_page`, `series_detail`, `series_or_page_detail`, `episode_detail_public`, `render_series_landing`, `render_episode_detail`, `render_static_page_detail`, plus comments and static serving
5. Update `register_public_routes` to only route Model B paths
6. Update templates allowlist in `src/public/templates.rs` (remove detail.html, podcast.html, software.html, tutorial.html, chapter.html; keep episode.html, page.html if present)
7. Delete legacy templates: `templates/detail.html`, `templates/chapter.html`, `templates/tutorial.html`, `templates/podcast.html`, `templates/software.html`, `templates/taxonomy.html`
8. Delete `src/public/db.rs` (already scheduled)
9. Remove `src/public/seo.rs` legacy Post-based branches; JSON-LD now via `src/json_ld.rs` only
10. Adapt `src/mcp.rs` (remove `list_posts`/`get_post`/`create_post`/`update_post`/`delete_post` tools; keep/add series/episodes/pages/comments tools)
11. Delete/adapt tests: `tests/legacy_*.rs`, `tests/content_posts_test.rs`, `tests/admin_post_meta_test.rs`, `tests/posts_external_id_test.rs`, `tests/full_text_search_test.rs`, `tests/reindex_test.rs`; update `tests/url_invariants_test.rs` and `tests/redirect_middleware.rs` to Model B URLs

**Next session should focus on `src/public/handlers.rs` extraction.**

### Tests Status
- `cargo test --lib` was green (139 tests) at Phase 1 base (`feature/eliminate-model-a-phase1` HEAD = `e361e03`)
- Current branch has uncommitted edits that break compilation

### Deliverables (when complete)
- Zero references to `PostType`, `Post`, `posts` table, `podcast_episodes`, `software_profiles` in `src/`
- `cargo test` passes (all green)
- `cargo clippy -- -D warnings` passes
- `cargo fmt --check` passes

### Branch State
- Base: `feature/eliminate-model-a-phase1` (PR #108 open against `development`)
- Current: `feature/eliminate-model-a-phase2` at `e361e03` with WIP commits pending
- Issue: #106 (PLAN-036 Phase 2)