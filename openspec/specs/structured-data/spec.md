# structured-data Specification

## Purpose
Implement JSON-LD typing by `post_type` and SHALL ensure standard SEO meta tags (title, canonical, OG/Twitter) for enhanced search engine visibility.

## Requirements

### Requirement: JSON-LD Typing
JSON-LD SHALL be typed by `post_type` (Article/WebPage/NotePage/HowTo/Chapter/PodcastEpisode/SoftwareApplication) with required fields for each type.

#### Scenario: Podcast Episode JSON-LD
- **GIVEN** A podcast episode exists
- **WHEN** The detail page is rendered
- **THEN** Valid JSON-LD of type `PodcastEpisode` is present, including required fields

#### Scenario: Tutorial JSON-LD
- **GIVEN** A tutorial exists
- **WHEN** The tutorial page is rendered
- **THEN** Valid JSON-LD of type `HowTo` and `Chapter` is present

### Requirement: Canonical URL SHALL
The canonical meta tag SHALL be present and absolute, derived from `general.site_url`.

#### Scenario: Canonical URL
- **GIVEN** The site has a defined `general.site_url`
- **WHEN** A page is rendered
- **THEN** The canonical meta tag is present and absolute

### Requirement: OpenGraph/Twitter Cards SHALL
OpenGraph and Twitter cards SHALL be generated using the `summary` field.

#### Scenario: OpenGraph/Twitter Cards
- **GIVEN** A post has a `summary`
- **WHEN** The page is rendered
- **THEN** OpenGraph and Twitter cards are generated using the `summary` field
