# Spec Delta

## REMOVED Requirements

### Requirement: JSON-LD Typing

## ADDED Requirements

### Requirement: JSON-LD Typing (Modelo B)
El JSON-LD SHALL tiparse a partir del Modelo B: por tipo de serie (`post`, `podcast`, `show`) y por entidad (`Article`/`WebPage` para series tipo `post`, `PodcastEpisode` para episodios de podcast, `Course`/`VideoObject` para tutoriales, `SoftwareApplication` para software). NO SHALL depender del enum `PostType` legacy.

#### Scenario: Podcast Episode JSON-LD
- **GIVEN** un episodio de una serie tipo `podcast`
- **WHEN** se renderiza
- **THEN** el JSON-LD es `PodcastEpisode` con los campos de `meta.audio`

#### Scenario: Tutorial JSON-LD
- **GIVEN** un episodio de una serie tipo `show` (tutorial)
- **WHEN** se renderiza
- **THEN** el JSON-LD usa `Course`/`VideoObject` según `meta.video`
