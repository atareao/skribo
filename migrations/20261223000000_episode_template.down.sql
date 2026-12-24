-- Migration: Remove template_name from episodes (DOWN)

-- SQLite doesn't support DROP COLUMN directly, so we need to recreate the table
-- This is a simplified DOWN - in practice you'd backup data first
CREATE TABLE episodes_new (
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
    UNIQUE(series_id, slug),
    UNIQUE(series_id, number)
);

INSERT INTO episodes_new (id, series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, seo_json_ld, status, published_at, scheduled_at, meta, sort_order, created_at, updated_at)
SELECT id, series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, seo_json_ld, status, published_at, scheduled_at, meta, sort_order, created_at, updated_at FROM episodes;

DROP TABLE episodes;
ALTER TABLE episodes_new RENAME TO episodes;

CREATE INDEX IF NOT EXISTS idx_episodes_series_status_pub ON episodes(series_id, status, published_at);
CREATE INDEX IF NOT EXISTS idx_episodes_season ON episodes(series_id, season);

-- Recreate FTS triggers
CREATE TRIGGER IF NOT EXISTS episodes_fts_insert AFTER INSERT ON episodes BEGIN
    INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
    VALUES (new.id, new.series_id, new.id, new.number, new.season, new.title, new.content_html, new.meta);
END;

CREATE TRIGGER IF NOT EXISTS episodes_fts_delete AFTER DELETE ON episodes BEGIN
    DELETE FROM episodes_fts WHERE rowid = old.id;
END;

CREATE TRIGGER IF NOT EXISTS episodes_fts_update AFTER UPDATE ON episodes BEGIN
    DELETE FROM episodes_fts WHERE rowid = old.id;
    INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
    VALUES (new.id, new.series_id, new.id, new.number, new.season, new.title, new.content_html, new.meta);
END;
