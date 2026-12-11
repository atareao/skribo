-- Migración inicial de Skribo
-- PRAGMAs se aplican en el código Rust al abrir la conexión

-- 1. Configuración dinámica y secretos
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    is_secret INTEGER NOT NULL DEFAULT 0,
    category TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 2. Tabla unificada de contenidos
CREATE TABLE posts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    post_type TEXT NOT NULL CHECK (
        post_type IN ('post', 'page', 'tutorial', 'chapter', 'podcast', 'application', 'software')
    ),
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    excerpt TEXT,
    content_md TEXT,
    content_html TEXT NOT NULL,
    toc_json TEXT,
    reading_time_mins INTEGER NOT NULL DEFAULT 1,
    featured_image TEXT,
    featured_image_alt TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'scheduled')),
    published_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    tutorial_id INTEGER REFERENCES posts(id) ON DELETE CASCADE,
    chapter_order INTEGER,
    module_name TEXT,
    tutorial_status TEXT CHECK (tutorial_status IN ('in_progress', 'completed') OR tutorial_status IS NULL),
    show_in_nav INTEGER NOT NULL DEFAULT 0,
    nav_order INTEGER NOT NULL DEFAULT 0,
    template_variant TEXT NOT NULL DEFAULT 'default',
    mastodon_post_url TEXT,
    mastodon_post_id TEXT,
    mastodon_last_synced_at TEXT,
    allow_comments INTEGER NOT NULL DEFAULT 1,
    searchable INTEGER NOT NULL DEFAULT 1,
    noindex INTEGER NOT NULL DEFAULT 0,
    meta_title TEXT,
    meta_description TEXT,
    canonical_override TEXT
);

CREATE UNIQUE INDEX idx_posts_slug_root ON posts(slug) WHERE post_type IN ('post', 'page');
CREATE UNIQUE INDEX idx_posts_slug_tutorial ON posts(slug) WHERE post_type = 'tutorial';
CREATE UNIQUE INDEX idx_posts_slug_podcast ON posts(slug) WHERE post_type = 'podcast';
CREATE UNIQUE INDEX idx_posts_slug_application ON posts(slug) WHERE post_type = 'application';
CREATE UNIQUE INDEX idx_posts_slug_software ON posts(slug) WHERE post_type = 'software';
CREATE UNIQUE INDEX idx_posts_slug_chapter ON posts(tutorial_id, slug) WHERE post_type = 'chapter';

CREATE INDEX idx_posts_feed ON posts(post_type, status, published_at DESC);
CREATE INDEX idx_posts_chapters_order ON posts(tutorial_id, chapter_order ASC) WHERE post_type = 'chapter';
CREATE INDEX idx_posts_nav ON posts(nav_order ASC) WHERE post_type = 'page' AND show_in_nav = 1 AND status = 'published';
CREATE INDEX idx_posts_scheduled ON posts(published_at ASC) WHERE status = 'scheduled';
CREATE INDEX idx_posts_mastodon ON posts(mastodon_post_id) WHERE mastodon_post_id IS NOT NULL AND status = 'published';

-- 3. Metadatos podcast
CREATE TABLE podcast_episodes (
    post_id INTEGER PRIMARY KEY REFERENCES posts(id) ON DELETE CASCADE,
    episode_number INTEGER NOT NULL,
    season_number INTEGER NOT NULL DEFAULT 1,
    audio_url TEXT NOT NULL,
    audio_mime TEXT NOT NULL DEFAULT 'audio/mpeg',
    audio_size_bytes INTEGER NOT NULL,
    duration_seconds INTEGER NOT NULL,
    explicit INTEGER NOT NULL DEFAULT 0,
    chapters_json TEXT,
    downloads_count INTEGER NOT NULL DEFAULT 0
);

-- 4. Metadatos software
CREATE TABLE software_profiles (
    post_id INTEGER PRIMARY KEY REFERENCES posts(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('application', 'software')),
    tagline TEXT,
    version TEXT,
    license TEXT,
    repo_url TEXT,
    homepage_url TEXT,
    download_url TEXT,
    package_install_cmd TEXT,
    platforms_json TEXT,
    tech_stack_json TEXT,
    project_status TEXT DEFAULT 'active' CHECK (project_status IN ('active', 'beta', 'archived')),
    icon_url TEXT
);

-- 5. Taxonomías
CREATE TABLE terms (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    taxonomy TEXT NOT NULL CHECK (taxonomy IN ('category', 'tag')),
    slug TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    UNIQUE(taxonomy, slug)
);

CREATE TABLE post_terms (
    post_id INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    term_id INTEGER NOT NULL REFERENCES terms(id) ON DELETE CASCADE,
    PRIMARY KEY (post_id, term_id)
);

CREATE INDEX idx_post_terms_term ON post_terms(term_id, post_id);

-- 6. Comentarios
CREATE TABLE comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    post_id INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    parent_id INTEGER REFERENCES comments(id) ON DELETE CASCADE,
    source TEXT NOT NULL DEFAULT 'web' CHECK (source IN ('web', 'mastodon')),
    external_id TEXT UNIQUE,
    external_url TEXT,
    author_name TEXT NOT NULL,
    author_handle TEXT,
    author_email TEXT,
    author_url TEXT,
    author_avatar_url TEXT,
    is_author INTEGER NOT NULL DEFAULT 0,
    notify_replies INTEGER NOT NULL DEFAULT 0,
    unsubscribe_token TEXT NOT NULL,
    content_md TEXT,
    content_html TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('approved', 'pending', 'spam')),
    ip_hash TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_comments_post_approved ON comments(post_id, created_at ASC) WHERE status = 'approved';
CREATE INDEX idx_comments_status_date ON comments(status, created_at DESC);
CREATE INDEX idx_comments_email_approved ON comments(author_email) WHERE status = 'approved';

-- 7. Mensajes de contacto
CREATE TABLE contact_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sender_name TEXT NOT NULL,
    sender_email TEXT NOT NULL,
    subject TEXT NOT NULL,
    message_md TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'unread' CHECK (status IN ('unread', 'read', 'archived', 'spam')),
    ip_hash TEXT,
    created_at TEXT NOT NULL
);

-- 8. Caché OpenGist
CREATE TABLE opengist_cache (
    gist_id TEXT PRIMARY KEY,
    title TEXT,
    files_json TEXT NOT NULL,
    gist_url TEXT NOT NULL,
    fetched_at TEXT NOT NULL
);

-- 9. Redirecciones
CREATE TABLE redirects (
    old_path TEXT PRIMARY KEY,
    new_path TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 301 CHECK (status_code IN (301, 302, 307, 308)),
    hits INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- 10. Biblioteca de medios
CREATE TABLE media_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL UNIQUE,
    original_name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    alt_text TEXT,
    created_at TEXT NOT NULL
);

-- 11. FTS5
CREATE VIRTUAL TABLE posts_fts USING fts5(
    post_id UNINDEXED,
    title,
    excerpt,
    plain_text,
    tokenize = 'unicode61 remove_diacritics 2'
);
