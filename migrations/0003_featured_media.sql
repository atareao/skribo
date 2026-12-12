-- Imagen destacada de posts: FK a media_files con ON DELETE SET NULL.
ALTER TABLE posts ADD COLUMN featured_media_id TEXT REFERENCES media_files(id) ON DELETE SET NULL;
