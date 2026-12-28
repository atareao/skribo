-- Migration: Add SEO/extra fields to episodes (UP)
-- The Episode model/repo select and bind these columns; the base
-- `series_episodes_refactor` schema predates them.

ALTER TABLE episodes ADD COLUMN canonical_url TEXT;
ALTER TABLE episodes ADD COLUMN og_title TEXT;
ALTER TABLE episodes ADD COLUMN og_description TEXT;
ALTER TABLE episodes ADD COLUMN robots_noindex INTEGER NOT NULL DEFAULT 0;
ALTER TABLE episodes ADD COLUMN focus_keyword TEXT;
