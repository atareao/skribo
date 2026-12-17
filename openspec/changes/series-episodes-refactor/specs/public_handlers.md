# Spec Delta: Public SSR Handlers

## Contracts

### Route Handlers

```rust
// GET / → Home con últimos episodios cross-series
pub async fn index(State(repos): State<Repos>) -> Html<String>

// GET /blog/ → SeriesDetail para serie slug="blog"
pub async fn series_detail(
    State(repos): State<Repos>,
    Path(slug): Path<String>,
) -> Html<String>

// GET /blog/<episode_slug>/ → EpisodeDetail
// GET /podcast/<series_slug>/episodio/<number>/ → EpisodeDetail (number-based)
// GET /<series_slug>/episodio/<episode_slug>/ → EpisodeDetail (slug-based)
pub async fn episode_detail(
    State(repos): State<Repos>,
    Path((series_slug, episode_identifier)): Path<(String, String)>,
) -> Html<String>

// GET /<page_slug>/ → PageDetail (contacto, about, etc.)
pub async fn page_detail(
    State(repos): State<Repos>,
    Path(slug): Path<String>,
) -> Html<String>

// GET /buscar/?q=<query> → SearchResults
pub async fn search(
    State(repos): State<Repos>,
    Query(params): Query<SearchParams>,
) -> Html<String>

// GET /contacto/ → ContactForm
pub async fn contact_get(State(cfg): State<RuntimeConfig>) -> Html<String>

// POST /contacto/ → ContactSubmit
pub async fn contact_post(
    State(cfg): State<RuntimeConfig>,
    Form(form): Form<ContactForm>,
) -> Result<Redirect, ContactError>

// Sitemaps & Feeds
pub async fn sitemap_index(State(repos): State<Repos>) -> Xml<String>
pub async fn sitemap_series(State(repos): State<Repos>, Path(slug): Path<String>) -> Xml<String>
pub async fn rss_feed(State(repos): State<Repos>) -> Xml<String>
pub async fn atom_feed(State(repos): State<Repos>) -> Xml<String>
pub async fn podcast_feed(State(repos): State<Repos>, Path(slug): Path<String>) -> Xml<String>
```

### Request/Response Types

```rust
pub struct SearchParams {
    pub q: String,
    pub page: Option<u32>,      // DEFAULT 1
    pub per_page: Option<u32>,  // DEFAULT 20, MAX 50
}

pub struct ContactForm {
    pub name: String,
    pub email: String,
    pub subject: String,
    pub message: String,
    pub website: String,        // Honeypot (debe venir vacío)
}

pub struct Paginated<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
```

### Episode Detail Resolution
```rust
// En episode_detail: episode_identifier puede ser slug O number
// Lógica:
if episode_identifier.parse::<i32>().is_ok() {
    EpisodeRepo::find_by_series_number(series_slug, number)
} else {
    EpisodeRepo::find_by_series_slug(series_slug, episode_identifier)
}
```

### JSON-LD Generation
```rust
pub fn generate_json_ld(series: &Series, episode: &Episode) -> String {
    match series.r#type {
        SeriesType::Post => BlogPosting { ... },
        SeriesType::Podcast => PodcastEpisode { ... },
        SeriesType::Show => VideoObject { ... },
    }
}
```

## Scenarios (BDD)

### Scenario: Home page shows latest episodes across all series
**Given** 3 published series (blog, podcast, tutorial) with episodes
**When** GET `/`
**Then** response 200
**And** HTML contains up to 10 latest published episodes (by published_at DESC)
**And** each episode shows series title, episode title, published date, excerpt

### Scenario: Blog series detail shows intro + episode list
**Given** series `slug="blog"` type=post with `intro_content_html` and 5 published episodes
**When** GET `/blog/`
**Then** response 200
**And** HTML contains `series.intro_content_html`
**And** paginated list of episodes (20 per page) with season grouping
**And** each episode links to `/blog/<episode_slug>/`

### Scenario: Podcast series detail shows episodes with player
**Given** series `slug="atareao"` type=podcast with 3 seasons, 10 episodes each
**When** GET `/podcast/atareao/`
**Then** response 200
**And** HTML contains season filter (tabs/links)
**And** episode list shows: number, title, audio player (if meta.audio), published date
**And** episode links use number-based URL: `/podcast/atareao/episodio/42/`

### Scenario: Episode detail renders full content + JSON-LD + comments
**Given** published episode in podcast series with `meta.audio`, 3 approved comments
**When** GET `/podcast/atareao/episodio/42/`
**Then** response 200
**And** HTML contains `episode.content_html`
**And** `<script type="application/ld+json">` with `PodcastEpisode` schema
**And** audio player with `meta.audio.url`
**And** comments section with 3 approved comments (threaded)
**And** comment form (if series allows comments)

### Scenario: Episode detail accepts both slug and number
**Given** episode with `number=42`, `slug="episodio-42-docker"`
**When** GET `/podcast/atareao/episodio/42/`
**Then** response 200 (same episode)
**When** GET `/podcast/atareao/episodio/episodio-42-docker/`
**Then** response 200 (same episode)

### Scenario: Tutorial series uses slug-based URLs
**Given** series `slug="docker"` type=show with episodes
**When** GET `/docker/episodio/01-contenedores/`
**Then** response 200
**And** JSON-LD is `VideoObject`
**And** video player if `meta.video`

### Scenario: Page detail renders static page
**Given** page `slug="contacto"` with template `contact.html.j2`
**When** GET `/contacto/`
**Then** response 200
**And** HTML contains contact form with honeypot field

### Scenario: Search returns unified FTS5 results
**Given** episodes with "docker" in title/content across blog, podcast, tutorial
**When** GET `/buscar/?q=docker`
**Then** response 200
**And** results snippet highlights "docker"
**And** each result links to correct episode URL pattern
**And** pagination works (page=2, etc.)

### Scenario: Contact form submits via webhook
**Given** `settings.contact_webhook_url = "https://hooks.example.com/contact"`
**When** POST `/contacto/` with valid form + empty honeypot
**Then** webhook receives JSON `{name, email, subject, message, ip_hash}`
**And** response redirects to `/contacto/?sent=1` (HTMX) or 200 JSON

### Scenario: Contact form rejects honeypot
**When** POST `/contacto/` with `website="spam"`
**Then** response 400 (silently ignored, no webhook/SMTP)

### Scenario: Contact form rate-limits by IP
**Given** 5 requests from same IP in last hour
**When** 6th POST `/contacto/`
**Then** response 429 (rate limited)

### Scenario: Sitemap index includes all series + episodes + pages
**When** GET `/sitemap.xml`
**Then** response 200, content-type XML
**And** `<sitemapindex>` contains `<sitemap>` for each series + pages
**And** each series sitemap lists its episodes with `<lastmod>`

### Scenario: Podcast feed is iTunes compatible
**Given** podcast series with episodes having `meta.audio`
**When** GET `/podcast/atareao.xml`
**Then** response 200, content-type XML
**And** `<channel>` contains `<itunes:*>` tags
**And** each `<item>` has `<enclosure url="..." type="audio/mpeg" length="..."/>`
**And** `<itunes:duration>`, `<itunes:episode>`, `<itunes:season>`
