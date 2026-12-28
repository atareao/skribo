# Spec Delta

## ADDED Requirements

### Requirement: Eliminación de tablas del Modelo A
Una migración sqlx SHALL retirar las tablas del Modelo A tras el refactor aditivo, sin migrar datos (la migración de datos se sustituye por re-importación limpia del WXR).

#### Scenario: Retirada idempotente
- **WHEN** se aplica la migración de retirada sobre una base ya migrada
- **THEN** no falla y deja el esquema solo con el Modelo B
