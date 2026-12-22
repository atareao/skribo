-- Add hits counter to redirects (issue #90)
ALTER TABLE redirects ADD COLUMN hits INTEGER NOT NULL DEFAULT 0;
