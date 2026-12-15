-- Migración 0008: Temas CSS versionados (espejo de plantillas).
-- Modelo: css_themes (tema actual) + css_theme_versions (historial).

-- Historial de versiones por tema.
CREATE TABLE css_theme_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    theme_name TEXT NOT NULL,
    version INTEGER NOT NULL,
    css_content TEXT NOT NULL,
    note TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(theme_name, version)
);

CREATE INDEX idx_css_theme_versions_theme_name ON css_theme_versions(theme_name);

-- Tema vigente: current_version_id apunta a css_theme_versions.id.
-- is_active = 1 → se sirve en /api/css/active (exactamente uno, índice parcial único).
-- is_embedded = 1 solo para 'global' (original embebido en binario).
CREATE TABLE css_themes (
    name TEXT PRIMARY KEY,
    current_version_id INTEGER NOT NULL REFERENCES css_theme_versions(id),
    is_active INTEGER NOT NULL DEFAULT 0,
    is_embedded INTEGER NOT NULL DEFAULT 0,
    description TEXT,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Invariante: a lo sumo un tema activo.
CREATE UNIQUE INDEX idx_css_themes_active ON css_themes(is_active) WHERE is_active = 1;

-- Seed: SOLO tema 'global' embebido, versión 1 = static/css/main.css (== FALLBACK_CSS).
-- is_embedded=1, is_active=1.
INSERT INTO css_theme_versions (theme_name, version, css_content, note, created_by)
VALUES (
    'global',
    1,
    ':root{color-scheme:light dark;--fg:#1a1a1a;--bg:#fff;--accent:#2563eb;--muted:#6b7280;--border:#e5e7eb}
*{box-sizing:border-box}
body{margin:0;font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;line-height:1.6;color:var(--fg);background:var(--bg)}
.site-header{padding:1rem;border-bottom:1px solid var(--border)}
.site-header a{font-weight:700;color:var(--accent);text-decoration:none}
main{max-width:42rem;margin:0 auto;padding:1rem}
a{color:var(--accent)}
img,video{max-width:100%;height:auto}
pre{overflow-x:auto;padding:1rem;background:#f3f4f6;border-radius:.5rem}
code{font-family:ui-monospace,monospace}
.post-list,.chapter-list{padding-left:1.25rem}
.post-list li,.chapter-list li{margin:.5rem 0}
.pagination{display:flex;gap:1rem;align-items:center;margin-top:2rem}
.software-meta dt{font-weight:700;margin-top:.75rem}
.software-meta dd{margin:0}
audio{width:100%;margin-top:1rem}
input[type=search]{width:100%;padding:.5rem;margin-bottom:1rem}
@media(min-width:768px){main{padding:2rem 1rem}.site-header{padding:1rem 2rem}}
@media(prefers-color-scheme:dark){:root{--fg:#e5e7eb;--bg:#111827;--border:#374151}pre{background:#1f2937}}',
    'original embebido',
    'system'
);

INSERT INTO css_themes (name, current_version_id, is_active, is_embedded, description)
VALUES (
    'global',
    (SELECT id FROM css_theme_versions WHERE theme_name = 'global' AND version = 1),
    1,
    1,
    'Global base style - default minimal styles for readability'
);
