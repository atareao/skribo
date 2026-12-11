# Tasks Checklist: public-ssr-seo

## public-ssr
- [x] **RED**: Write failing tests for home page pagination, published detail view (200), draft post (404), tutorial chapter order, and metadata usage.
- [x] **GREEN**: Implement minimal SSR logic using MiniJinja and pre-compiled `content_html`. Verify all scenarios pass.
- [x] **REFACTOR**: Clean up templates and rendering logic. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## url-invariants
- [x] **RED**: Write failing tests for non-slashed URL, redirect lookup, and exempted routes.
- [x] **GREEN**: Implement middleware for 301/302/307/308 redirects via `redirects` table lookup. Verify all scenarios pass.
- [x] **REFACTOR**: Ensure middleware is clean and efficient. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## sitemap-feeds
- [x] **RED**: Write failing tests for sitemap inclusion (only published/public), feed listing, podcast feed structure, and cache serving.
- [x] **GREEN**: Implement RAM-cached, divided sitemap index and separate feed endpoints. Verify all scenarios pass.
- [x] **REFACTOR**: Optimize caching mechanism. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## structured-data
- [x] **RED**: Write failing tests for all required JSON-LD types (PodcastEpisode, HowTo/Chapter), canonical presence, and OG/Twitter card generation.
- [x] **GREEN**: Implement JSON-LD generation logic based on `post_type`. Verify all scenarios pass.
- [x] **REFACTOR**: Standardize JSON-LD structure across types. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## Integration & Verification
- [x] Run full test suite (`cargo test`) to ensure no regressions.
- [x] Run type checks (`npx tsc --noEmit`) and linting (`npm run lint`).
- [x] Final verification against Issue #12 requirements.

> Nota de cierre (2026-12-11): suite backend/frontend verde (cargo test 218 passed, clippy -D warnings 0, tsc/vitest/build OK) + auditoría @rust-reviewer **APROBADA** (2 residuales bajos: el de separadores encoded en redirects corregido en este cierre con test RED→GREEN).
