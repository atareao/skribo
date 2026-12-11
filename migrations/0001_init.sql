-- Migración inicial: esquema completo del dominio Skribo

-- Tabla settings: configuración dinámica con soporte de secretos
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL DEFAULT '',
    is_secret INTEGER NOT NULL DEFAULT 0 CHECK (is_secret IN (0, 1)),
    category TEXT NOT NULL DEFAULT 'general',
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    description TEXT
);

-- Índice para consultas por categoría
CREATE INDEX idx_settings_category ON settings(category);

-- Tabla posts: contenido principal (7 tipos)
CREATE TABLE posts (
    id TEXT PRIMARY KEY,                    -- UUID v7
    slug TEXT NOT NULL,
    post_type TEXT NOT NULL CHECK (post_type IN (
        'post', 'page', 'tutorial', 'chapter', 'podcast', 'software', 'note'
    )),
    title TEXT NOT NULL,
    summary TEXT,
    content_md TEXT NOT NULL DEFAULT '',
    content_html TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'archived')),
    visibility TEXT NOT NULL DEFAULT 'public' CHECK (visibility IN ('public', 'private', 'password')),
    password_hash TEXT,
    published_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    tutorial_id TEXT REFERENCES posts(id) ON DELETE SET NULL,
    chapter_order INTEGER DEFAULT 0,
    UNIQUE(post_type, slug)
);

-- Índices para posts
CREATE INDEX idx_posts_type_status ON posts(post_type, status);
CREATE INDEX idx_posts_published_at ON posts(published_at DESC);
CREATE INDEX idx_posts_tutorial ON posts(tutorial_id, chapter_order);

-- FTS5 para búsqueda full-text
CREATE VIRTUAL TABLE posts_fts USING fts5(
    title, summary, content_md,
    content='posts',
    content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);

-- Triggers para mantener posts_fts sincronizado
CREATE TRIGGER posts_fts_insert AFTER INSERT ON posts BEGIN
    INSERT INTO posts_fts(rowid, title, summary, content_md)
    VALUES (new.rowid, new.title, new.summary, new.content_md);
END;

CREATE TRIGGER posts_fts_delete AFTER DELETE ON posts BEGIN
    INSERT INTO posts_fts(posts_fts, rowid, title, summary, content_md)
    VALUES ('delete', old.rowid, old.title, old.summary, old.content_md);
END;

CREATE TRIGGER posts_fts_update AFTER UPDATE ON posts BEGIN
    INSERT INTO posts_fts(posts_fts, rowid, title, summary, content_md)
    VALUES ('delete', old.rowid, old.title, old.summary, old.content_md);
    INSERT INTO posts_fts(rowid, title, summary, content_md)
    VALUES (new.rowid, new.title, new.summary, new.content_md);
END;

-- Tabla podcast_episodes: metadatos 1:1 con posts tipo podcast
CREATE TABLE podcast_episodes (
    post_id TEXT PRIMARY KEY REFERENCES posts(id) ON DELETE CASCADE,
    audio_url TEXT NOT NULL,
    audio_type TEXT NOT NULL DEFAULT 'audio/mpeg',
    duration_seconds INTEGER NOT NULL DEFAULT 0,
    episode_number INTEGER,
    season_number INTEGER,
    episode_type TEXT DEFAULT 'full' CHECK (episode_type IN ('full', 'trailer', 'bonus')),
    explicit INTEGER NOT NULL DEFAULT 0 CHECK (explicit IN (0, 1)),
    guid TEXT UNIQUE,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Tabla software_profiles: metadatos 1:1 con posts tipo software
CREATE TABLE software_profiles (
    post_id TEXT PRIMARY KEY REFERENCES posts(id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    license TEXT,
    repository_url TEXT,
    download_url TEXT,
    changelog_md TEXT,
    changelog_html TEXT,
    requirements_md TEXT,
    requirements_html TEXT,
    platform TEXT NOT NULL DEFAULT 'any' CHECK (platform IN ('linux', 'macos', 'windows', 'any')),
    architecture TEXT NOT NULL DEFAULT 'any' CHECK (architecture IN ('x86_64', 'aarch64', 'any')),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Taxonomía: terms
CREATE TABLE terms (
    id TEXT PRIMARY KEY,                    -- UUID v7
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    taxonomy TEXT NOT NULL CHECK (taxonomy IN ('category', 'tag', 'series')),
    description TEXT,
    parent_id TEXT REFERENCES terms(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_terms_taxonomy ON terms(taxonomy);
CREATE INDEX idx_terms_parent ON terms(parent_id);

-- Relación posts <-> terms (many-to-many)
CREATE TABLE post_terms (
    post_id TEXT NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    term_id TEXT NOT NULL REFERENCES terms(id) ON DELETE CASCADE,
    PRIMARY KEY (post_id, term_id)
);

-- Comentarios (incluye federados de Mastodon)
CREATE TABLE comments (
    id TEXT PRIMARY KEY,                    -- UUID v7
    post_id TEXT NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    parent_id TEXT REFERENCES comments(id) ON DELETE CASCADE,
    author_name TEXT NOT NULL,
    author_email TEXT,
    author_url TEXT,
    author_avatar TEXT,
    content_md TEXT NOT NULL,
    content_html TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'spam', 'trash')),
    is_federated INTEGER NOT NULL DEFAULT 0 CHECK (is_federated IN (0, 1)),
    federated_source TEXT,                  -- ej. 'mastodon'
    federated_id TEXT,                      -- ID en la red federada
    federated_url TEXT,                     -- URL del comentario original
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_comments_post ON comments(post_id, status);
CREATE INDEX idx_comments_parent ON comments(parent_id);

-- Mensajes de contacto
CREATE TABLE contact_messages (
    id TEXT PRIMARY KEY,                    -- UUID v7
    name TEXT NOT NULL,
    email TEXT NOT NULL,
    subject TEXT,
    message_md TEXT NOT NULL,
    message_html TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'read', 'replied', 'archived', 'spam')),
    ip_hash TEXT,
    user_agent TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_contact_status ON contact_messages(status);

-- Cache de OpenGist (para shortcode {{gist:ID}})
CREATE TABLE opengist_cache (
    gist_id TEXT PRIMARY KEY,
    content TEXT NOT NULL,
    fetched_at TEXT NOT NULL DEFAULT (datetime('now')),
    expires_at TEXT NOT NULL
);

CREATE INDEX idx_opengist_expires ON opengist_cache(expires_at);

-- Redirects para SEO (consultados antes de 404)
CREATE TABLE redirects (
    id TEXT PRIMARY KEY,                    -- UUID v7
    from_path TEXT NOT NULL UNIQUE,
    to_path TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 301 CHECK (status_code IN (301, 302, 307, 308)),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_redirects_from ON redirects(from_path);

-- Archivos multimedia
CREATE TABLE media_files (
    id TEXT PRIMARY KEY,                    -- UUID v7
    filename TEXT NOT NULL,
    original_name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    alt_text TEXT,
    caption TEXT,
    post_id TEXT REFERENCES posts(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_media_post ON media_files(post_id);
