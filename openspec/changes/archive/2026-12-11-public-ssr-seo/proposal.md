# Change Proposal: public-ssr-seo

## Intent
To enable robust Server-Side Rendering (SSR) for public content and implement comprehensive SEO features (sitemaps, structured data, URL invariants) to maximize discoverability and user experience for Skribo.

## Scope
Implementation of MiniJinja SSR using pre-compiled `content_html`, enforcing trailing slash URL invariants, generating cached sitemaps/feeds (RSS/Atom/Podcast), and adding JSON-LD structured data for all defined `post_type`s. This covers `public-ssr`, `url-invariants`, `sitemap-feeds`, and `structured-data` capabilities.

## Impact
High. This change fundamentally alters how public content is served, improving SEO, performance (via pre-compilation/caching), and user navigation (via URL invariants). Requires updates to routing, middleware, and template rendering logic.

## Tasks
- [ ] **public-ssr**: Implement MiniJinja rendering path, ensure `content_html` usage, verify page types (home, detail, tutorial, podcast, software, taxonomies).
- [ ] **url-invariants**: Implement middleware for trailing slash normalization and `redirects` lookup before 404.
- [ ] **sitemap-feeds**: Implement RAM-cached, divided sitemap index generation and separate RSS/Atom/Podcast feed endpoints.
- [ ] **structured-data**: Implement JSON-LD generation based on `post_type` and ensure canonical/OG tags are present.
- [ ] **Integration**: Run `cargo clippy -- -D warnings`, `cargo fmt --check`, and full test suite (`cargo test`).