# Full-Text Search (full-text-search)

**Qué es:** Implementación de FTS5 para indexar contenido de posts (`posts_fts`), permitiendo búsquedas avanzadas y sensibles a diacríticos.
**Ficheros implicados:** `src/content/db.rs`, `src/content/mod.rs`, `design.md`.
**Cómo funciona:**
1. **Indexación:** FTS5 con tabla `posts_fts` y tokenizador `unicode61 remove_diacritics 2`.
2. **Sincronización:** Se mantiene por **triggers** de la BD (ej. `0001_init.sql`), asegurando consistencia en CRUD.
3. **Búsqueda:** Endpoint `GET /api/admin/search?q=&limit=&offset=`. Utiliza BM25 y saneamiento de query (`fts_match_query`).
4. **Reconstrucción:** La indexación se actualiza vía `skribo reindex`.
**Variables/Config:** El tokenizador está fijo (`unicode61 remove_diacritics 2`).
**Cómo habilitar/desplegar:** Ejecutar `skribo reindex` para construir el índice inicial.
**Decisiones:** Uso de triggers de BD para garantizar atomicidad y consistencia de la sincronización.
**Follow-ups:** Documentar la justificación de la sincronización vía triggers en `design.md` (referencia a `0001_init.sql`).