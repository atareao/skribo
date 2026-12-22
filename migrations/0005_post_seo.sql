-- Migración 0005: Campos SEO por contenido en tabla posts

-- Añadir columnas SEO a posts (todas nullable, robots_noindex default 0)
ALTER TABLE posts ADD COLUMN meta_title TEXT;
ALTER TABLE posts ADD COLUMN meta_description TEXT;
ALTER TABLE posts ADD COLUMN canonical_url TEXT;
ALTER TABLE posts ADD COLUMN og_title TEXT;
ALTER TABLE posts ADD COLUMN og_description TEXT;
ALTER TABLE posts ADD COLUMN og_image_id TEXT REFERENCES media_files(id) ON DELETE SET NULL;
ALTER TABLE posts ADD COLUMN robots_noindex INTEGER NOT NULL DEFAULT 0 CHECK (robots_noindex IN (0, 1));
ALTER TABLE posts ADD COLUMN focus_keyword TEXT;

-- Índice para consultas por og_image_id (FK)
CREATE INDEX idx_posts_og_image_id ON posts(og_image_id);
