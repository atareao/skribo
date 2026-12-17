-- Migration: Series-Episodes Refactor (DOWN)
-- Drops new tables and restores legacy-compatible shape for comments/redirects.
-- Legacy posts/podcast_episodes/software_profiles are preserved by UP.

DROP TRIGGER IF EXISTS episodes_fts_insert;
DROP TRIGGER IF EXISTS episodes_fts_delete;
DROP TRIGGER IF EXISTS episodes_fts_update;
DROP TABLE IF EXISTS episodes_fts;

-- Drop new comments first (it references episodes)
DROP TABLE IF EXISTS comments;
DROP TABLE IF EXISTS episodes;
DROP TABLE IF EXISTS pages;

-- Restore legacy comments
ALTER TABLE comments_legacy RENAME TO comments;

-- Restore redirects (legacy shape, no series_id/pattern)
DROP TABLE IF EXISTS redirects;
CREATE TABLE IF NOT EXISTS redirects (
    id TEXT PRIMARY KEY,
    from_path TEXT NOT NULL UNIQUE,
    to_path TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 301 CHECK (status_code IN (301, 302, 307, 308)),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

DROP TABLE IF EXISTS series;
