# Spec Delta: custom-templates

## ADDED Requirements

### Requirement: Ad-hoc seleccionables en episodios y series
Toda plantilla ad-hoc vigente SHALL ser seleccionable como `episodes.template`, como `series.episode_template` y como `series.template`. La validación SHALL aceptar el nombre si existe como ad-hoc en la tabla `templates`, con independencia del campo destino, y SHALL rechazarlo en caso contrario con error de validación. Al borrarse una ad-hoc referenciada, los contenidos que la declaraban SHALL volver a la cascada (nivel 2/3 para episodios, `series.html` para landings) registrando `warn!`, sin producir un 500.

#### Scenario: Ad-hoc creada es seleccionable en los tres campos
- **GIVEN** un admin autenticado y una plantilla ad-hoc `landing.html` creada con source válido
- **WHEN** se asigna `landing.html` a `series.template`, a `series.episode_template` y al `template` de un episodio
- **THEN** las tres operaciones responden 2xx y persisten el valor
- **AND** el render público de la landing y de los episodios usa `landing.html`

#### Scenario: Ad-hoc borrada deja de ser seleccionable
- **GIVEN** una plantilla ad-hoc `landing.html` ya borrada de BD
- **WHEN** se intenta asignar `landing.html` a `series.template`, a `series.episode_template` o al `template` de un episodio
- **THEN** la API responde error de validación y no persiste el valor

#### Scenario: Render resiliente tras borrar la ad-hoc en uso
- **GIVEN** una serie con `episode_template = 'landing.html'` y episodios con plantilla automática
- **WHEN** el admin borra `landing.html` y se pide la URL pública de un episodio
- **THEN** la respuesta es 200 renderizada con la cascada (default del tipo o `episode.html`)
- **AND** se registra un `warn!`

#### Scenario: Nombre inválido rechazado igual que hoy
- **GIVEN** un admin autenticado
- **WHEN** intenta crear una plantilla con nombre inválido (`../x.html`, `Landing`) o duplicada (`home.html`)
- **THEN** responde 400 (nombre inválido) o 409 (duplicado) y no persiste nada