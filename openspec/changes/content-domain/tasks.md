# TDD Checklist: content-domain
## Content Posts (content-posts)
- [ ] Definir tipos Rust/TS y contratos de API para `posts` (UUID v7, slugs, taxonomías).
- [ ] Implementar lógica de creación de UUID v7 y timestamps en `POST /api/admin/posts`.
- [ ] Implementar validación de unicidad de slug por tipo (409).
- [ ] Implementar validación de FKs (ej. `tutorial_id` para `chapter`) (400).
- [ ] Implementar lógica de borrado respetando FKs (`ON DELETE SET NULL`).
- [ ] Escribir tests unitarios/integración para todos los escenarios BDD de `content-posts`.

## Markdown Pipeline (markdown-pipeline)
- [ ] Implementar el pipeline de precompilación en `src/markdown.rs` (comrak + syntect + ammonia).
- [ ] Implementar soporte para expansión `{{gist:ID}}` y generación de TOC con anclas.
- [ ] Escribir tests unitarios para sanitización anti-XSS (ammonia).
- [ ] Implementar el CLI `skribo reindex` y su contrato.
- [ ] Escribir tests de integración para `skribo reindex`.

## Full-Text Search (full-text-search)
- [ ] Implementar triggers de BD o lógica de aplicación para sincronizar `posts_fts` en CRUD.
- [ ] Escribir tests de integración para verificar la sincronización (crear/actualizar/borrar -> FTS5).
- [ ] Escribir tests de búsqueda para verificar ranking (BM25) e insensibilidad a diacríticos.

## Integración y Verificación
- [ ] Ejecutar `cargo fmt --check` y `cargo clippy -- -D warnings` en todos los módulos afectados.
- [ ] Ejecutar `npx tsc --noEmit` para verificar tipos TS.
- [ ] Ejecutar `cargo test` y `npx vitest run` para asegurar 100% GREEN.
- [ ] Ejecutar `openspec validate content-domain --strict` y confirmar validación limpia.