# PLAN-009 — Migrador de WordPress (Fase 5 · capability 4)

- **Issue:** #28 (https://github.com/atareao/skribo/issues/28)
- **Change OpenSpec:** `openspec/changes/wp-migrator/`
- **Rama:** `feature/wp-migrator`
- **Estado:** planificación (spec pendiente de aprobación)

## Objetivo
Importar contenido de WordPress (export WXR + carpeta `uploads/`) hacia skribo preservando slugs, URLs, medios y términos, de forma idempotente.

## Alcance
- Subcomando `skribo import wordpress` (`--input`, `--media-dir`, `--map`, `--dry-run`).
- Parseo WXR, mapeo de tipos/estados, conversión HTML→Markdown, precompilación de `content_html`.
- Medios con dedup `sha256` e imagen destacada; términos y `post_terms`.
- `redirects` 301 para URLs antiguas; idempotencia por `posts.external_id`.
- Reporte de importación y documentación en `docs/wordpress-migrator.md`.

## No-goals
- Dump SQL de MySQL, comentarios, usuarios/autenticación, plugins/temas, shortcodes no soportados.

## Metodología
Issue → change OpenSpec → spec (aprobación) → TDD RED→GREEN→REFACTOR → auditoría (`@rust-reviewer`) → `openspec archive` → PR a `development`.

## Tareas
Detalle en `openspec/changes/wp-migrator/tasks.md` (10 grupos). Se marcarán a medida que avance la implementación TDD.

## Criterios de aceptación
- URLs antiguas resuelven (200 o 301 correcto) tras importar un fixture de prueba.
- Reejecutar el import no duplica contenido.
- Gates verdes: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
