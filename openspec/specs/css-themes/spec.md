# css-themes Specification

## Purpose
TBD - created by archiving change css-themes. Update Purpose after archive.

## Requirements

### Requirement: Data Model and Invariants
The system SHALL implement two tables, `css_themes` and `css_theme_versions`, ensuring data integrity and version history tracking.
The `css_themes` table SHALL contain `name` (PK), `current_version_id` (FK to `css_theme_versions`), `is_active` (boolean), and `is_embedded` (boolean).
The `css_theme_versions` table SHALL track `theme_name`, `version`, and `css_content`, including a unique constraint on (`theme_name`, `version`).
The system SHALL enforce a unique index on `css_themes` where `is_active = 1`, ensuring only one active theme exists globally.
The system SHALL support a default embedded theme (`global`), which SHALL be the initial active theme (`is_embedded = 1`, `is_active = 1`).
The system SHALL validate CSS content: non-empty, ≤ 1 MiB, and balanced braces.
The system SHALL validate theme names (slug): `^[a-z0-9]+(?:-[a-z0-9]+)*$`, max 64 chars, and SHALL reject the reserved name `active`.

#### Scenario: Initial State
- **GIVEN** the system is initialized
- **WHEN** no custom themes are created
- **THEN** the `global` theme SHALL be the only active theme (`is_active = 1`)
- **AND** the `global` theme SHALL be marked as embedded (`is_embedded = 1`)

### Requirement: Public CSS Endpoints
The system SHALL provide public endpoints to serve CSS content with robust caching and versioning.
The endpoint `GET /api/css/active` SHALL serve the CSS of the currently active theme, including the fallback embedded CSS if no theme is active.
The endpoint `GET /api/css/{name}` SHALL serve CSS by theme name, provided the theme exists (excluding the reserved `active` name).
The public endpoints SHALL implement ETag (`"css-{name}-v{version}"`) and Last-Modified (IMF-fixdate from `updated_at`) headers for cache validation.
The cache SHALL be `immutable` only when a version query (`?v=...&n=...`) is present; otherwise, it SHALL be `no-cache` to allow immediate updates.

#### Scenario: Cache Validation
- **GIVEN** a theme `X` with version `V` is active
- **WHEN** a client requests `/api/css/active` with `If-None-Match: "css-X-vV"`
- **THEN** the system SHALL return `304 Not Modified`
- **WHEN** the CSS content or version `V` is updated
- **THEN** the system SHALL return a new `ETag` and `200 OK`

### Requirement: Admin UI and Management
The system SHALL provide an administrative interface for full lifecycle management of CSS themes.
The admin SHALL be able to list, create, edit, activate, deactivate, and delete (soft delete) themes via the UI.
The UI SHALL include views for listing themes, creating new themes, editing content (with a preview tab), and viewing version history.
The system SHALL ensure that activating a new theme sets `is_active = 1` for the new theme and `is_active = 0` for all others (transactional).
The system SHALL allow restoring historical versions and resetting a theme to its original embedded state.

#### Scenario: Theme Activation
- **GIVEN** theme `A` is active (`is_active = 1`) and theme `B` exists (`is_active = 0`)
- **WHEN** the admin activates theme `B` via the UI
- **THEN** `is_active` for `B` SHALL become `1`
- **AND** `is_active` for `A` SHALL become `0`
- **AND** the public CSS endpoint SHALL immediately serve CSS from `B`

### Requirement: Integration and Fallback
Public templates SHALL integrate the active CSS using a cache-busting link: `<link rel="stylesheet" href="/api/css/active?v={version}&n={name}">`.
If no theme is active, the system SHALL use the embedded fallback CSS (`static/css/main.css`) and display an administrative notice.
The system SHALL ensure that the public template link uses the correct version and name parameters for cache busting, while the base link without parameters uses `no-cache`.

#### Scenario: Fallback Mechanism
- **GIVEN** no theme has `is_active = 1`
- **WHEN** a public page renders
- **THEN** the template SHALL include the embedded fallback CSS
- **AND** the admin SHALL see a visible notice about the missing active theme
