# Tasks Checklist: public-ssr-seo

## public-ssr
- [ ] **RED**: Write failing tests for home page pagination, published detail view (200), draft post (404), tutorial chapter order, and metadata usage.
- [ ] **GREEN**: Implement minimal SSR logic using MiniJinja and pre-compiled `content_html`. Verify all scenarios pass.
- [ ] **REFACTOR**: Clean up templates and rendering logic. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## url-invariants
- [ ] **RED**: Write failing tests for non-slashed URL, redirect lookup, and exempted routes.
- [ ] **GREEN**: Implement middleware for 301/302/307/308 redirects via `redirects` table lookup. Verify all scenarios pass.
- [ ] **REFACTOR**: Ensure middleware is clean and efficient. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## sitemap-feeds
- [ ] **RED**: Write failing tests for sitemap inclusion (only published/public), feed listing, podcast feed structure, and cache serving.
- [ ] **GREEN**: Implement RAM-cached, divided sitemap index and separate feed endpoints. Verify all scenarios pass.
- [ ] **REFACTOR**: Optimize caching mechanism. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## structured-data
- [ ] **RED**: Write failing tests for all required JSON-LD types (PodcastEpisode, HowTo/Chapter), canonical presence, and OG/Twitter card generation.
- [ ] **GREEN**: Implement JSON-LD generation logic based on `post_type`. Verify all scenarios pass.
- [ ] **REFACTOR**: Standardize JSON-LD structure across types. Run `cargo clippy -- -D warnings` and `cargo fmt --check`.

## Integration & Verification
- [ ] Run full test suite (`cargo test`) to ensure no regressions.
- [ ] Run type checks (`npx tsc --noEmit`) and linting (`npm run lint`).
- [ ] Final verification against Issue #12 requirements.