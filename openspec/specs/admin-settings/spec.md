# admin-settings Specification

## Purpose
Implementar la interfaz de configuración del panel, asegurando el manejo seguro de secretos y la funcionalidad de prueba de integraciones.

## Requirements

### Requirement: Settings Form and Persistence
El formulario de settings SHALL cargar datos vía `GET /api/admin/settings` y persistir cambios vía `PUT /api/admin/settings`.

#### Scenario: Persistencia de cambio no secreto
- **GIVEN** El usuario carga los settings
- **WHEN** El usuario modifica un campo no secreto y guarda
- **THEN** El cambio se persiste en la base de datos.

### Requirement: Secret Masking
El cliente SHALL NO enviar valores de campos secretos en claro si el campo no ha sido tocado, respetando la respuesta de la API `{has_value:true,masked:"•••"}`.

#### Scenario: Campo secreto sin tocar
- **GIVEN** Un campo es marcado como secreto
- **WHEN** El usuario guarda el formulario sin modificar ese campo
- **THEN** La solicitud PUT NO incluye el valor en claro del campo secreto.

### Requirement: Integration Testing
El panel SHALL exponer botones de prueba para cada integración (`/settings/test/*`) y el
backend SHALL realizar una verificación REAL con timeout (≈10 s), respondiendo `{ok:true}`
cuando pase y `{ok:false, error}` con un mensaje claro cuando falle o expire. Si un campo
secreto llega con la máscara exacta (`••••••••••••`), el backend SHALL usar el valor
persistido en la BD en lugar de la máscara.

#### Scenario: Prueba de integración exitosa
- **GIVEN** Una integración está configurada con credenciales válidas y accesible
- **WHEN** El usuario presiona el botón de prueba
- **THEN** El backend realiza la llamada real y el panel muestra un resultado de éxito (`ok:true`).

#### Scenario: Prueba de integración fallida
- **GIVEN** Una integración con credenciales inválidas o un endpoint inaccesible
- **WHEN** El usuario presiona el botón de prueba
- **THEN** El backend responde `{ok:false, error:"..."}` con el motivo y el panel lo muestra.

#### Scenario: Timeout de la prueba
- **GIVEN** Una integración cuyo endpoint no responde
- **WHEN** El usuario presiona el botón de prueba
- **THEN** La verificación expira tras el timeout y responde `{ok:false, error:"..."}`.

#### Scenario: Secreto no tocado usa el valor guardado
- **GIVEN** Un campo secreto ya persistido que el usuario no modifica
- **WHEN** Se ejecuta la prueba y el campo llega con la máscara exacta
- **THEN** El backend usa el valor guardado en la BD, no la máscara.

### Requirement: Mail Sending via apimail API
Skribo SHALL configurar el correo mediante el grupo de settings `mail.*`
(`mail.enabled`, `mail.api_url`, `mail.api_key` [secreto], `mail.from_email`, `mail.from_name`)
y SHALL enviar correo a través de la API de apimail (`POST {mail.api_url}/api/messages` con
`Authorization: Bearer {mail.api_key}`). NO SHALL usar SMTP directo.

#### Scenario: Prueba de correo verifica la API
- **GIVEN** `mail.api_url` y `mail.api_key` configurados
- **WHEN** El usuario presiona «Probar» en la categoría de correo
- **THEN** El backend llama a `GET {mail.api_url}/api/whoami` con `Authorization: Bearer {mail.api_key}`
  y responde `{ok:true}` si la verificación pasa.

#### Scenario: API de correo inaccesible
- **GIVEN** `mail.api_url` inaccesible o `mail.api_key` inválida
- **WHEN** Se prueba la categoría de correo
- **THEN** Responde `{ok:false, error:"..."}` sin bloquear el servidor más allá del timeout.

### Requirement: Pestañas verticales por categoría
El panel de configuración SHALL organizar las categorías en pestañas verticales (`Tabs` con `tabPosition="left"`), mostrando una categoría por pestaña; por debajo de 768px SHALL usar pestañas horizontales desplazables.

#### Scenario: Cambio de categoría
- **GIVEN** el usuario en `/admin/settings`
- **WHEN** selecciona una pestaña de categoría
- **THEN** se muestran los campos de esa categoría y solo esos

#### Scenario: Responsive en móvil
- **GIVEN** una pantalla de menos de 768px
- **WHEN** se renderiza la configuración
- **THEN** las pestañas se muestran en orientación horizontal desplazable

### Requirement: Orden alfabético
Las categorías (pestañas) y los campos dentro de cada categoría SHALL mostrarse en orden alfabético según su etiqueta amigable.

#### Scenario: Categorías ordenadas
- **GIVEN** las categorías disponibles
- **WHEN** se renderiza la configuración
- **THEN** las pestañas aparecen ordenadas alfabéticamente por su nombre legible

#### Scenario: Campos ordenados
- **GIVEN** una categoría con varios campos
- **WHEN** se muestra su pestaña
- **THEN** los campos aparecen ordenados alfabéticamente por su etiqueta amigable

### Requirement: Etiquetas amigables y tooltips
Cada campo SHALL mostrar una etiqueta amigable en español en lugar de su clave técnica, y un icono de ayuda con tooltip que explique qué es el campo. SHALL existir una etiqueta y un tooltip para cada clave conocida; para claves no catalogadas SHALL usarse la clave como fallback.

#### Scenario: Etiqueta amigable
- **GIVEN** el campo `general.site_url`
- **WHEN** se renderiza
- **THEN** se muestra su etiqueta legible (p. ej. «URL del sitio») en lugar de la clave técnica

#### Scenario: Tooltip explicativo
- **GIVEN** un campo con tooltip catalogado
- **WHEN** el usuario enfoca o pasa el cursor por el icono de ayuda
- **THEN** se muestra una descripción de qué es el campo

#### Scenario: Clave no catalogada
- **GIVEN** una clave sin entrada en el catálogo
- **WHEN** se renderiza el campo
- **THEN** se usa la clave técnica como etiqueta, sin romper la vista

### Requirement: Campos SEO en el panel de ajustes
La pestana `SEO` de Settings SHALL mostrar `seo.robots_txt` (multilinea, textarea), `seo.google_site_verification`, `seo.bing_site_verification` y `seo.title_template`, con etiqueta y tooltip desde el catalogo (`catalog.ts`: entrada de categoria y `SETTING_META` para las 4 claves). Los valores SHALL persistirse via `PUT /api/admin/settings` como el resto de settings no secretos.

#### Scenario: Edición y guardado de robots.txt
- **GIVEN** el usuario en Settings, pestana SEO
- **WHEN** escribe el contenido de robots.txt y guarda
- **THEN** el valor se persiste y `GET /robots.txt` lo refleja sin reiniciar

#### Scenario: Ayuda de plantilla de título
- **GIVEN** el campo `seo.title_template`
- **WHEN** se muestra su tooltip
- **THEN** explica los placeholders `{page_title}` y `{site_name}` y el defecto
