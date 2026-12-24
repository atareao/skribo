# Spec Delta

## REMOVED Requirements

### Requirement: Cached Sitemap Index SHALL

## ADDED Requirements

### Requirement: Cached Sitemap Index (Modelo B)
El sitemap SHALL enumerar series, episodios y páginas del Modelo B, con índices divididos y cacheados en RAM, y los feeds (RSS/Atom y podcast) SHALL derivarse de `episodes` (incluidos los episodios de series tipo `podcast`). NO SHALL depender de `posts` ni de `podcast_episodes`.

#### Scenario: Inclusión en el sitemap
- **WHEN** se solicita `sitemap.xml`
- **THEN** incluye URLs de episodios (`/{series}/{identifier}/`), series y páginas

#### Scenario: Feed de contenidos
- **WHEN** existen episodios publicados recientes
- **THEN** el feed lista los últimos N con `pubDate`/`updated` correctos

#### Scenario: Feed de podcast
- **WHEN** existe una serie tipo `podcast`
- **THEN** el feed incluye `enclosure` con la URL de `meta.audio`
