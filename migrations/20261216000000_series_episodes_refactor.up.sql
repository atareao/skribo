-- Migration: Series-Episodes Refactor (UP)
-- Creates new schema and migrates data from legacy posts/podcast_episodes/software_profiles.



-- ── series ──────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS series (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    type TEXT NOT NULL CHECK (type IN ('post', 'podcast', 'show')),
    title TEXT NOT NULL,
    description TEXT,
    description_html TEXT,
    cover_image TEXT,
    seo_title TEXT,
    seo_description TEXT,
    seo_json_ld TEXT,
    intro_content_md TEXT,
    intro_content_html TEXT,
    allow_comments_on_intro INTEGER NOT NULL DEFAULT 0,
    default_season INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'archived')),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- ── episodes ────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS episodes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    series_id INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    season INTEGER NOT NULL DEFAULT 1,
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    content_md TEXT NOT NULL DEFAULT '',
    content_html TEXT NOT NULL DEFAULT '',
    excerpt TEXT,
    seo_title TEXT,
    seo_description TEXT,
    seo_json_ld TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'scheduled', 'archived')),
    published_at TEXT,
    scheduled_at TEXT,
    meta TEXT NOT NULL DEFAULT '{}',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(series_id, slug),
    UNIQUE(series_id, number)
);

CREATE INDEX IF NOT EXISTS idx_episodes_series_status_pub ON episodes(series_id, status, published_at);
CREATE INDEX IF NOT EXISTS idx_episodes_season ON episodes(series_id, season);

-- ── pages ───────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS pages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    content_md TEXT NOT NULL DEFAULT '',
    content_html TEXT NOT NULL DEFAULT '',
    seo_title TEXT,
    seo_description TEXT,
    seo_json_ld TEXT,
    status TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('draft', 'published', 'archived')),
    template TEXT NOT NULL DEFAULT 'page.html.j2',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Migrate pages 1:1 from legacy posts
INSERT OR IGNORE INTO pages (slug, title, content_md, content_html, seo_title, seo_description, seo_json_ld, status, template, created_at, updated_at)
SELECT p.slug, p.title, p.content_md, p.content_html,
       p.meta_title, p.meta_description, NULL,
       CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'published' END,
       COALESCE(NULLIF(p.template_name, ''), 'page.html.j2'),
       p.created_at, p.updated_at
FROM posts p
WHERE p.post_type = 'page';

-- ── comments (new shape) ────────────────────────────────────────────────
-- Backup legacy comments shape once (no-op on re-run). New-shape comments are a
-- new feature; post-migration comments are not carried over (see note) but the
-- legacy backup for DOWN is always retained.
CREATE TABLE IF NOT EXISTS comments_legacy AS SELECT * FROM comments;
DROP TABLE IF EXISTS comments;
CREATE TABLE comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    episode_id INTEGER REFERENCES episodes(id) ON DELETE CASCADE,
    parent_id INTEGER REFERENCES comments(id) ON DELETE CASCADE,
    author_name TEXT NOT NULL,
    author_email TEXT,
    author_url TEXT,
    content_md TEXT NOT NULL DEFAULT '',
    content_html TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'spam')),
    mastodon_url TEXT,
    mastodon_account TEXT,
    ip_hash TEXT,
    user_agent TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- ── redirects: rebuild with series_id + pattern ─────────────────────────
DROP TABLE IF EXISTS redirects_new;
CREATE TABLE redirects_new (
    id TEXT PRIMARY KEY,
    from_path TEXT NOT NULL UNIQUE,
    to_path TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 301 CHECK (status_code IN (301, 302, 307, 308)),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    series_id INTEGER REFERENCES series(id) ON DELETE SET NULL,
    pattern TEXT
);
INSERT OR IGNORE INTO redirects_new (id, from_path, to_path, status_code, created_at, updated_at)
    SELECT id, from_path, to_path, status_code, created_at, updated_at FROM redirects;
DROP TABLE IF EXISTS redirects;
ALTER TABLE redirects_new RENAME TO redirects;

-- ── 1. Blog posts -> single "blog" series ───────────────────────────────
INSERT OR IGNORE INTO series (slug, type, title, description, default_season, status)
VALUES ('blog', 'post', 'Blog', 'Blog posts', 1, 'published');

INSERT OR IGNORE INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, status, published_at, meta, sort_order, created_at, updated_at)
SELECT
    (SELECT id FROM series WHERE slug = 'blog'),
    ROW_NUMBER() OVER (ORDER BY COALESCE(p.published_at, p.created_at), p.id),
    CAST(strftime('%Y', COALESCE(p.published_at, p.created_at)) AS INTEGER),
    p.slug,
    p.title,
    p.content_md,
    p.content_html,
    p.summary,
    p.meta_title,
    p.meta_description,
    CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'draft' END,
    p.published_at,
    json_object('gist_id', NULL, 'toc', json('[]'), 'custom', json('{}')),
    0,
    p.created_at,
    p.updated_at
FROM posts p
WHERE p.post_type = 'post';

-- ── 2. Tutorial containers -> series (type 'show'), chapters -> episodes ─
INSERT OR IGNORE INTO series (slug, type, title, description, description_html, seo_title, seo_description, default_season, status, created_at, updated_at)
SELECT
    p.slug,
    'show',
    p.title,
    p.summary,
    p.content_html,
    p.meta_title,
    p.meta_description,
    1,
    CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'draft' END,
    p.created_at,
    p.updated_at
FROM posts p
WHERE p.post_type = 'tutorial';

INSERT OR IGNORE INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, status, published_at, meta, sort_order, created_at, updated_at)
SELECT
    s.id,
    COALESCE(c.chapter_order, ROW_NUMBER() OVER (PARTITION BY c.tutorial_id ORDER BY c.chapter_order, c.created_at, c.id)),
    1,
    c.slug,
    c.title,
    c.content_md,
    c.content_html,
    c.summary,
    c.meta_title,
    c.meta_description,
    CASE WHEN c.status IN ('draft','published','archived') THEN c.status ELSE 'draft' END,
    c.published_at,
    json_object('gist_id', NULL, 'toc', json('[]'), 'custom', json('{}')),
    COALESCE(c.chapter_order, 0),
    c.created_at,
    c.updated_at
FROM posts c
JOIN posts t ON t.id = c.tutorial_id
JOIN series s ON s.slug = t.slug AND s.type = 'show'
WHERE c.post_type = 'chapter';

-- ── 3. Podcast containers -> series, podcast episode posts -> episodes ───
-- Podcast containers: posts of type 'podcast' with NO podcast_episodes row
INSERT OR IGNORE INTO series (slug, type, title, description, description_html, seo_title, seo_description, default_season, status, created_at, updated_at)
SELECT
    p.slug,
    'podcast',
    p.title,
    p.summary,
    p.content_html,
    p.meta_title,
    p.meta_description,
    1,
    CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'draft' END,
    p.created_at,
    p.updated_at
FROM posts p
WHERE p.post_type = 'podcast'
  AND NOT EXISTS (SELECT 1 FROM podcast_episodes pe WHERE pe.post_id = p.id);

INSERT OR IGNORE INTO series (slug, type, title, description, default_season, status)
SELECT 'podcast', 'podcast', 'Podcast', 'Podcast episodes', 1, 'published'
WHERE EXISTS (SELECT 1 FROM posts p JOIN podcast_episodes pe ON pe.post_id = p.id WHERE p.post_type = 'podcast')
  AND NOT EXISTS (SELECT 1 FROM series WHERE type = 'podcast');

INSERT OR IGNORE INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, status, published_at, meta, sort_order, created_at, updated_at)
SELECT
    COALESCE(
        (SELECT s.id FROM series s WHERE s.type = 'podcast' AND s.slug = (
            SELECT p2.slug FROM posts p2
            WHERE p2.post_type = 'podcast'
              AND NOT EXISTS (SELECT 1 FROM podcast_episodes pe2 WHERE pe2.post_id = p2.id)
            ORDER BY p2.created_at LIMIT 1
        )),
        (SELECT s.id FROM series s WHERE s.type = 'podcast' ORDER BY s.id LIMIT 1)
    ),
    ROW_NUMBER() OVER (ORDER BY COALESCE(pe.episode_number, 999999), p.published_at, p.id),
    COALESCE(pe.season_number, 1),
    p.slug,
    p.title,
    p.content_md,
    p.content_html,
    p.summary,
    p.meta_title,
    p.meta_description,
    CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'draft' END,
    p.published_at,
    json_object(
        'audio', json_object(
            'url', pe.audio_url,
            'duration', pe.duration_seconds,
            'guid', pe.guid,
            'size_bytes', NULL,
            'mime', pe.audio_type
        ),
        'video', NULL,
        'software', NULL,
        'gist_id', NULL,
        'toc', json('[]'),
        'custom', json('{}')
    ),
    COALESCE(pe.episode_number, 0),
    p.created_at,
    p.updated_at
FROM posts p
JOIN podcast_episodes pe ON pe.post_id = p.id
WHERE p.post_type = 'podcast';

-- ── 4. Software profiles -> "aplicaciones" series ───────────────────────
INSERT OR IGNORE INTO series (slug, type, title, description, default_season, status)
VALUES ('aplicaciones', 'post', 'Aplicaciones', 'Software profiles', 1, 'published');

INSERT OR IGNORE INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, status, published_at, meta, sort_order, created_at, updated_at)
SELECT
    (SELECT id FROM series WHERE slug = 'aplicaciones'),
    ROW_NUMBER() OVER (ORDER BY p.title COLLATE NOCASE, p.id),
    1,
    p.slug,
    p.title,
    p.content_md,
    p.content_html,
    p.summary,
    p.meta_title,
    p.meta_description,
    CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'draft' END,
    p.published_at,
    json_object(
        'audio', NULL,
        'video', NULL,
        'software', json_object(
            'repo_url', sp.repository_url,
            'license', sp.license,
            'category', NULL,
            'stars', NULL,
            'language', NULL
        ),
        'gist_id', NULL,
        'toc', json('[]'),
        'custom', json('{}')
    ),
    0,
    p.created_at,
    p.updated_at
FROM posts p
JOIN software_profiles sp ON sp.post_id = p.id
WHERE p.post_type = 'software';

-- ── 5. Notes (legacy type not in spec) -> blog series as fallback ───────
INSERT OR IGNORE INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, seo_title, seo_description, status, published_at, meta, sort_order, created_at, updated_at)
SELECT
    (SELECT id FROM series WHERE slug = 'blog'),
    (SELECT COALESCE(MAX(number), 0) FROM episodes WHERE series_id = (SELECT id FROM series WHERE slug = 'blog'))
      + ROW_NUMBER() OVER (ORDER BY COALESCE(p.published_at, p.created_at), p.id),
    CAST(strftime('%Y', COALESCE(p.published_at, p.created_at)) AS INTEGER),
    p.slug,
    p.title,
    p.content_md,
    p.content_html,
    p.summary,
    p.meta_title,
    p.meta_description,
    CASE WHEN p.status IN ('draft','published','archived') THEN p.status ELSE 'draft' END,
    p.published_at,
    json_object('gist_id', NULL, 'toc', json('[]'), 'custom', json('{}')),
    0,
    p.created_at,
    p.updated_at
FROM posts p
WHERE p.post_type = 'note';

-- ── 6. Redirects: assign series_id and pattern ──────────────────────────
-- Map tutorial redirects to the tutorial series
UPDATE redirects
SET series_id = (
    SELECT s.id FROM series s
    WHERE s.type = 'show'
      AND (
        redirects.from_path LIKE '%/' || s.slug || '/%'
        OR redirects.from_path LIKE '%/' || s.slug
        OR redirects.to_path LIKE '%/' || s.slug || '/%'
      )
    LIMIT 1
)
WHERE series_id IS NULL
  AND EXISTS (
    SELECT 1 FROM series s
    WHERE s.type = 'show'
      AND (
        redirects.from_path LIKE '%/' || s.slug || '/%'
        OR redirects.from_path LIKE '%/' || s.slug
        OR redirects.to_path LIKE '%/' || s.slug || '/%'
      )
  );

UPDATE redirects SET pattern = 'episodio/{slug}' WHERE series_id IS NOT NULL AND (pattern IS NULL OR pattern = '');

-- ── 7. episodes_fts: populate + triggers ────────────────────────────────
CREATE VIRTUAL TABLE IF NOT EXISTS episodes_fts USING fts5(
    series_id UNINDEXED,
    episode_id UNINDEXED,
    episode_number UNINDEXED,
    season UNINDEXED,
    title,
    content_html,
    meta,
    tokenize = 'unicode61 remove_diacritics 2'
);

DELETE FROM episodes_fts;
INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
SELECT id, series_id, id, number, season, title, content_html, meta FROM episodes;

CREATE TRIGGER IF NOT EXISTS episodes_fts_insert AFTER INSERT ON episodes BEGIN
    INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
    VALUES (new.id, new.series_id, new.id, new.number, new.season, new.title, new.content_html, new.meta);
END;

CREATE TRIGGER IF NOT EXISTS episodes_fts_delete AFTER DELETE ON episodes BEGIN
    DELETE FROM episodes_fts WHERE rowid = old.id;
END;

CREATE TRIGGER IF NOT EXISTS episodes_fts_update AFTER UPDATE ON episodes BEGIN
    DELETE FROM episodes_fts WHERE rowid = old.id;
    INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
    VALUES (new.id, new.series_id, new.id, new.number, new.season, new.title, new.content_html, new.meta);
END;

-- ── 8. episode_terms: relación episodios <-> términos ─────────────────
CREATE TABLE IF NOT EXISTS episode_terms (
    episode_id INTEGER NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    term_id TEXT NOT NULL REFERENCES terms(id) ON DELETE CASCADE,
    PRIMARY KEY (episode_id, term_id)
);

-- ── 9. Backup legacy tables for DOWN, then drop originals ───────────────
DROP TABLE IF EXISTS _legacy_podcast_episodes;
CREATE TABLE IF NOT EXISTS _legacy_podcast_episodes AS SELECT * FROM podcast_episodes;
DROP TABLE IF EXISTS _legacy_redirects;
CREATE TABLE IF NOT EXISTS _legacy_redirects AS SELECT id, from_path, to_path, status_code, created_at, updated_at FROM redirects;



PRAGMA foreign_keys = ON;
