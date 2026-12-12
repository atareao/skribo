# public-ssr Specification

## Purpose
Implement Server-Side Rendering (SSR) for public pages and SHALL ensure comprehensive SEO compliance for Skribo.

## Requirements

### Requirement: Public SSR Rendering SHALL
Public pages SHALL be rendered using MiniJinja templates and static assets, leveraging pre-compiled content_html, ensuring no Markdown re-rendering per request.

#### Scenario: Render home page with paginated posts
- **GIVEN** The site has N published posts
- **WHEN** A user requests the home page
- **THEN** The page renders successfully with the first N posts paginated

#### Scenario: Detail view of published post
- **GIVEN** A post is published and public
- **WHEN** A user requests the post detail URL
- **THEN** The response is 200 OK, containing the pre-compiled content_html

#### Scenario: Draft post visibility
- **GIVEN** A post is in draft status
- **WHEN** A user requests the post detail URL
- **THEN** The response is 404 Not Found

#### Scenario: Tutorial chapter listing
- **GIVEN** A tutorial exists with multiple chapters
- **WHEN** A user requests the tutorial index
- **THEN** Chapters are listed in order defined by chapter_order

#### Scenario: Podcast/Software metadata usage
- **GIVEN** A podcast episode or software profile exists
- **WHEN** A user requests the respective detail page
- **THEN** The page renders using the 1:1 metadata (podcast_episodes/software_profiles)

#### Scenario: Taxonomy filtering
- **GIVEN** Posts are categorized by terms (category/tag/series)
- **WHEN** A user requests a taxonomy view
- **THEN** The page filters posts correctly by the specified term

### Requirement: URL Invariants SHALL
All public URLs SHALL end with a trailing slash, and a redirect mechanism SHALL be in place before a 404 response.

#### Scenario: Trailing slash normalization
- **GIVEN** A public URL is requested without a trailing slash (e.g., /post/hola)
- **WHEN** The request hits the middleware
- **THEN** A 301 redirect is issued to the URL with a trailing slash (e.g., /post/hola/)

#### Scenario: Redirect lookup
- **GIVEN** A specific path is defined in the `redirects` table
- **WHEN** A request for that path is made
- **THEN** The status code specified in `redirects` (301/302/307/308) is emitted

#### Scenario: Exempted routes
- **GIVEN** The requested path is `/api/x` or `/admin*`
- **WHEN** The request is made
- **THEN** No redirection occurs, and the request proceeds normally

#### Scenario: Unredirectable resource
- **GIVEN** A resource is requested and no matching entry exists in `redirects`
- **WHEN** The resource is not found
- **THEN** A 404 Not Found response is emitted

### Requirement: Sitemap and Feeds SHALL
The site SHALL provide a cached, divided sitemap index, and separate RSS, Atom, and Podcast feeds.

#### Scenario: Sitemap inclusion
- **GIVEN** Posts exist with `status='published'` and `visibility='public'`
- **WHEN** The sitemap is generated
- **THEN** Only these published/public posts are included in the sitemap index

#### Scenario: Feed listing
- **GIVEN** Recent posts exist
- **WHEN** An RSS/Atom feed is requested
- **THEN** The feed lists the latest N posts with correct `pubDate`/`updated` metadata

#### Scenario: Podcast feed structure
- **GIVEN** Podcast episodes exist in `podcast_episodes`
- **WHEN** The podcast feed is requested
- **THEN** The feed uses `enclosure`/`guid` tags specific to podcast syndication

#### Scenario: Cache serving
- **GIVEN** The sitemap index is generated
- **WHEN** A request for the sitemap is made
- **THEN** The cached RAM index is served without hitting the database

### Requirement: Structured Data SHALL
All public pages SHALL include JSON-LD typed by `post_type` and standard SEO meta tags.

#### Scenario: Podcast Episode JSON-LD
- **GIVEN** A podcast episode exists
- **WHEN** The detail page is rendered
- **THEN** Valid JSON-LD of type `PodcastEpisode` is present, including required fields

#### Scenario: Tutorial JSON-LD
- **GIVEN** A tutorial exists
- **WHEN** The tutorial page is rendered
- **THEN** Valid JSON-LD of type `HowTo` and `Chapter` is present

#### Scenario: Canonical URL
- **GIVEN** The site has a defined `general.site_url`
- **WHEN** A page is rendered
- **THEN** The canonical meta tag is present and absolute

#### Scenario: OpenGraph/Twitter Cards
- **GIVEN** A post has a `summary`
- **WHEN** The page is rendered
- **THEN** OpenGraph and Twitter cards are generated using the `summary` field
