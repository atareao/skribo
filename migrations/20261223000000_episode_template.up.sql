-- Migration: Add template_name to episodes
-- Allows episodes to use custom templates (like pages do)

ALTER TABLE episodes ADD COLUMN template_name TEXT NOT NULL DEFAULT 'episode.html';

-- Update the trigger for episodes_fts to include template_name if needed
-- (template_name is not indexed in FTS, so no change needed there)
