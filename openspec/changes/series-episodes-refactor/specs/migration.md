# Spec Delta: Data Migration

## Contracts

### Migration Entry Point
```rust
// migrations/20261216000000_series_episodes_refactor.up.sql
// migrations/20261216000000_series_episodes_refactor.down.sql
```

### Mapping Rules (Legacy → New)

| Legacy `posts.post_type` | New `series.type` | New `episodes` mapping |
|---|---|---|
| `post` (blog) | `post` (slug=`blog`) | `season = year(published_at)`, `number = ROW_NUMBER() OVER (PARTITION BY series_id ORDER BY published_at)` |
| `tutorial` | `post` or `show` (por `tutorial_id`) | `season = 1`, `number = tutorial_order` |
| `podcast_episode` | `podcast` (por `podcast_id`) | `season = podcast_season`, `number = ROW_NUMBER() OVER (PARTITION BY series_id ORDER BY podcast_episode_number)` |
| `software_profile` | `post` (slug=`aplicaciones`) | `season = 1`, `number = ROW_NUMBER() ORDER BY title` |
| `page` | — | → `pages` table (1:1) |
| `redirect` | — | → `redirects` + `series_id` where path matches |
| `podcast` (container) | `podcast` (same slug) | — (no episodes; description → series.description) |

### Episode Meta Composition
```sql
-- For each migrated episode, meta = json_object(
    'audio', CASE WHEN p.post_type='podcast_episode' THEN json_object(
        'url', pe.audio_url, 'duration', pe.duration, 'guid', pe.guid,
        'size_bytes', pe.size_bytes, 'mime', pe.mime
    ) END,
    'video', NULL,  -- legacy no tiene video
    'software', CASE WHEN p.post_type='software_profile' THEN json_object(
        'repo_url', sp.repo_url, 'license', sp.license, 'category', sp.category,
        'stars', sp.stars, 'language', sp.language
    ) END,
    'gist_id', p.gist_id,
    'toc', p.toc_json,  -- array JSON
    'custom', '{}'
) FILTER (WHERE value IS NOT NULL)
```

### Indexes & Constraints Created
- `uq_episodes_series_slug` ON `episodes(series_id, slug)`
- `uq_episodes_series_number` ON `episodes(series_id, number)`
- `idx_episodes_series_status_pub` ON `episodes(series_id, status, published_at)`
- `idx_episodes_season` ON `episodes(series_id, season)`
- `episodes_fts` virtual table + 3 triggers

## Scenarios (BDD)

### Scenario: Migration UP creates all tables and migrates data
**Given** legacy database with posts (7 types), podcast_episodes, software_profiles, redirects
**When** running `sqlx migrate run` (UP)
**Then** tables `series`, `episodes`, `pages`, `comments`, `episodes_fts` exist
**And** `redirects` has new columns `series_id`, `pattern`
**And** series count = distinct groups (blog=1, tutorials=N, podcasts=M, aplicaciones=1)
**And** episodes count = posts count - pages count - podcast containers
**And** pages count = posts WHERE post_type='page'
**And** `episodes_fts` row count = episodes count
**And** legacy tables posts/podcast_episodes/software_profiles are PRESERVED (kept as backup for DOWN)

### Scenario: Blog posts get correct season (year)
**Given** blog post published 2024-03-15
**When** migration runs
**Then** episode `season = 2024`
**And** `number` correlates to chronological order within blog series

### Scenario: Podcast episodes preserve season/number
**Given** podcast_episode with `podcast_season=3`, `podcast_episode_number=5`
**When** migration runs
**Then** episode `season = 3`
**And** `number` = global position in that podcast series (not 5)

### Scenario: Tutorial episodes in single season
**Given** tutorial with 4 parts (tutorial_order 1..4)
**When** migration runs
**Then** 1 series created (type=post or show)
**And** 4 episodes with `season=1`, `number=1..4`

### Scenario: Software profiles go to "aplicaciones" series
**Given** 10 software_profile rows
**When** migration runs
**Then** 1 series `slug='aplicaciones'` type=post
**And** 10 episodes with `season=1`, `number=1..10` ordered by title
**And** each episode `meta.software` populated from software_profiles

### Scenario: Pages migrate 1:1
**Given** 3 pages (contacto, sobre-mi, 404)
**When** migration runs
**Then** 3 rows in `pages` with same slug, content, SEO

### Scenario: Redirects gain series_id
**Given** redirect from `/tutorial/docker/parte-1/` to `/docker/episodio/01-intro/`
**When** migration runs
**Then** redirect `series_id` = series for "docker" tutorial
**And** `pattern = 'episodio/{slug}'` (or similar)

### Scenario: Migration DOWN restores legacy exactly
**Given** migrated database
**When** running migration DOWN
**Then** `posts` table recreated with all 7 post_types
**And** `podcast_episodes` and `software_profiles` restored
**And** row counts match pre-migration
**And** data integrity: slugs, content, dates preserved

### Scenario: Migration is idempotent (safe to re-run)
**Given** migration UP already applied
**When** running UP again (or `sqlx migrate run` on clean DB)
**Then** no errors (IF NOT EXISTS / OR IGNORE)
**And** data not duplicated

### Scenario: FTS5 triggers fire on migrated data
**Given** migration UP completed
**When** INSERT/UPDATE/DELETE on `episodes`
**Then** `episodes_fts` synchronized automatically
**And** search works immediately
