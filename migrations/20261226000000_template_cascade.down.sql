-- Migration: Template cascade (DOWN) — issue #116
-- Revierte 20261226000000_template_cascade:
-- 1) episodes.template → episodes.template_name NOT NULL DEFAULT 'episode.html'
--    (NULL → 'episode.html'; overrides conservados), reconstruyendo la tabla.
-- 2) series pierde las columnas template y episode_template.

-- ── 1. episodes: reconstrucción con template_name NOT NULL DEFAULT ─────
CREATE TABLE episodes_old (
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
    template_name TEXT NOT NULL DEFAULT 'episode.html',
    UNIQUE(series_id, slug),
    UNIQUE(series_id, number)
);

INSERT INTO episodes_old (
    id, series_id, number, season, slug, title, content_md, content_html,
    excerpt, seo_title, seo_description, seo_json_ld, status, published_at,
    scheduled_at, meta, sort_order, created_at, updated_at,
    canonical_url, og_title, og_description, robots_noindex, focus_keyword,
    template_name
)
SELECT
    id, series_id, number, season, slug, title, content_md, content_html,
    excerpt, seo_title, seo_description, seo_json_ld, status, published_at,
    scheduled_at, meta, sort_order, created_at, updated_at,
    canonical_url, og_title, og_description, robots_noindex, focus_keyword,
    COALESCE(template, 'episode.html')
FROM episodes;

DROP TABLE episodes;
ALTER TABLE episodes_old RENAME TO episodes;

-- ── 2. Recrear índices (se pierden al DROP de episodes) ────────────────
CREATE INDEX IF NOT EXISTS idx_episodes_series_status_pub ON episodes(series_id, status, published_at);
CREATE INDEX IF NOT EXISTS idx_episodes_season ON episodes(series_id, season);

-- ── 3. Recrear triggers FTS (se pierden al DROP de episodes) ───────────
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

-- ── 4. Resincronizar el índice FTS con los datos existentes ────────────
DELETE FROM episodes_fts;
INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta)
SELECT id, series_id, id, number, season, title, content_html, meta FROM episodes;

-- ── 5. series: eliminar columnas de plantilla ──────────────────────────
ALTER TABLE series DROP COLUMN template;
ALTER TABLE series DROP COLUMN episode_template;
