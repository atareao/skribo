# full-text-search Specification

## Purpose
Implementar la funcionalidad de búsqueda de texto completo (FTS5) en Skribo, permitiendo búsquedas relevantes, insensibles a diacríticos y sincronizadas en tiempo real con los datos del post.

## Requirements

### Requirement: FTS5 y Tokenizador
El sistema SHALL utilizar la tabla FTS5 `posts_fts` (con `title`, `summary`, `content_md`) y aplicar el tokenizador `unicode61 remove_diacritics 2`.

#### Scenario: Búsqueda Insensible a Diacríticos
- **GIVEN** un post contiene la palabra 'tildes'
- **WHEN** se busca usando 'tildes' (sin tilde)
- **THEN** el post debe aparecer en los resultados.

### Requirement: Sincronización y Ranking
La tabla FTS5 SHALL estar sincronizada con la tabla `posts` en cada operación CRUD, y la búsqueda debe soportar ranking BM25.

#### Scenario: Sincronización CRUD
- **GIVEN** un post es creado/actualizado/borrado
- **WHEN** se guarda/actualiza/elimina el post
- **THEN** la tabla `posts_fts` debe reflejar el cambio inmediatamente.

#### Scenario: Orden por Relevancia
- **GIVEN** múltiples posts con contenido relevante
- **WHEN** se realiza una búsqueda
- **THEN** los resultados deben estar ordenados por relevancia (BM25).
