-- Metadatos extendidos de media (la tabla media_files se crea en 0001_init.sql).
ALTER TABLE media_files ADD COLUMN sha256 TEXT;
ALTER TABLE media_files ADD COLUMN variants TEXT NOT NULL DEFAULT '[]';

CREATE UNIQUE INDEX IF NOT EXISTS idx_media_sha256
    ON media_files(sha256)
    WHERE sha256 IS NOT NULL;
