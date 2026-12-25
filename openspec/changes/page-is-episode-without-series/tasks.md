# TDD Tasks: Page is Episode without series

## Task 1: Write failing tests (RED)

### Step 1.1: Page model test
- [ ] Write test: `page_has_no_series_when_null` in `tests/page_repo.rs` or dedicated test file
- [ ] Test verifies `series_id` is NULL for pages without series
- [ ] Run `cargo test --all-features` → test fails (RED)

### Step 1.2: URL generation test
- [ ] Write test: `page_public_url_without_series_fallback`
- [ ] Test verifies URL generation falls back to episode logic
- [ ] Run `cargo test --all-features` → test fails (RED)

### Step 1.3: SEO/JSON-LD test
- [ ] Write test: `page_seo_json_ld_without_series`
- [ ] Test verifies JSON-LD renders without series fields
- [ ] Run `cargo test --all-features` → test fails (RED)

## Task 2: Implement minimal code (GREEN)

### Step 2.1: Modify page model
- [ ] Update `src/models/page.rs` to add `series_is_none()` method or similar
- [ ] Ensure Page can be constructed with NULL series_id
- [ ] Run `cargo test --all-features` → tests pass (GREEN)

### Step 2.2: Update route handlers
- [ ] Modify `public/handlers.rs` to handle page routes when series_id is NULL
- [ ] Use episode URL generation logic as fallback
- [ ] Run `cargo test --all-features` → tests pass (GREEN)

### Step 2.3: Adjust SEO/JSON-LD
- [ ] Update `src/public/seo.rs` for page without series
- [ ] Update `json_ld.rs` for episode type without series
- [ ] Run `cargo test --all-features` → tests pass (GREEN)

## Task 3: Clippy and fmt (REFACTOR)

### Step 3.1: Clippy
- [ ] Run `cargo clippy -- -D warnings` → 0 warnings

### Step 3.2: Formatting
- [ ] Run `cargo fmt --check` → compliant

### Step 3.3: Re-run tests
- [ ] Run `cargo test --all-features` → 140/140 passing

## Task 4: Commit and PR

### Step 4.1: Conventional commit
- [ ] `git add -A`
- [ ] `git commit -m "✨ feat: page is episode without series (series_id IS NULL)"`
- [ ] `git push origin feature/page-is-episode-without-series`

### Step 4.2: Create PR
- [ ] `gh pr create --base development --head feature/page-is-episode-without-series`
- [ ] Title: "✨ feat: page is episode without series (series_id IS NULL)"
- [ ] Body references PLAN-039 and issue #112
- [ ] Wait for CI checks
