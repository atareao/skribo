# url-invariants Specification

## Purpose
Ensure all public routes SHALL adhere to URL invariants (trailing slash, redirects) and provide comprehensive sitemap/feed support.

## Requirements

### Requirement: Trailing Slash Normalization SHALL
All public routes SHALL end with a trailing slash, enforced by a middleware redirect before 404.

#### Scenario: Trailing slash normalization
- **GIVEN** A public URL is requested without a trailing slash (e.g., /post/hola)
- **WHEN** The request hits the middleware
- **THEN** A 301 redirect is issued to the URL with a trailing slash (e.g., /post/hola/)

#### Scenario: Redirect lookup
- **GIVEN** A specific path is defined in the `redirects` table
- **WHEN** A request for that path is made
- **THEN** The status code specified in `redirects` (301/302/307/308) is emitted

#### Scenario: Exempted routes
- **GIVEN** The requested path is `/api/x` or `/admin*`
- **WHEN** The request is made
- **THEN** No redirection occurs, and the request proceeds normally

#### Scenario: Unredirectable resource
- **GIVEN** A resource is requested and no matching entry exists in `redirects`
- **WHEN** The resource is not found
- **THEN** A 404 Not Found response is emitted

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
