# Spec Delta

## ADDED Requirements

### Requirement: Página de redirecciones en el panel
El panel admin SHALL incluir una página `/admin/redirects` accesible desde el menú lateral (icono, label "Redirecciones") con: tabla paginada (from → to, status, creado), botón "Nueva redirección", formulario crear/editar (modal o página) con campos `from_path`, `to_path`, `status_code` (select 301/302/307/308), validación cliente (path absoluto, same-site), feedback de errores del backend (400 path inseguro, self-loop, duplicado), botón eliminar con confirmación.

#### Scenario: Acceso desde el menú
- **GIVEN** el usuario en `/admin`
- **WHEN** hace clic en "Redirecciones" en el menú
- **THEN** navega a `/admin/redirects` y ve la tabla

#### Scenario: Crear redirección
- **GIVEN** el usuario en `/admin/redirects`
- **WHEN** pulsa "Nueva", rellena `from_path="/old/"`, `to_path="/new/"`, `status_code=301` y guarda
- **THEN** la tabla muestra la nueva fila y el backend responde 201

#### Scenario: Error de validación mostrado
- **GIVEN** el usuario introduce `to_path="https://evil.com"`
- **WHEN** intenta guardar
- **THEN** ve el error "Destino no seguro: debe ser path relativo same-site" (o similar) sin recargar

#### Scenario: Eliminar con confirmación
- **GIVEN** una fila en la tabla
- **WHEN** pulsa el botón eliminar y confirma
- **THEN** la fila desaparece y el backend responde 204
