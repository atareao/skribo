# Spec: Page Model when series_id is NULL

## Contract

The `Page` model in Model B should behave as an `Episode` when `series_id` is NULL.

### Current (Legacy Model A)

```rust
/// Page model: pages → 1:1 from legacy `posts` WHERE post_type='page'.
```

### Model B Target

```rust
/// When series_id is NULL, Page shares Episode structure.
/// No `post_type` discriminator needed.
```

## Scenarios (BDD style)

### Given a Page with series_id IS NULL

**When** accessing `page.series`
- **Then** `series` returns `None`

### Given a Page with series_id IS NULL

**When** generating `page.public_url`
- **Then** URL follows episode pattern without series prefix
- URL format: `/<number>/` or `/<slug>/` (no `/series/<slug>/` prefix)

### Given a Page with series_id IS NULL

**When** rendering SEO/JSON-LD
- **Then** JSON-LD type is `Episode` but with `name`/`description` from page content
- Or: maintain `WebPage` type but with page-specific fields

### Given WXR import of page with no series

**When** `skribo import wordpress` processes a page without series
- **Then** page is created with `series_id NULL` and `post_type` legacy value removed
- **And** public SSR serves page content without 500 error
