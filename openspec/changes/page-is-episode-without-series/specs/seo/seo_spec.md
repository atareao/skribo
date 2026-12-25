# Spec: SEO/JSON-LD for Page when series_id is NULL

## Contract

SEO and JSON-LD generation for Page content when `series_id` is NULL.

### Current

- `src/public/seo.rs`: separate handling for pages vs episodes
- `json_ld.rs`: `Posting` or `Article` type depending on `post_type`

### Model B Target

- When `series_id IS NULL`, JSON-LD type defaults to `Episode` 
- Or: `WebPage` type with page-specific properties
- SEO metadata: title, description from page content, no series-specific fields

### Scenarios

**Given** a Page with `series_id IS NULL`

**When** `seo::compose_title` is called

**Then** title uses page title without series prefix

**Given** a Page with `series_id IS NULL`

**When** `json_ld::generate` is called for the page

**Then** JSON-LD includes:
- `@type`: `Episode` (or `WebPage` with page properties)
- `name`: page title
- `description`: page content excerpt
- No `partOfSeries` property (or `null`)

**Given** SEO template rendering

**Then** template variables exclude series-related fields when series is NULL
