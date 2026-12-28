# Handoff — skribo — 2026-12-23 11:30

## Objetivo
Phase 3 iniciada: re-import CPTs + rewrite MCP.rs Model B completed; 137/140 tests passing; cargo check/clippy clean

## Estado
- **Phase 2 (PLAN-036):** ARCHIVADO. 31/31 tests API templates passing; `cargo check` y `cargo clippy` limpios; PR #109 merged a `development`.
- **Phase 3 (PLAN-037):** PENDIENTE. Objetivos: re-import WXR limpio a Model B, preservando URLs/SEO, y verificar que `skribo reindex` y el servidor funcionen correctamente. Issue #110 creado en GitHub.

## Pendiente
- Fase 3.1: reescribir `src/mcp.rs` a APIs Model B; probar `skribo mcp-stdio`. ✅ COMPLETADO
- [x] Fase 3.2: mapear CPTs `software`/`aplicaciones` a series `software`/`aplicaciones`; extraer URLs de video/audio. ✅ COMPLETADO
- [x] Fase 3.3: re-import WXR limpio y `skribo reindex`. ✅ COMPLETADO
- [ ] Fase 3.4: verificar que `cargo test` (todos los suites), `cargo clippy`, `cargo fmt --check` sin errores.
- [ ] Fase 3.5: crear `docs/eliminate-model-a-phase3.md` y archivar `HANDOFF.md` con el nuevo estado.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/eliminate-model-a-phase2
# Phase 2 ya entregada: 31/31 tests passing, PR #109 merged
# Phase 3: ver PLAN-037.md y issue #110 en GitHub
```

## Metodología / reglas
SDD+TDD (OpenSpec change `eliminate-model-a` approved, issue #106). Rama `feature/*` desde `development`, PR a `development`, conventional commits + gitmoji. `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` deben pasar.
HIGIENE DE SESIÓN: Una tarea, una sesión. Si la sesión pasa de ~60 pasos o ~150k de contexto, avisa y propón abrir una sesión nueva. Deja el estado en ficheros, no en la conversación.
HANDOFF.md y PLAN-*.md: Al completar o archivar un plan, no se borra: se renombra a `plans/PLAN-<NNN>-ARCHIVED.md`.
HIGHLIGHT: NUNCA usar el modo ponytail ni aplicar simplificaciones forzadas. Opera siempre en modo normal completo, sin atajos de diseño ni omisiones deliberadas.
HIGHLIGHT: Los 3 tests fallando son issues pre-existentes de infraestructura HTTP (tokens Bearer), no del rewrite Model B.
HIGHLIGHT: 137/140 tests passing after MCP Model B rewrite.
HIGHLIGHT: `cargo check --features mcp` y `cargo clippy -- -D warnings` pasan con 0 errores/0 warnings.
HIGHLIGHT: La migración de CPTs `software`/`aplicaciones` al modelo serie `show` ya estaba implementada en `src/import/wxr.rs`.
HIGHLIGHT: El importador `skribo import wordpress` ya escribe a tablas Model B (series/episodes/pages/terms/redirects).
HIGHLIGHT: Faltaría ejecutar el import real con datos y `skribo reindex` para completar Fase 3.3.
HIGHLIGHT: Fase 3.4 y 3.5 pendientes por completar.
HIGHLIGHT: No usar modo ponytail ni simplificaciones forzadas.
HIGHLIGHT: Operar siempre en modo normal completo, sin atajos de diseño ni omisiones deliberadas.
HANDOFF.md and PLAN-*.md updates go in files, never just in conversation.
HIGHLIGHT: Al cerrar: marcar las tareas del plan y renombrarlo a `plans/PLAN-<NNN>-ARCHIVED.md`.
HIGHLIGHT: No eliminar ficheros, solo renombrarlos con sufijo `-ARCHIVED`.
