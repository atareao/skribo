# PLAN-009 — Migrador de WordPress (Fase 5 · capability 4)

- **Issue:** #28 (https://github.com/atareao/skribo/issues/28)
- **Change OpenSpec:** archivado en `openspec/changes/archive/2026-12-12-wp-migrator/`; spec consolidada en `openspec/specs/wordpress-migrator/spec.md` (9 requisitos)
- **Rama:** `feature/wp-migrator`
- **Estado:** COMPLETADO y mergeado en `development` (PR #29, merge `4d4fc8b`). Plan archivado.
- **Docs:** `docs/wordpress-migrator.md`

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
Issue → change OpenSpec → spec (aprobada) → TDD RED→GREEN→REFACTOR → auditoría (`@rust-reviewer`) → `openspec archive` → PR a `development`. Cumplida de principio a fin.

## Tareas
Los 10 grupos de `tasks.md` completados y verificados. Auditoría `@rust-reviewer`: veredicto APROBADO CON CAMBIOS; hallazgos 1-7 (orquestación única, error por ítem no abortivo, confinamiento de `--media-dir`, medios en dry-run, E2E del binario, limpieza de error) resueltos en los commits `d8200b9` y `5d24d83`.

## Criterios de aceptación
- URLs antiguas resuelven (200 o 301 correcto) tras importar el fixture de prueba. ✅
- Reejecutar el import no duplica contenido (idempotencia por `external_id`). ✅
- Gates verdes: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. ✅

## Commits (`feature/wp-migrator`)
- `e930231` ✨ feat(db): `posts.external_id` con índice único parcial
- `fce8453` ✨ feat(import): parser WXR streaming y mapeo de tipos/estados
- `3e41c06` 📝 docs(openspec): propuesta, diseño, spec y tareas
- `06adceb` ✨ feat(import): conversión HTML→Markdown y precompilación de `content_html`
- `a7bf122` ✨ feat(import): persistencia de posts con idempotencia por `external_id`
- `24712b6` ✨ feat(import): importa medios con dedup sha256 e imagen destacada
- `4fc355f` ✨ feat(import): importa términos y genera redirecciones 301
- `dd5a98a` ✨ feat(import): subcomando `import wordpress` con reporte y dry-run
- `ede923d` 📝 docs(import): documenta el migrador y cierra tareas del change
- `d8200b9` ♻️ refactor(import): núcleo de orquestación único con errores por ítem no abortivos
- `5d24d83` 🔒 fix(import): confina `media-dir` ante symlinks y refina dry-run/reporte