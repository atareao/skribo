# Spec Delta: templates

## ADDED Requirements

### Requirement: Plantillas embebidas por tipo de serie
El sistema SHALL incluir, además de las embebidas actuales, tres plantillas públicas embebidas derivadas de `episode.html`: `post.html` (serie tipo `post`), `podcast.html` (tipo `podcast`) y `show.html` (tipo `show`). `episode.html` SHALL conservarse como único fallback de render del episodio pero NO SHALL ser seleccionable. `detail.html` SHALL seguir siendo seleccionable. Las embebidas `base.html`, `home.html`, `search.html`, `series.html`, `page.html`, `contact.html` y `404.html` no SHALL ser seleccionables como plantilla de episodio; `series.html` sí para `series.template`.

#### Scenario: Las tres nuevas embebidas existen y renderizan
- **GIVEN** un despliegue con el binario recién compilado y una BD sin overrides
- **WHEN** se comprueba el entorno MiniJinja (`env.get_template`)
- **THEN** existen `post.html`, `podcast.html`, `show.html` junto a `episode.html` y `detail.html`
- **AND** cada una renderiza un episodio de su tipo sin error

#### Scenario: episode.html deja de ser seleccionable
- **GIVEN** el conjunto de plantillas embebidas
- **WHEN** se evalúa si `episode.html` es seleccionable como plantilla de episodio
- **THEN** el resultado es falso
- **AND** `detail.html`, `post.html`, `podcast.html` y `show.html` son seleccionables

### Requirement: Seleccionables por campo en TemplateStore
`TemplateStore` SHALL exponer dos predicates distintos: `is_selectable(name)` para plantillas de episodio (`{post.html, podcast.html, show.html, detail.html}` ∪ ad-hoc existentes en BD) y `is_selectable_series(name)` para la landing de serie (`{series.html}` ∪ ad-hoc existentes en BD). Ambos SHALL incluir las plantillas ad-hoc presentes en la tabla `templates`. El subconjunto embebido de episodio SHALL vivir en una constante pública equivalente a `SELECTABLE_DETAIL_TEMPLATES` pero con los cuatro nombres.

#### Scenario: is_selectable distingue por campo
- **GIVEN** un `TemplateStore` sin overrides ni ad-hoc
- **WHEN** se consulta `is_selectable("podcast.html")` y `is_selectable_series("podcast.html")`
- **THEN** el primero es true y el segundo es false
- **WHEN** se consulta `is_selectable_series("series.html")`
- **THEN** es true
- **WHEN** se consulta `is_selectable("episode.html")` o `is_selectable("home.html")`
- **THEN** ambos son false

#### Scenario: Ad-hoc seleccionables en los dos campos
- **GIVEN** una plantilla ad-hoc `landing.html` creada y vigente en BD
- **WHEN** se consulta `is_selectable("landing.html")` e `is_selectable_series("landing.html")`
- **THEN** ambos son true

### Requirement: Flag selectable_series en la API admin de plantillas
`GET /api/admin/templates` (lista) y el detalle SHALL exponer, junto al flag `selectable` existente —que ahora significa «seleccionable como plantilla de episodio o por defecto de episodios»— un nuevo flag `selectable_series: bool` («seleccionable como plantilla de landing de serie»). Ambos flags SHALL incluir las plantillas ad-hoc.

#### Scenario: Lista expone ambos flags
- **GIVEN** un admin autenticado y una BD con `series.html`, `podcast.html` y una ad-hoc `landing.html`
- **WHEN** se llama a `GET /api/admin/templates`
- **THEN** cada elemento incluye `selectable` y `selectable_series`
- **AND** `series.html` tiene `selectable = false` y `selectable_series = true`
- **AND** `podcast.html` tiene `selectable = true` y `selectable_series = false`
- **AND** `landing.html` tiene ambos flags a true

#### Scenario: Detalle de plantilla incluye el flag nuevo
- **GIVEN** un admin autenticado
- **WHEN** se pide el detalle de `episode.html`
- **THEN** la respuesta incluye `selectable = false` y `selectable_series = false`