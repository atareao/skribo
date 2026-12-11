# PLAN-003-ARCHIVED — Dominio de Contenidos + Markdown/FTS5
## Cierre de la Fase 2
**ESTADO: ARCHIVADO**
**Issue:** #10
**Commits:** `fd6e0cb`, `c473cb3`, `5d1c655`, `65ad6a5`
**Resumen validado:** 155 tests verdes. Auditoría @rust-reviewer APROBADA. Fase 2 completada y archivada.

# PLAN-003 — Dominio de Contenidos + Markdown/FTS5
## Cierre de la Fase 1
**ESTADO: PENDIENTE DE APROBACIÓN DE SPEC**
Esta fase se centra en materializar el dominio de contenidos (`posts`), el pipeline de Markdown (`content_html` precompilado) y la búsqueda de texto completo (FTS5), cumpliendo con el Issue #10.

## Objetivo
Implementar la estructura de datos de contenidos (`posts`), el pipeline de precompilación de Markdown (comrak + syntect + ammonia) y la sincronización de FTS5, asegurando la integridad de los datos y la funcionalidad de búsqueda.

## Alcance de esta fase
- **Capability `content-posts`**: Definición de tipos (`post`, `page`, `tutorial`, etc.), campos (UUID v7, slugs únicos por tipo, metadatos 1:1), taxonomías (`terms`), y API admin completa (`GET/POST/PUT/DELETE`).
- **Capability `markdown-pipeline`**: Precompilación de `content_html` al guardar (comrak + syntect + ammonia), soporte para `{{gist:ID}}` y TOC, y CLI `skribo reindex`.
- **Capability `full-text-search`**: Implementación de FTS5 (`posts_fts`) sincronizado en escrituras, búsqueda por relevancia (BM25) e insensible a diacríticos.

## No-goals
- SSR público, SEO, comentarios, integraciones (Matrix/Valet, Mastodon, OpenGist, Umami), MCP, CLI migrate/check/backup/reindex (solo `reindex` como parte del pipeline de contenido), despliegue definitivo.

## Artefactos de planificación (OpenSpec)
- `proposal.md` — motivación y capacidades nuevas (`content-posts`, `markdown-pipeline`, `full-text-search`).
- `specs/content-posts/spec.md`, `specs/markdown-pipeline/spec.md`, `specs/full-text-search/spec.md`.
- `design.md` — decisiones (triggers de FTS5, precompilación al guardar, estructura de tipos Rust).
- `tasks.md` — checklist TDD en 3 grupos (posts, markdown, fts) + verificación de integración.

## Tareas (resumen; detalle en tasks.md)
1. Definir y validar tipos de `posts` y sus relaciones (taxonomías, metadatos 1:1).
2. Implementar el pipeline de precompilación de Markdown (comrak + syntect + ammonia) y el CLI `reindex`.
3. Asegurar la sincronización de FTS5 en todas las operaciones CRUD de `posts` y validar la búsqueda.
4. Verificación (clippy, fmt, tests, build, E2E).

## Roadmap posterior (fases futuras)
Contenidos + Markdown/FTS5 (COMPLETADO) · SSR público + SEO · Panel admin CRUD completo · Integraciones (Matrix/Valet, Mastodon, OpenGist, Umami) · MCP · CLI migrate/check/backup/reindex · Despliegue definitivo.