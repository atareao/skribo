# Spec: Routes for Page when series_id is NULL

## Contract

Route handlers for Page content when `series_id` is NULL should fall back to Episode URL generation logic.

### Current

- `public/handlers.rs`: separate handlers for pages vs episodes
- Routes: `/page/<slug>` vs `/episode/<series_slug>/<episode_slug>`

### Model B Target

- When `series_id IS NULL`, `/page/<slug>` routes use Episode URL generation
- No `post_type` check in middleware for page vs episode differentiation

### Scenarios

**Given** a request to `/page/some-page-slug`

**And** the page has `series_id IS NULL`

**When** the routing middleware evaluates the request

**Then** it falls back to episode-style URL generation:
- Extract number/slug from path
- Generate URL using `episode_public_url` logic
- No `post_type` discrimination

**Given** a request to `/series/series-slug/page/some-page-slug`

**And** the page belongs to a series

**When** routing evaluates

**Then** it uses series-aware URL generation (existing behavior)
