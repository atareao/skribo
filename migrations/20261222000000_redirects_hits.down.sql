-- Remove hits counter from redirects (issue #90)
ALTER TABLE redirects DROP COLUMN hits;
