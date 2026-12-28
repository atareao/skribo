# Spec Delta

## REMOVED Requirements

### Requirement: Parseo de WXR y mapeo de ítems
### Requirement: Importación de términos y relaciones
### Requirement: Indexación de búsqueda

## ADDED Requirements

### Requirement: Mapeo de WXR al Modelo B
El importador SHALL mapear cada `wp:post_type` a una serie (contenedor) y/o a episodios, y NO SHALL escribir en la tabla `posts` ni en `podcast_episodes`/`software_profiles`. Reglas:

- `post` → episodios de la serie `blog` (type `post`).
- `page` → tabla `pages`.
- `podcast` (CPT) → serie `podcast` (type `podcast`); cada ítem → episodio con `meta.audio`.
- `tutorial` (CPT) → **una serie por tutorial** (type `show`); cada `chapter` hijo → episodio de esa serie.
- `software` (CPT) → serie `software` (type `show`); cada ítem → episodio.
- `aplicaciones` (CPT) → serie `aplicaciones` (type `show`); cada ítem → episodio.
- CPT desconocido → serie con `slug = wp:post_type` (type `post`); cada ítem → episodio.
- `attachment` → `media_files`; `trash`/`auto-draft`/`inherit` → omitidos.

El estado de WordPress SHALL mapearse (`publish`→`published`; `draft`/`pending`→`draft`; `future`/`private`→`scheduled`).

#### Scenario: Episodio de podcast
- **GIVEN** un ítem WXR con `wp:post_type=podcast`
- **WHEN** se importa
- **THEN** se crea/usa la serie `podcast` (type `podcast`)
- **AND** se crea un episodio con `meta.audio` derivado de los metas `mp3-url`/`duration`/`anchor-guid`
- **AND** no se inserta ninguna fila en `posts`

#### Scenario: Tutorial con capítulos
- **GIVEN** un ítem WXR con `wp:post_type=tutorial` y varios ítems `chapter` con `wp:post_parent` apuntando a él
- **WHEN** se importan
- **THEN** se crea una serie (type `show`) para ese tutorial
- **AND** cada `chapter` se crea como episodio de esa serie, numerado por `menu_order`

#### Scenario: Software y aplicaciones (show)
- **GIVEN** ítems WXR con `wp:post_type=software` y `wp:post_type=aplicaciones`
- **WHEN** se importan
- **THEN** se crean/usan las series `software` y `aplicaciones` con type `show`
- **AND** cada ítem se crea como episodio de su serie
- **AND** `meta.video` se rellena con la URL de YouTube **extraída del contenido** del ítem

#### Scenario: Página
- **GIVEN** un ítem WXR con `wp:post_type=page`
- **WHEN** se importa
- **THEN** se crea una fila en `pages`

#### Scenario: Ítems en papelera omitidos
- **GIVEN** un ítem con `wp:status=trash`
- **WHEN** se importa
- **THEN** se omite y se reporta el motivo

### Requirement: Extracción de vídeo desde el contenido
Para ítems con vídeo embebido (software, aplicaciones, capítulos de tutorial y tutoriales sin `meta` de vídeo), el importador SHALL extraer la URL de YouTube del contenido (`content:encoded`) — formatos `youtube.com/watch?v=`, `youtu.be/`, `youtube.com/embed/` — y volcarla a `meta.video` con `platform = youtube` y `embed_id` = id del vídeo. Si un meta explícito (`youtube_url`) existe, SHALL tener prioridad sobre la extracción del contenido.

#### Scenario: Extracción desde el contenido
- **GIVEN** un ítem cuyo `content:encoded` contiene una URL de YouTube pero sin meta de vídeo
- **WHEN** se importa
- **THEN** `meta.video = { url, platform: "youtube", embed_id }`

#### Scenario: Prioridad del meta explícito
- **GIVEN** un ítem con meta `youtube_url` y también una URL embebida en el contenido
- **WHEN** se importa
- **THEN** prevalece el valor de `youtube_url`

### Requirement: Importación de términos sobre episodios
El importador SHALL crear los términos y sus relaciones en `episode_terms` (episodios ↔ términos).

#### Scenario: Relación episodio-término
- **GIVEN** un ítem WXR con categorías/tags
- **WHEN** se importa
- **THEN** se crean las filas correspondientes en `episode_terms`

### Requirement: Indexación de búsqueda en episodes_fts
Tras importar, el índice FTS `episodes_fts` SHALL quedar sincronizado con los episodios importados; NO SHALL existir `posts_fts`.

#### Scenario: Búsqueda tras importar
- **WHEN** termina una importación
- **THEN** `episodes_fts` contiene los episodios importados y no existe `posts_fts`
