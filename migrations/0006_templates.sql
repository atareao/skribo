-- Migración 0006: Plantillas públicas editables (versiones en BD, embebidas como original)

CREATE TABLE template_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    template_name TEXT NOT NULL,
    version INTEGER NOT NULL,
    source TEXT NOT NULL,
    note TEXT,
    created_by TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(template_name, version)
);

CREATE INDEX idx_template_versions_template_name ON template_versions(template_name);

CREATE TABLE templates (
    name TEXT PRIMARY KEY,
    current_version_id INTEGER NOT NULL REFERENCES template_versions(id),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
