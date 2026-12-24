# Proposal: Page is Episode without series (series_id IS NULL)

## Goal

Implement a feature where a `Page` in Model B is represented as an `Episode` with `series_id IS NULL`. This unifies the Page and Episode models, eliminating the `post_type` discriminator for page content while maintaining backward compatibility for page-specific behavior.

## Scope

### Backend Rust

- `src/models/page.rs`: Modify Page model to derive/unwrap from Episode when `series_id` is NULL
- `src/content/episode_repo.rs`: Adjust queries to handle pages without series
- `src/content/series_repo.rs`: Ensure no breakage when querying series
- `src/public/handlers.rs`: Update route handlers for page URLs when series_id is NULL
- `src/public/seo.rs`: Adjust SEO/JSON-LD generation for page episodes without series
- `json_ld.rs`: Updates for episode-type JSON-LD without series

### No changes planned for

- Frontend/React (admin-ui): No UI changes unless routing affected
- Database schema (SQLite): Leveraging existing Episode table, adding NULL series_id
- Templates: May reuse episode templates when series is NULL

## Impact

### Contratos (Rust types/structs)

- `src/models/page.rs`: `Page` struct gains method `series_is_none()` or similar
- `src/models/episode.rs`: No structural change, but query patterns change
- API endpoints: `/page/*` routes may share implementation with `/episode/*` when series is NULL

### Escenarios BDD

**Happy path:**
- Given a Page with `series_id IS NULL`
- When requesting its public URL
- Then the URL is generated using episode URL logic (fallback to number/slug without series prefix)

**Error cases:**
- Given a Page with `series_id IS NULL`
- When requesting series-specific features
- Then appropriate fallback or 404 behavior

**Edge cases:**
- WXR import of pages that had no series in original WordPress
- SEO/JSON-LD rendering for page content without series
- Template rendering: reuse episode template or maintain page template

### Riesgos

- Potential URL conflicts if page slug overlaps with episode slug in same series context
- SEO/JSON-LD type mismatch if not properly labeled as "page" vs "episode"
- Template rendering might show episode-specific fields for page content

## Aceptación

- [ ] Page model works when series_id is NULL
- [ ] Public URLs generate correctly without series
- [ ] SEO/JSON-LD renders without errors
- [ ] 140/140 tests passing via `cargo test --all-features`
- [ ] `cargo clippy -- -D warnings`: 0 warnings
- [ ] No `post_type='page'` references remain in Model B code
