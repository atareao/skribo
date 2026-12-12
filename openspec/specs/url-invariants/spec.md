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
