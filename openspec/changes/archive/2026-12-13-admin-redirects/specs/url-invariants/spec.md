# Spec Delta

## ADDED Requirements

### Requirement: Lookup de redirecciones antes de 404
El fallback público (`public_fallback` en `src/public/redirects.rs`) SHALL consultar la tabla `redirects` y, si hay coincidencia, SHALL emitir 301/302/307/308 con `Location` apuntando al `to_path`, aplicando safety checks (`is_safe_redirect_target`, `is_self_loop`). Si no hay redirect o el destino no es seguro/self-loop, SHALL caer a 404 renderizada.

#### Scenario: Redirección creada en panel resuelta en público
- **GIVEN** un redirect creado vía `/admin/redirects` con `from_path="/viejo/"`, `to_path="/nuevo/"`, `status_code=302`
- **WHEN** se pide `GET /viejo/`
- **THEN** respuesta 302 con `Location: /nuevo/`

#### Scenario: Destino inseguro tratado como 404
- **GIVEN** un redirect con `to_path="https://evil.com"` (insertado directamente en BD)
- **WHEN** se pide la ruta origen
- **THEN** el lookup rechaza el destino y responde 404

#### Scenario: Self-loop rechazado
- **GIVEN** un redirect con `from_path="/a/"`, `to_path="/a"`
- **WHEN** se pide `GET /a/`
- **THEN** el lookup detecta self-loop y responde 404
