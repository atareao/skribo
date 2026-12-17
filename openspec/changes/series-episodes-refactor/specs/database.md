# Spec Delta: Database Schema

## Contracts

### Table: `series`
```rust
pub struct Series {
    pub id: i64,
    pub slug: String,              // UNIQUE, NOT NULL
    pub r#type: SeriesType,        // 'post' | 'podcast' | 'show'
    pub title: String,             // NOT NULL
    pub description: Option<String>,        // Markdown
    pub description_html: Option<String>,   // Precompilado
    pub cover_image: Option<String>,        // Ruta MEDIA_DIR
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,        // JSON-LD pregenerado
    pub intro_content_md: Option<String>,   // Post que explica la serie
    pub intro_content_html: Option<String>, // Precompilado
    pub allow_comments_on_intro: bool,      // DEFAULT false
    pub default_season: i16,                // DEFAULT 1
    pub sort_order: i32,                    // DEFAULT 0
    pub status: SeriesStatus,               // 'draft' | 'published' | 'archived'
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub enum SeriesType { Post, Podcast, Show }
pub enum SeriesStatus { Draft, Published, Archived }
```

### Table: `episodes`
```rust
pub struct Episode {
    pub id: i64,
    pub series_id: i64,                    // FK → series.id, CASCADE
    pub number: i32,                       // Global a la serie: 1,2,3... NO resetea por temporada
    pub season: i16,                       // Empieza en 1, solo agrupación visual, DEFAULT 1
    pub slug: String,                      // UNIQUE por serie
    pub title: String,                     // NOT NULL
    pub content_md: String,                // Markdown original, NOT NULL
    pub content_html: String,              // Precompilado, NOT NULL
    pub excerpt: Option<String>,           // Resumen para listados/SEO
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,       // JSON-LD tipado por series.type
    pub status: EpisodeStatus,             // 'draft' | 'published' | 'scheduled' | 'archived'
    pub published_at: Option<DateTime<Utc>>,   // NULL = borrador
    pub scheduled_at: Option<DateTime<Utc>>,   // Para publicación programada
    pub meta: EpisodeMeta,                 // JSONB, DEFAULT '{}'
    pub sort_order: i32,                   // Orden dentro de temporada, DEFAULT 0
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub enum EpisodeStatus { Draft, Published, Scheduled, Archived }

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct EpisodeMeta {
    pub audio: Option<AudioMeta>,
    pub video: Option<VideoMeta>,
    pub software: Option<SoftwareMeta>,
    pub gist_id: Option<String>,
    pub toc: Vec<TocEntry>,
    pub custom: serde_json::Value,         // Object por defecto
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AudioMeta {
    pub url: String,
    pub duration: Option<i32>,      // Segundos
    pub guid: Option<String>,
    pub size_bytes: Option<i64>,
    pub mime: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VideoMeta {
    pub url: String,
    pub platform: VideoPlatform,    // "youtube" | "peertube" | "direct"
    pub embed_id: Option<String>,
    pub duration: Option<i32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SoftwareMeta {
    pub repo_url: Option<String>,
    pub license: Option<String>,
    pub category: Option<String>,
    pub stars: Option<i32>,
    pub language: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TocEntry {
    pub level: i32,
    pub title: String,
    pub id: String,
}
```

### Table: `pages`
```rust
pub struct Page {
    pub id: i64,
    pub slug: String,              // UNIQUE GLOBAL, NOT NULL
    pub title: String,
    pub content_md: String,
    pub content_html: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,
    pub status: PageStatus,        // 'draft' | 'published' | 'archived'
    pub template: String,          // DEFAULT 'page.html.j2'
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### Table: `comments`
```rust
pub struct Comment {
    pub id: i64,
    pub episode_id: i64,                   // FK → episodes.id, CASCADE
    pub parent_id: Option<i64>,            // FK → comments.id, CASCADE (hilos)
    pub author_name: String,               // NOT NULL
    pub author_email: Option<String>,
    pub author_url: Option<String>,
    pub content_md: String,                // NOT NULL
    pub content_html: String,              // Sanitizado ammonia, NOT NULL
    pub status: CommentStatus,             // 'pending' | 'approved' | 'spam'
    pub mastodon_url: Option<String>,      // URL original si federado
    pub mastodon_account: Option<String>,  // @usuario@instancia
    pub ip_hash: Option<String>,           // Hash IP para rate-limit
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub enum CommentStatus { Pending, Approved, Spam }
```

### Table: `redirects` (extendida)
```rust
// Campos existentes + nuevos:
pub struct Redirect {
    // ... existing fields ...
    pub series_id: Option<i64>,      // FK → series.id, SET NULL
    pub pattern: Option<String>,     // Ej: 'episodio/{number}' -> 'episodio/{slug}'
}
```

### FTS5: `episodes_fts`
```sql
CREATE VIRTUAL TABLE episodes_fts USING fts5(
  series_id UNINDEXED,
  episode_id UNINDEXED,
  episode_number UNINDEXED,
  season UNINDEXED,
  title,
  content_html,
  meta,
  tokenize = 'unicode61 remove_diacritics 2'
);
-- Triggers AFTER INSERT/UPDATE/DELETE en episodes → sincronizan episodes_fts
```

## Scenarios (BDD)

### Scenario: Create series with type post
**Given** a user wants to create a blog series
**When** they POST `/api/admin/series` with `{slug: "blog", type: "post", title: "Mi Blog", ...}`
**Then** a series row is created with `type = 'post'`
**And** `default_season = 1`
**And** `status = 'published'`

### Scenario: Create series with type podcast
**Given** a user wants to create a podcast series
**When** they POST `/api/admin/series` with `{slug: "atareao", type: "podcast", title: "Atareao con Linux", ...}`
**Then** a series row is created with `type = 'podcast'`
**And** episodes will require `meta.audio` when published

### Scenario: Episode number is global per series
**Given** a series with 3 episodes (numbers 1,2,3)
**When** creating a 4th episode
**Then** its `number = 4` (auto-generated via `SELECT MAX(number)+1`)
**And** `season` defaults to 1
**And** `slug` must be unique within the series

### Scenario: Episode meta varies by series type
**Given** a podcast series
**When** creating an episode with `meta.audio = {url: "...", duration: 1200}`
**Then** episode is valid
**And** if `meta.audio` missing on publish → validation error

**Given** a show series
**When** creating an episode with `meta.video = {url: "...", platform: "youtube", embed_id: "abc123"}`
**Then** episode is valid

**Given** a post series (tutorial)
**When** creating an episode with `meta.software = {repo_url: "...", license: "MIT"}`
**Then** episode is valid

### Scenario: FTS5 search returns unified results
**Given** episodes exist across blog, podcast, and tutorial series
**When** searching "docker" via `EpisodeRepo::search_fts("docker", 0, 20)`
**Then** results include episodes from all series types
**And** ordered by relevance (FTS5 rank)
**And** each result includes `series_id`, `episode_number`, `season`, `title`

### Scenario: Migration maps legacy post_type correctly
**Given** legacy `posts` table with 7 post_types
**When** running migration UP
**Then** `post` (blog) → series type 'post', episodes with season=year
**And** `tutorial` → series type 'post' or 'show', season=1
**And** `podcast_episode` → series type 'podcast', season=podcast_season
**And** `software_profile` → series type 'post' (slug='aplicaciones'), season=1
**And** `page` → `pages` table
**And** `redirect` → `redirects` with series_id where applicable
**And** `podcast` (container) → series, description migrated

### Scenario: Migration DOWN restores legacy schema
**Given** migrated database with series/episodes/pages
**When** running migration DOWN
**Then** `posts` table recreated with 7 post_types
**And** `podcast_episodes` and `software_profiles` restored
**And** data integrity preserved (counts match)
