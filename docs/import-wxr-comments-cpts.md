# Importación WXR completa: comentarios y CPTs

## Qué es

Ampliación del migrador WXR (`skribo import wordpress`) para importar contenido real de
atareao.es (Model B): parseo de `<wp:comment>`, mapeo de CPTs `aplicacion` y `capitulo`,
resolución de capítulos con `post_parent=0` y persistencia idempotente de comentarios.
Issue #114 · plan `plans/PLAN-040-ARCHIVED.md` · change `openspec/changes/import-wxr-comments-cpts/`.

## Ficheros implicados

- `src/import/mod.rs` — `WxrComment`, `WxrItem.comments`, `resolve_capitulo_parent()`, `TutorialIndex`, skip de slug vacío.
- `src/import/wxr.rs` — parser de `<wp:comment>`/`<wp:commentmeta>`; `WxrItemBuilder::build()` hereda el `post_id` del ítem si el comentario no trae `wp:comment_post_id`; `series_for_item()` mapea `aplicacion` → serie `aplicaciones` y `capitulo` → capítulo del tutorial padre.
- `src/import/persist.rs` — `persist_comments_tx()`, `normalize_imported_slug()` (sanitiza `_` → `-`), asignación de `number` (podcast sin meta `number` usa next number; `menu_order` solo para `capitulo` > 0), resolución de la serie del capítulo vía `resolve_capitulo_parent`, `import_redirect` no genera redirect desde `/`.
- `src/import/run.rs` — orquestación de comentarios en la transacción y resumen con contadores de comentarios.
- Tests: `tests/import_comments_test.rs`, `tests/import_cpts_test.rs`, `tests/import_idempotency_test.rs`, `tests/import_bugfix_test.rs`, `tests/import_wxr_comment_inherited_post_id_test.rs`.

## Cómo funciona

1. El parser materializa los comentarios dentro de cada `WxrItem`.
2. Tras persistir episodios y páginas, `persist_comments_tx` inserta en `comments` con
   `episode_id` resuelto por `episode_map` (`wp:post_id` → `episode.id`).
3. Estado de comentario: `1` → `approved`, `0` → `pending`, `spam` → `spam`, `post-trashed` → se omite.
4. Idempotencia: episodios por `(series_id, slug)`; comentarios por `(episode_id, author_name, created_at)`.
5. Los `capitulo` se resuelven al tutorial por `wp:post_parent`, `tutorial-id` o `<link>` `/tutorial/<slug>/`; si no se resuelve, se omiten con motivo `capitulo sin tutorial padre`.

## Cómo ejecutar

```bash
SKRIBO_DB_PATH=/data/skribo.db \
SKRIBO_MEDIA_DIR=/data/containers/volumes/wprs-uploads \
./target/release/skribo import wordpress \
  --input /tmp/opencode/skribo-export-complete.xml [--dry-run]
```

Resultado del import (2026-12-25, BD `/data/skribo.db`, backup `/tmp/opencode/skribo.db.bak`):
2.352 ítems nuevos + 858 ya importados, 2.299 redirects, 24 términos,
10.001 comentarios (10.098 omitidos/duplicados, 2 errores: comentarios de un attachment),
0 errores de ítems. Reejecución idempotente: 0 nuevos.

## Decisiones y follow-ups

- Los 11 comentarios `post-trashed`, 35 de páginas y 2 de un attachment no se importan
  (la tabla `comments` referencia `episodes`).
- 3 capítulos sin tutorial padre (`wp:11`, `wp:15`, `wp:16818`) se omiten.
- Los ítems `auto-draft` y los `draft` con slug vacío se omiten.
- Follow-up abierto: la serie `podcast` choca con el slug reservado `podcast` en
  `is_reserved_slug` (`src/public/handlers.rs`), así que `/podcast/<slug>/` devuelve 404.