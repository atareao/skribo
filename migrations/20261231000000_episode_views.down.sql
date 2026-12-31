-- Requiere SQLite >= 3.35.0 (ALTER TABLE DROP COLUMN)
DROP TABLE IF EXISTS episode_view_log;
ALTER TABLE episodes DROP COLUMN views;