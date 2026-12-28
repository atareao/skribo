# Spec Delta: public_handlers

## ADDED Requirements

### Requirement: Cascada de plantilla de episodio
El handler `render_episode_detail` SHALL resolver la plantilla del episodio en cascada: 1) `episode.template` si no está vacío; 2) `series.episode_template` si no está vacío (solo cuando el episodio tiene serie); 3) plantilla por defecto según `series.type` (`post.html` para `post`, `podcast.html` para `podcast`, `show.html` para `show`). Si la plantilla resuelta no existe en el entorno o su render falla, SHALL aplicar fallback al default del tipo y, si este también falla, a `episode.html`, registrando `warn!`. Un episodio sin serie (`series_id` NULL) SHALL renderizarse con `episode.html` sin consultar la cascada.

#### Scenario: Nivel 1 — plantilla propia del episodio
- **GIVEN** un episodio con `template = 'detail.html'` en una serie de tipo podcast
- **WHEN** se pide su URL pública
- **THEN** el render usa `detail.html`
- **AND** no se consulta `series.episode_template` ni el default del tipo

#### Scenario: Nivel 2 — plantilla por defecto de la serie
- **GIVEN** una serie de tipo podcast con `episode_template = 'show.html'` y un episodio con `template IS NULL`
- **WHEN** se pide la URL pública del episodio
- **THEN** el render usa `show.html`

#### Scenario: Nivel 3 — default por tipo de serie
- **GIVEN** una serie de tipo podcast con `episode_template IS NULL` y un episodio con `template IS NULL`
- **WHEN** se pide la URL pública del episodio
- **THEN** el render usa `podcast.html`
- **GIVEN** una serie de tipo show con ambos campos NULL
- **WHEN** se pide la URL pública de uno de sus episodios
- **THEN** el render usa `show.html`
- **GIVEN** una serie de tipo post con ambos campos NULL
- **WHEN** se pide la URL pública de uno de sus episodios
- **THEN** el render usa `post.html`

#### Scenario: Fallback cuando la plantilla pedida no existe
- **GIVEN** un episodio con `template = 'borrada.html'` (ad-hoc eliminada) en una serie de tipo podcast
- **WHEN** se pide su URL pública
- **THEN** la respuesta es 200 renderizada con `podcast.html`
- **AND** se registra un `warn!` indicando la plantilla inexistente

#### Scenario: Fallback final a episode.html
- **GIVEN** una serie de tipo podcast cuyo default del tipo no está disponible en el entorno
- **WHEN** se pide la URL pública de un episodio suyo con plantilla automática
- **THEN** la respuesta es 200 renderizada con `episode.html`

#### Scenario: Episodio sin serie
- **GIVEN** un episodio con `series_id IS NULL`
- **WHEN** se pide su URL pública
- **THEN** el render usa `episode.html`
- **AND** no se evalúa ningún nivel de la cascada por tipo

### Requirement: Plantilla de landing de serie
El handler `render_series_landing` SHALL usar `series.template` como plantilla de la landing (default `'series.html'`). Si esa plantilla no existe en el entorno o su render falla, SHALL hacer fallback a `series.html` registrando `warn!`.

#### Scenario: Landing con plantilla propia de la serie
- **GIVEN** una serie con `template = 'landing.html'` (ad-hoc creada y vigente)
- **WHEN** se pide la URL de la landing de la serie
- **THEN** el render usa `landing.html`

#### Scenario: Landing con default
- **GIVEN** una serie creada sin indicar plantilla (`template = 'series.html'`)
- **WHEN** se pide su landing
- **THEN** el render usa `series.html`

#### Scenario: Fallback de landing si la plantilla falla
- **GIVEN** una serie con `template = 'borrada.html'` inexistente en el entorno
- **WHEN** se pide su landing
- **THEN** la respuesta es 200 renderizada con `series.html`
- **AND** se registra un `warn!`