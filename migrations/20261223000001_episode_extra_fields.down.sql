-- Migration: Remove SEO/extra fields from episodes (DOWN)

ALTER TABLE episodes DROP COLUMN focus_keyword;
ALTER TABLE episodes DROP COLUMN robots_noindex;
ALTER TABLE episodes DROP COLUMN og_description;
ALTER TABLE episodes DROP COLUMN og_title;
ALTER TABLE episodes DROP COLUMN canonical_url;
