# Spec: admin/css-ui Gestión de Temas CSS

## Purpose
Interfaz administrativa para que el admin del sitio pueda crear, editar, activar y eliminar versiones de CSS global.

## ADDED Requirements

### Requirement: Admin puede acceder a la sección de Temas CSS
The admin SHALL have access to a new section in the admin panel labeled "Temas CSS" or "Estilos CSS".

#### Scenario: Admin loads the CSS themes page
- **WHEN** admin navigates to `/admin/css-themes` (or `/admin/settings#css-themes`)
- **THEN** the page SHALL load without errors
- **AND** SHALL display a list of existing css_versions
- **AND** SHALL show a textarea for editing CSS content
- **AND** SHALL show buttons: "Guardar", "Activar", "Eliminar", "Crear nueva"

### Requirement: Admin puede crear una nueva versión de CSS
The admin SHALL be able to create a new css_version through the UI.

#### Scenario: Admin creates new CSS version
- **WHEN** admin clicks "Añadir nueva versión"
- **AND** enters a name (e.g., "custom", "dark")
- **AND** enters CSS content in the textarea
- **AND** clicks "Guardar versión"
- **THEN** a new css_version entry SHALL be created in the database
- **AND** the new version SHALL have `is_active = FALSE` initially
- **AND** the UI SHALL display: "Versión creada. Haz clic en 'Activar' para usarla"
- **AND** the new version SHALL appear in the list

### Requirement: Admin puede activar una versión
The admin SHALL be able to set a css_version as active through the UI.

#### Scenario: Admin activates a CSS version
- **WHEN** admin clicks "Activar" next to a css_version
- **AND** the version is currently inactive (`is_active = FALSE`)
- **THEN** the system SHALL set `is_active = TRUE` for that version
- **AND** the system SHALL set `is_active = FALSE` for all other versions
- **AND** the UI SHALL display: "Versión activada - ahora es el estilo global"
- **AND** all public pages SHALL immediately use the new CSS (thanks to cache headers or re-render)

#### Scenario: Admin deactivates a version
- **WHEN** admin clicks "Desactivar" next to the currently active version
- **THEN** `is_active` SHALL be set to FALSE for that version
- **AND** the system SHALL fall back to the next active version (or the default)
- **AND** the UI SHALL display: "Versión desactivada - volviendo al estilo anterior"

### Requirement: Admin puede editar el CSS de una versión
The admin SHALL be able to edit the CSS content of an existing version.

#### Scenario: Admin edits CSS content
- **WHEN** admin modifies the CSS textarea content
- **AND** clicks "Guardar cambios"
- **THEN** the css_version's `css_content` SHALL be updated
- **AND** the `version` number SHALL increment (e.g., 1 → 2)
- **AND** if this version was already active, the change SHALL take effect immediately en las páginas públicas
- **AND** the UI SHALL display: "CSS guardado - versión v2 activada"

### Requirement: Admin puede eliminar/desactivar una versión
The admin SHALL be able to desactivate a css_version (soft delete).

#### Scenario: Admin desactivates a version
- **WHEN** admin clicks "Desactivar" on a version
- **AND** that version is currently active
- **THEN** `is_active` SHALL be set to FALSE
- **AND** the system SHALL fall back to the next active version
- **AND** the UI SHALL display: "Versión desactivada. Volviendo al estilo anterior."
- **AND** the record SHALL NOT be physically deleted (history preserved)

#### Scenario: Admin tries to delete the only version
- **WHEN** admin tries to desactivate the only css_version
- **THEN** the system SHALL show an error: "No se puede desactivar la última versión. Desactiva otra versión primero o crea una nueva."
- **AND** the UI SHALL prevent the action

### Requirement: Preview en vivo en el admin
The admin SHALL see a preview of how the CSS looks on the actual site.

#### Scenario: Live preview of CSS
- **WHEN** admin is editing a css_version and clicks "Vista previa"
- **THEN** a modal/iframe SHALL open showing the site's homepage with the CSS applied
- **AND** the iframe SHALL load `/api/css/active` CSS dynamically
- **AND** admin SHALL see immediate visual feedback while editing CSS
- **AND** closing the preview SHALL return to the editor

## REMOVED Requirements
(No removed requirements - new capability)

## MODIFIED Requirements
(No modified requirements - new capability)
