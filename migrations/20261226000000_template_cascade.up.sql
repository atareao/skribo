-- Migration: Template cascade (UP) — issue #116
-- 1) series.template TEXT NOT NULL DEFAULT 'series.html' (landing de la serie)
--    y series.episode_template TEXT nullable (default de episodios de la serie).
-- 2) episodes.template_name → episodes.template (nullable, SIN default):
--    SQLite no permite quitar NOT NULL/DEFAULT con ALTER, así que se
--    reconstruye la tabla (mismo patrón que 20261224000000). Los valores
--    'episode.html' (y vacíos) se convierten a NULL; el resto se conserva.

-- ── 1. series: columnas de plantilla ────────────────────────────────────
ALTER TABLE series ADD COLUMN template TEXT NOT NULL DEFAULT 'series.html';
ALTER TABLE series ADD COLUMN episode_template TEXT;

-- ── 2. episodes: reconstrucción con template nullable sin default ──────
CREATE TABLE episodes_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    series_id INTEGER REFERENCES series(id) ON DELETE CASCADE,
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
    canonical_url TEXT,
    og_title TEXT,
    og_description TEXT,
    robots_noindex INTEGER NOT NULL DEFAULT 0,
    focus_keyword TEXT,
    template TEXT,
    UNIQUE(series_id, slug),
    UNIQUE(series_id, number)
);

INSERT INTO episodes_new (
    id, series_id, number, season, slug, title, content_md, content_html,
    excerpt, seo_title, seo_description, seo_json_ld, status, published_at,
    scheduled_at, meta, sort_order, created_at, updated_at,
    canonical_url, og_title, og_description, robots_noindex, focus_keyword,
    template
)
SELECT
    id, series_id, number, season, slug, title, content_md, content_html,
    excerpt, seo_title, seo_description, seo_json_ld, status, published_at,
    scheduled_at, meta, sort_order, created_at, updated_at,
    canonical_url, og_title, og_description, robots_noindex, focus_keyword,
    CASE WHEN template_name = 'episode.html' OR template_name = '' THEN NULL ELSE template_name END
FROM episodes;

DROP TABLE episodes;
ALTER TABLE episodes_new RENAME TO episodes;

-- ── 3. Recrear índices (se pierden al DROP de episodes) ────────────────
CREATE INDEX IF NOT EXISTS idx_episodes_series_status_pub ON episodes(series_id, status, published_at);
CREATE INDEX IF NOT EXISTS idx_episodes_season ON episodes(series_id, season);

-- ── 4. Recrear triggers FTS (se pierden al DROP de episodes) ───────────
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

-- ── 5. Resincronizar el índice FTS con los datos existentes ────────────
DELETE FROM episodes_fts;
INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
SELECT id, series_id, id, number, season, title, content_html, meta FROM episodes;
