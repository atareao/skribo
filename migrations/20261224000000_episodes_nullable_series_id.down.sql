-- Migration: Restore episodes.series_id to NOT NULL (DOWN)
-- PLAN-039: Revert episode nullable series_id

-- Recreate table with series_id NOT NULL again
CREATE TABLE episodes_old (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    series_id INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    season INTEGER NOT NULL DEFAULT 1,
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    content_md TEXT NOT NULL DEFAULT '',
    content_html TEXT NOT NULL DEFAULT '',
    excerpt TEXT,
    seo_title TEXT,
    seo_description TEXT,
    seo_json_ld TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'scheduled', 'archived')),
    published_at TEXT,
    scheduled_at TEXT,
    meta TEXT NOT NULL DEFAULT '{}',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    canonical_url TEXT,
    og_title TEXT,
    og_description TEXT,
    robots_noindex INTEGER NOT NULL DEFAULT 0,
    focus_keyword TEXT,
    template_name TEXT NOT NULL DEFAULT 'episode.html',
    UNIQUE(series_id, slug),
    UNIQUE(series_id, number)
);

-- Copy data, setting series_id to a default value where NULL
INSERT INTO episodes_old (
    id, series_id, number, season, slug, title, content_md, content_html,
    excerpt, seo_title, seo_description, seo_json_ld, status, published_at,
    scheduled_at, meta, sort_order, created_at, updated_at,
    canonical_url, og_title, og_description, robots_noindex, focus_keyword,
    template_name
)
SELECT
    id,
    COALESCE(series_id, 1),  -- Use series 1 as fallback for NULL values
    number, season, slug, title, content_md, content_html,
    excerpt, seo_title, seo_description, seo_json_ld, status, published_at,
    scheduled_at, meta, sort_order, created_at, updated_at,
    canonical_url, og_title, og_description, robots_noindex, focus_keyword,
    template_name
FROM episodes;

-- Drop new table and rename old one
DROP TABLE episodes;
ALTER TABLE episodes_old RENAME TO episodes;

-- Recreate indexes
CREATE INDEX IF NOT EXISTS idx_episodes_series_status_pub ON episodes(series_id, status, published_at);
CREATE INDEX IF NOT EXISTS idx_episodes_season ON episodes(series_id, season);