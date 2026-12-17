# Spec Delta: Admin API (REST JSON)

## Contracts

### Base URL: `/api/admin/`

All endpoints require `Authorization: Bearer <skribo_session>` (Pocket ID OIDC).

### Series Endpoints

```rust
// GET /series?type=post&status=published&page=1&per_page=20
pub async fn list_series(Query(params): Query<ListSeriesParams>) -> Json<Paginated<Series>>

// POST /series
pub async fn create_series(Json(payload): Json<CreateSeriesPayload>) -> Result<Json<Series>, ApiError>

// GET /series/:id
pub async fn get_series(Path(id): Path<i64>) -> Result<Json<SeriesWithEpisodes>, ApiError>

// PUT /series/:id
pub async fn update_series(Path(id): Path<i64>, Json(payload): Json<UpdateSeriesPayload>) -> Result<Json<Series>, ApiError>

// DELETE /series/:id (soft: status=archived, o hard si sin episodios)
pub async fn delete_series(Path(id): Path<i64>) -> Result<Json<()>, ApiError>

// POST /series/:id/reorder  { episode_ids: [3,1,2] }
pub async fn reorder_series_episodes(Path(id): Path<i64>, Json(payload): Json<ReorderPayload>) -> Result<Json<()>, ApiError>
```

### Episodes Endpoints

```rust
// GET /series/:series_id/episodes?season=1&status=published&page=1&per_page=50
pub async fn list_episodes(Path(series_id): Path<i64>, Query(params): Query<ListEpisodesParams>) -> Json<Paginated<Episode>>

// POST /series/:series_id/episodes
pub async fn create_episode(Path(series_id): Path<i64>, Json(payload): Json<CreateEpisodePayload>) -> Result<Json<Episode>, ApiError>

// GET /episodes/:id
pub async fn get_episode(Path(id): Path<i64>) -> Result<Json<EpisodeWithSeries>, ApiError>

// PUT /episodes/:id
pub async fn update_episode(Path(id): Path<i64>, Json(payload): Json<UpdateEpisodePayload>) -> Result<Json<Episode>, ApiError>

// DELETE /episodes/:id
pub async fn delete_episode(Path(id): Path<i64>) -> Result<Json<()>, ApiError>

// POST /episodes/:id/publish  { published_at: "now" | "2026-12-20T10:00:00Z" }
pub async fn publish_episode(Path(id): Path<i64>, Json(payload): Json<PublishPayload>) -> Result<Json<Episode>, ApiError>

// POST /episodes/reorder  { series_id: 1, episode_orders: [{id: 1, sort_order: 0}, ...] }
pub async fn reorder_episodes(Json(payload): Json<ReorderEpisodesPayload>) -> Result<Json<()>, ApiError>
```

### Pages Endpoints

```rust
// GET /pages?status=published&page=1&per_page=20
pub async fn list_pages(Query(params): Query<ListPagesParams>) -> Json<Paginated<Page>>

// POST /pages
pub async fn create_page(Json(payload): Json<CreatePagePayload>) -> Result<Json<Page>, ApiError>

// GET /pages/:id
pub async fn get_page(Path(id): Path<i64>) -> Result<Json<Page>, ApiError>

// PUT /pages/:id
pub async fn update_page(Path(id): Path<i64>, Json(payload): Json<UpdatePagePayload>) -> Result<Json<Page>, ApiError>

// DELETE /pages/:id
pub async fn delete_page(Path(id): Path<i64>) -> Result<Json<()>, ApiError>
```

### Comments Endpoints

```rust
// GET /comments?status=pending&episode_id=123&page=1&per_page=50
pub async fn list_comments(Query(params): Query<ListCommentsParams>) -> Json<Paginated<Comment>>

// PUT /comments/:id/approve
pub async fn approve_comment(Path(id): Path<i64>) -> Result<Json<Comment>, ApiError>

// PUT /comments/:id/spam
pub async fn spam_comment(Path(id): Path<i64>) -> Result<Json<Comment>, ApiError>

// DELETE /comments/:id
pub async fn delete_comment(Path(id): Path<i64>) -> Result<Json<()>, ApiError>

// POST /comments/:id/reply  { content_md: "..." }
pub async fn reply_comment(Path(id): Path<i64>, Json(payload): Json<ReplyPayload>) -> Result<Json<Comment>, ApiError>
```

### Redirects Endpoints

```rust
// GET /redirects?series_id=1&page=1&per_page=50
pub async fn list_redirects(Query(params): Query<ListRedirectsParams>) -> Json<Paginated<Redirect>>

// POST /redirects
pub async fn create_redirect(Json(payload): Json<CreateRedirectPayload>) -> Result<Json<Redirect>, ApiError>

// GET /redirects/:id
pub async fn get_redirect(Path(id): Path<i64>) -> Result<Json<Redirect>, ApiError>

// PUT /redirects/:id
pub async fn update_redirect(Path(id): Path<i64>, Json(payload): Json<UpdateRedirectPayload>) -> Result<Json<Redirect>, ApiError>

// DELETE /redirects/:id
pub async fn delete_redirect(Path(id): Path<i64>) -> Result<Json<()>, ApiError>
```

### Settings Endpoints

```rust
// GET /settings
pub async fn get_settings() -> Json<Settings>

// PUT /settings
pub async fn update_settings(Json(payload): Json<UpdateSettingsPayload>) -> Result<Json<Settings>, ApiError>
```

### Payload Types

```rust
pub struct CreateSeriesPayload {
    pub slug: String,
    pub r#type: SeriesType,
    pub title: String,
    pub description: Option<String>,
    pub cover_image: Option<String>,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub intro_content_md: Option<String>,
    pub allow_comments_on_intro: bool,
    pub default_season: i16,
    pub status: SeriesStatus,
}

pub struct CreateEpisodePayload {
    pub title: String,
    pub content_md: String,
    pub slug: Option<String>,        // Auto-gen from title si None
    pub season: Option<i16>,         // DEFAULT 1
    pub status: EpisodeStatus,
    pub meta: EpisodeMeta,
    pub scheduled_at: Option<DateTime<Utc>>,
}

pub struct UpdateEpisodePayload {
    pub title: Option<String>,
    pub content_md: Option<String>,
    pub slug: Option<String>,
    pub season: Option<i16>,
    pub status: Option<EpisodeStatus>,
    pub meta: Option<EpisodeMeta>,
    pub scheduled_at: Option<DateTime<Utc>>,
}

pub struct CreateRedirectPayload {
    pub from_path: String,
    pub to_path: String,
    pub status_code: i16,            // 301, 302, 307, 308
    pub series_id: Option<i64>,
    pub pattern: Option<String>,     // "episodio/{number}" -> "episodio/{slug}"
}

pub struct UpdateSettingsPayload {
    pub contact_webhook_url: Option<String>,
    pub contact_email_to: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,   // Write-only, never returned
    pub smtp_from: Option<String>,
    pub mastodon_instance: Option<String>,
    pub mastodon_access_token: Option<String>, // Write-only
    pub default_series_type: Option<SeriesType>,
    pub episodes_per_page: Option<u32>,
}
```

## Scenarios (BDD)

### Scenario: Create series validates slug uniqueness
**Given** no series with slug "blog"
**When** POST `/api/admin/series` with `slug="blog"`
**Then** 201 Created, series returned
**When** POST again with same slug
**Then** 409 Conflict

### Scenario: Create episode auto-generates number
**Given** series with 3 episodes (numbers 1,2,3)
**When** POST `/api/admin/series/1/episodes` without `number` field
**Then** 201 Created, episode with `number=4`
**And** `season=1` (default)
**And** `slug` auto-generated from title if not provided

### Scenario: Create podcast episode requires audio meta
**Given** series type=podcast
**When** POST episode with `meta.audio = null`
**Then** 400 Bad Request: "audio meta required for podcast series"

### Scenario: Create show episode requires video meta
**Given** series type=show
**When** POST episode with `meta.video = null`
**Then** 400 Bad Request: "video meta required for show series"

### Scenario: Publish episode sets published_at
**Given** draft episode
**When** POST `/episodes/1/publish` with `{published_at: "now"}`
**Then** episode status=published, published_at=now
**And** FTS5 index updated
**And** sitemap/feeds regenerated (eventually)

### Scenario: Schedule episode for future
**Given** draft episode
**When** POST `/episodes/1/publish` with `{published_at: "2026-12-25T10:00:00Z"}`
**Then** episode status=scheduled, scheduled_at=2026-12-25T10:00:00Z
**And** background job publishes at that time

### Scenario: Reorder episodes updates sort_order
**Given** 3 episodes with sort_order [0,1,2]
**When** POST `/episodes/reorder` with `episode_orders=[{id:3,sort_order:0},{id:1,sort_order:1},{id:2,sort_order:2}]`
**Then** sort_order updated accordingly
**And** GET `/series/1/episodes` returns new order

### Scenario: Approve comment triggers Mastodon federation
**Given** pending comment on episode in podcast series
**And** `settings.mastodon_access_token` configured
**When** PUT `/comments/1/approve`
**Then** comment status=approved
**And** `Event::CommentCreated` emitted
**And** Mastodon `Create/Note` sent to inbox (async)

### Scenario: Redirect pattern resolves placeholders
**Given** redirect with `series_id=1`, `pattern="episodio/{number}"`, `to_path="/blog/{slug}/"`
**When** request matches series 1 and path `/podcast/atareao/episodio/42/`
**Then** middleware extracts `number=42`, finds episode, redirects to `/blog/episodio-42-slug/`

### Scenario: Settings never returns secrets
**When** GET `/settings`
**Then** `smtp_pass` and `mastodon_access_token` are `null` or masked
**And** `has_value: true` if set

### Scenario: List comments filters by status and episode
**When** GET `/comments?status=pending&episode_id=5`
**Then** returns only pending comments for episode 5
**And** paginated
