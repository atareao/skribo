# Design — content-domain

## Full-Text Search: sincronización de `posts_fts`

### Decisión: triggers de BD (ya normativos en `migrations/0001_init.sql`)

Verificado en el esquema vigente: `0001_init.sql` (líneas 51-67) ya declara
los triggers `posts_fts_insert`, `posts_fts_delete` y `posts_fts_update`
sobre `posts`, con el patrón external-content correcto para FTS5
(`INSERT INTO posts_fts(rowid, ...)` y comando `'delete'` con los valores
antiguos). Por tanto **no se añade migración `0002`**: recrear triggers
idénticos sería churn con riesgo, sin cambio de comportamiento.

### Justificación (trigger vs. capa de aplicación)

- **Consistencia transaccional**: el índice se actualiza en la misma
  transacción que la escritura en `posts`; imposible que diverjan por un
  olvido en la capa de aplicación.
- **Cobertura total de escritores**: cualquier vía que escriba en `posts`
  (API admin, CLI `reindex`, MCP, SQL directo, futuras features) mantiene
  la FTS sincronizada sin tocar código. Con mantenimiento en aplicación,
  cada nuevo escritor debería acordarse de replicar la lógica
  (con su ventana de fallo parcial).
- **El patrón es delicado**: en FTS5 external-content el borrado exige el
  comando especial `'delete'` con los valores antiguos; centralizarlo en
  DDL evita duplicarlo (y romperlo) en cada ruta de aplicación.
- **Coste aceptado**: sobrecarga por escritura (un delete+insert en el
  índice por UPDATE). Irrelevante para un CMS monousuario.

### `skribo reindex`

`reindex_all_posts` recompila `content_html` y, al final, ejecuta
`INSERT INTO posts_fts(posts_fts) VALUES ('rebuild')` para reconstruir el
índice desde `posts` (cura cualquier desincronización previa).

### Búsqueda

`search_posts(query, limit, offset)` en `src/content/db.rs`:
`MATCH` sobre `posts_fts` con `JOIN posts p ON p.rowid = posts_fts.rowid`,
orden `bm25(posts_fts)` (menor = más relevante). La consulta de usuario se
sanitiza (`fts_match_query`): cada término entrecomillado con `"` duplicada
(escape FTS5), términos sin alfanuméricos descartados; sin términos → 400.
Diacríticos: los resuelve el tokenizador `unicode61 remove_diacritics 2`
declarado en la tabla. Endpoint admin: `GET /api/admin/search?q=...`
(solo lectura, `read_pool`). El SSR público es no-goal en esta fase.
