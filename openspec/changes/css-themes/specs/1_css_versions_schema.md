# Spec: css-versions Schema (Modelo definitivo)

## Purpose
Esquema de BD para temas CSS versionados, espejo exacto del modelo de plantillas (`templates` + `template_versions`).

## Tables

### css_theme_versions
Historial de versiones por tema.

```sql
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
```

### css_themes
Tema vigente: `current_version_id` FK a `css_theme_versions.id`.

```sql
CREATE TABLE css_themes (
    name TEXT PRIMARY KEY,
    current_version_id INTEGER NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 0,
    is_embedded INTEGER NOT NULL DEFAULT 0,
    description TEXT,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

### Invariant: single active theme
```sql
CREATE UNIQUE INDEX idx_css_themes_active ON css_themes(is_active) WHERE is_active = 1;
```

## Seed
SOLO tema `global` embebido (v1 = `static/css/main.css` == `FALLBACK_CSS`):
- `is_embedded = 1`
- `is_active = 1`
- `description = 'Global base style - default minimal styles for readability'`

NO hay seeds `dark/light/custom` (se crean como ad-hoc vía admin si se desea).

## Validation (aplicada en POST/PUT/restore/reset)
- No vacío / solo espacios.
- ≤ 1 MiB.
- Llaves balanceadas (`{` == `}`).

## Name validation (ad-hoc)
Slug `^[a-z0-9]+(?:-[a-z0-9]+)*$`, máx 64 chars, NO `active` (reservado por `/api/css/active`).
