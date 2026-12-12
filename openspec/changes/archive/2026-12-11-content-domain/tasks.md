# TDD Checklist: content-domain
## Content Posts (content-posts)
- [x] Definir tipos Rust/TS y contratos de API para `posts` (UUID v7, slugs, taxonomías).
- [x] Implementar lógica de creación de UUID v7 y timestamps en `POST /api/admin/posts`.
- [x] Implementar validación de unicidad de slug por tipo (409).
- [x] Implementar validación de FKs (ej. `tutorial_id` para `chapter`) (400).
- [x] Implementar lógica de borrado respetando FKs (`ON DELETE SET NULL`).
- [x] Escribir tests unitarios/integración para todos los escenarios BDD de `content-posts` (incl. PUT inexistente → 404, listado vacío y paginación anómala).

## Markdown Pipeline (markdown-pipeline)
- [x] Implementar el pipeline de precompilación en `src/markdown.rs` (comrak + syntect + ammonia).
- [x] Implementar soporte para expansión `{{gist:ID}}` (solo en texto fuera de code/pre y atributos) y generación de TOC con anclas.
- [x] Escribir tests unitarios para sanitización anti-XSS (ammonia): `javascript:`/`data:` en enlaces e imágenes, `<script>`, `onerror`, contenido seguro.
- [x] Implementar el CLI `skribo reindex` y su contrato.
- [x] Escribir tests de integración para `skribo reindex`.

## Full-Text Search (full-text-search)
- [x] Verificada sincronización `posts_fts` en CRUD vía triggers FTS5 de BD (`0001_init.sql`, external-content delete+insert); decisión justificada en `design.md` (sin migración 0002 redundante).
- [x] Escribir tests de integración para verificar la sincronización (crear/actualizar/borrar -> FTS5).
- [x] Escribir tests de búsqueda para verificar ranking (BM25) e insensibilidad a diacríticos.

## Integración y Verificación
- [x] Ejecutar `cargo fmt --check` y `cargo clippy -- -D warnings` en todos los módulos afectados.
- [x] Ejecutar `npx tsc --noEmit` para verificar tipos TS.
- [x] Ejecutar `cargo test` y `npx vitest run` para asegurar 100% GREEN.
- [x] Ejecutar `openspec validate content-domain --strict` y confirmar validación limpia.

## Verificación E2E
- [x] Suite de 155 tests verdes. Auditoría @rust-reviewer APROBADA. Fase 2 CERRADA.