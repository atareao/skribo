# Spec Delta

## REMOVED Requirements

### Requirement: FTS5 y Tokenizador
### Requirement: Sincronización y Ranking

## ADDED Requirements

### Requirement: FTS5 sobre episodios
El sistema SHALL utilizar la tabla FTS5 `episodes_fts` (con `title`, `content_html`, `meta`) sobre la tabla `episodes`, aplicando el tokenizador `unicode61 remove_diacritics 2` y ranking BM25. NO SHALL existir `posts_fts`.

#### Scenario: Búsqueda insensible a diacríticos
- **GIVEN** un episodio contiene la palabra 'tildes'
- **WHEN** se busca 'tildes' (sin tilde)
- **THEN** el episodio aparece en los resultados

#### Scenario: Sincronización CRUD
- **GIVEN** un episodio es creado, actualizado o borrado
- **WHEN** se guarda/actualiza/elimina
- **THEN** `episodes_fts` refleja el cambio inmediatamente

#### Scenario: Orden por relevancia
- **GIVEN** múltiples episodios relevantes
- **WHEN** se realiza una búsqueda
- **THEN** los resultados se ordenan por relevancia (BM25)
