# Spec Delta: admin_api

## ADDED Requirements

### Requirement: Plantillas en Series
La API admin SHALL aceptar en el payload de creación y actualización de serie los campos opcionales `template` (ausente o cadena vacía → `'series.html'`) y `episode_template` (null o cadena vacía → NULL). SHALL validar `template` contra `{series.html}` ∪ ad-hoc existentes y `episode_template` contra `{post.html, podcast.html, show.html, detail.html}` ∪ ad-hoc o NULL; un valor fuera de esos conjuntos SHALL devolver error de validación (`AppError::Validation`, 422/400) sin persistir cambios. La respuesta de serie SHALL incluir `template: String` y `episode_template: Option<String>`.

#### Scenario: Creación de serie con plantillas válidas
- **GIVEN** un admin autenticado y una ad-hoc `landing.html` vigente
- **WHEN** se llama a `POST /api/admin/series` con `{slug, type, title, template: "landing.html", episode_template: "podcast.html"}`
- **THEN** 201 Created y la respuesta incluye `template = "landing.html"` y `episode_template = "podcast.html"`

#### Scenario: Creación sin plantillas usa defaults
- **GIVEN** un admin autenticado
- **WHEN** se llama a `POST /api/admin/series` sin los campos `template` ni `episode_template`
- **THEN** 201 Created con `template = "series.html"` y `episode_template = null`

#### Scenario: Valor no seleccionable rechazado
- **GIVEN** un admin autenticado
- **WHEN** se crea o actualiza una serie con `template = "podcast.html"` o `episode_template = "home.html"`
- **THEN** la API responde error de validación (422/400) con mensaje descriptivo
- **AND** la serie no se crea ni se modifica

#### Scenario: Update sin el campo conserva el valor actual
- **GIVEN** una serie con `template = "landing.html"` y `episode_template = "show.html"`
- **WHEN** se llama a `PUT /api/admin/series/{id}` con un payload que no incluye esos campos
- **THEN** 200 OK y la serie conserva ambos valores

#### Scenario: Update a null vacía episode_template
- **GIVEN** una serie con `episode_template = "show.html"`
- **WHEN** se llama a `PUT /api/admin/series/{id}` con `episode_template: null` (o `""`)
- **THEN** 200 OK y `episode_template` queda NULL (automático)

### Requirement: Plantilla en Episodios
La API admin SHALL gestionar la plantilla del episodio bajo el campo `template: Option<String>`: null o cadena vacía significan automático (NULL en BD); si viene un valor, SHALL validarse contra `{post.html, podcast.html, show.html, detail.html}` ∪ ad-hoc existentes y un valor inválido —incluido `episode.html`— SHALL devolver error de validación sin persistir. En `PUT`, si el campo no viene en el payload SHALL conservarse el valor actual. La respuesta de episodio SHALL serializar `template: Option<String>` en lugar de `template_name: String`.

#### Scenario: Creación de episodio con plantilla válida
- **GIVEN** un admin autenticado y una serie existente
- **WHEN** se llama a `POST /api/admin/series/{id}/episodes` con `template = "detail.html"`
- **THEN** 201 Created y la respuesta incluye `template = "detail.html"`

#### Scenario: null o cadena vacía significan automático
- **GIVEN** un admin autenticado
- **WHEN** se crea un episodio con `template = null` o `template = ""`
- **THEN** 201 Created y en BD `episodes.template IS NULL`

#### Scenario: episode.html rechazado como valor explícito
- **GIVEN** un admin autenticado
- **WHEN** se crea o actualiza un episodio con `template = "episode.html"`
- **THEN** la API responde error de validación (422/400)
- **AND** el episodio no se crea ni se modifica

#### Scenario: Valor no seleccionable rechazado
- **GIVEN** un admin autenticado y una ad-hoc `landing.html` borrada
- **WHEN** se intenta asignar `template = "landing.html"` a un episodio
- **THEN** la API responde error de validación sin persistir

#### Scenario: Update sin el campo conserva la plantilla actual
- **GIVEN** un episodio con `template = "detail.html"`
- **WHEN** se llama a `PUT /api/admin/episodes/{id}` con un payload que no incluye `template`
- **THEN** 200 OK y el episodio conserva `template = "detail.html"`

#### Scenario: Respuesta serializa template opcional
- **GIVEN** un episodio con `template IS NULL`
- **WHEN** se hace `GET /api/admin/episodes/{id}` o se lista la serie
- **THEN** el JSON incluye `"template": null`
- **AND** no incluye la clave `template_name`