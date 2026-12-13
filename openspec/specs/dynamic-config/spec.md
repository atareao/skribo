# dynamic-config Specification

## Purpose
Permite gestionar toda la configuración operativa de Skribo desde la UI de
administración, persistirla en SQLite y aplicarla en caliente sin reiniciar el
proceso, protegiendo los secretos de forma que nunca se devuelven en claro.

## Requirements

### Requirement: Tabla settings con soporte de secretos
La tabla `settings` SHALL almacenar cada parámetro con su `key` (PK), `value`,
`is_secret` (boolean), `category` y `updated_at` (ISO-8601).

#### Scenario: Lectura de setting no secreto
- **WHEN** se consulta un setting con `is_secret = 0`
- **THEN** la API devuelve el `value` en claro

#### Scenario: Lectura de setting secreto
- **WHEN** se consulta un setting con `is_secret = 1`
- **THEN** la API devuelve `{"has_value": true, "masked": "••••••••••••"}` sin revelar el valor

#### Scenario: Actualización de setting secreto sin cambiar valor
- **WHEN** se envía `PUT /api/admin/settings` con el campo secreto igual al valor enmascarado
- **THEN** el backend conserva el secreto previo y no lo sobrescribe con la máscara

### Requirement: Recarga atómica en caliente (ArcSwap)
Al persistir cambios en `settings`, el backend SHALL actualizar atómicamente
`ArcSwap<RuntimeConfig>` en memoria, de modo que todas las peticiones
subsecuentes usen la nueva configuración sin reiniciar.

#### Scenario: Cambio de log_level aplicado inmediatamente
- **WHEN** se actualiza `log_level` de `info` a `debug` via `PUT /api/admin/settings`
- **THEN** los logs posteriores reflejan nivel `debug` sin reiniciar el proceso

#### Scenario: Cambio de credenciales OIDC aplicado inmediatamente
- **WHEN** se actualizan `oidc_client_id` y `oidc_client_secret`
- **THEN** el siguiente intento de login OIDC usa las nuevas credenciales

### Requirement: Categorías de configuración
Los settings SHALL agruparse en categorías: `general`, `auth`, `mcp`, `media`, `matrix`, `valet`, `mastodon`, `opengist`, `umami`, `mail` y `seo`. La UI SHALL presentar pestañas por categoría.

#### Scenario: GET /api/admin/settings devuelve estructura por categorías
- **WHEN** se solicita la configuración completa
- **THEN** la respuesta agrupa settings por `category` con metadatos de cada uno

#### Scenario: Categoría SEO presente tras persistir un valor
- **GIVEN** se guarda `seo.title_template`
- **WHEN** se recarga la configuración
- **THEN** `RuntimeConfig.seo.title_template` refleja el valor (sin recargar el proceso)

### Requirement: Validación en vivo "Probar conexión"
Cada categoría con integración externa (Matrix, Valet, Mastodon, OpenGist, Umami, SMTP)
SHALL exponer un endpoint de prueba que valide credenciales sin persistirlas.

#### Scenario: Prueba de conexión Matrix exitosa
- **WHEN** se invoca `POST /api/admin/settings/test/matrix` con `homeserver`, `room_id`, `access_token`
- **THEN** se envía un mensaje de prueba a la sala y se devuelve éxito/fallo sin guardar

#### Scenario: Prueba de conexión SMTP exitosa
- **WHEN** se invoca `POST /api/admin/settings/test/smtp` con host, puerto, usuario, pass, from
- **THEN** se intenta enviar un email de prueba y se devuelve resultado sin persistir credenciales

### Requirement: Settings SEO globales
`RuntimeConfig` SHALL incluir `seo: SeoSettings` con campos `robots_txt`, `google_site_verification`, `bing_site_verification` y `title_template` (defecto `{page_title} - {site_name}`), ninguno secreto. SHALL cargarse desde la tabla `settings` (claves `seo.*`) con recarga en caliente.

#### Scenario: Defaults SEO
- **GIVEN** una BD sin claves `seo.*`
- **WHEN** arranca el servidor
- **THEN** `seo.title_template` es el defecto y el resto estan vacios
