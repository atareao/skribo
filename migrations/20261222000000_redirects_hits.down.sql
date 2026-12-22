-- Requiere SQLite >= 3.35.0 (ALTER TABLE DROP COLUMN)
-- Remove hits counter from redirects (issue #90)
ALTER TABLE redirects DROP COLUMN hits;
