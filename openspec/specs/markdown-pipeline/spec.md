# markdown-pipeline Specification

## Purpose
Garantizar que el contenido Markdown se precompile a HTML seguro (`content_html`) al guardar, optimizando el rendimiento de las peticiones y asegurando la integridad y seguridad del contenido.

## Requirements

### Requirement: Precompilación y Motor
El campo `content_html` SHALL ser precompilado al guardar, utilizando comrak (GFM) + syntect (resaltado de código) + ammonia (saneado anti-XSS).

#### Scenario: Seguridad Anti-XSS
- **GIVEN** un post contiene etiquetas peligrosas (`<script>`, `onerror`)
- **WHEN** se guarda el post
- **THEN** ammonia debe eliminar estas etiquetas, garantizando la seguridad anti-XSS.

### Requirement: Funcionalidades Avanzadas
El pipeline SHALL soportar la expansión de `{{gist:ID}}` (OpenGist) y la generación de Tabla de Contenidos (TOC) con anclas.

#### Scenario: TOC y Gist
- **GIVEN** un post contiene encabezados y `{{gist:ID}}`
- **WHEN** se guarda el post
- **THEN** `content_html` debe incluir la TOC con anclas y la incrustación de OpenGist.

### Requirement: Reindexación
El CLI `skribo reindex` SHALL reconstruir `content_html` para todos los posts, asegurando la coherencia del estado.

#### Scenario: Coherencia de Reindex
- **GIVEN** posts existen y han sido modificados
- **WHEN** se ejecuta `skribo reindex`
- **THEN** `content_html` de todos los posts debe reflejar el estado actual del `content_md`.
