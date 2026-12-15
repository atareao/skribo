# Spec: integracion templates Public Templates Integration

## Purpose
Cómo las plantillas públicas del CMS utilizan el endpoint `/api/css/active` para incluir el CSS global versionado.

## ADDED Requirements

### Requirement: Plantillas incluyen link al CSS activo
All public templates SHALL include a stylesheet link pointing to the active CSS version.

#### Scenario: Template includes CSS link in <head>
- **WHEN** a public template renders its `<head>` section
- **THEN** the template SHALL include: `<link rel="stylesheet" href="/api/css/active">`
- **AND** the `<link>` SHALL have appropriate `media` attribute if needed
- **AND** the template SHALL not include inline `<style>` tags for global styling (unless component-specific)

#### Scenario: Template uses versioned CSS
- **WHEN** the active css_version has `version = 2`
- **THEN** the `<link>` SHALL include cache-busting: `<link rel="stylesheet" href="/api/css/active?v=2">` or use ETag
- **AND** the browser SHALL use the cached version until it changes

### Requirement: Fallback si no hay CSS activo
If there is no active css_version, the template SHALL still render gracefully.

#### Scenario: No active CSS version exists
- **WHEN** a public page renders and no css_version has `is_active = TRUE`
- **THEN** the template SHALL include a fallback: either
  - A base `<style>` with minimal styles embedinado en el binary, OU
  - El `<link>` SHALL have a `disabled` attribute or be commented out
- **AND** the page SHALL still be readable and functional without the CSS
- **AND** an administrative notice SHALL be visible to the site admin in the header or admin bar

### Requirement: ETag para cache validation
The `/api/css/active` endpoint SHALL include an `ETag` header that changes when the CSS version changes, enabling proper cache invalidation.

#### Scenario: Cache invalidation via ETag
- **WHEN** admin updates CSS via UI or API
- **AND** the `version` field increments
- **AND** the `/api/css/active` endpoint returns a new `ETag`
- **THEN** the browser SHALL detect the change and re-request the CSS
- **AND** the old CSS SHALL remain cached until the new one is fully loaded
- **AND** there SHALL be no visual flash (layout shift) during the transition

## REMOVED Requirements
(No removed requirements)

## MODIFIED Requirements
(No modified requirements - new capability)
