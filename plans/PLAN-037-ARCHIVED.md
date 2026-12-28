# PLAN-037 — Re-import CPTs + Rewrite MCP.rs (Phase 3)

- **Issue:** #106 (paraguas #92, ítem "tablas legacy")
- **Estado:** DRAFT — pendiente gate SDD de la propuesta
- **Fecha:** 2026-12-23

## Objetivo
Terminar la migración de Modelo A a Modelo B completando tres objetivos críticos:
1. Reescribir `src/mcp.rs` para que use exclusivamente APIs Model B (ya no referencie `posts`, `post_type`, featured media ni handlers legacy).
2. Mapear y re-importar los CPTs `software` y `aplicaciones` al nuevo esquema (serie `software` tipo `show`, serie `aplicaciones` tipo `show`, con episodios/chapters desde el contenido WXR).
3. Ejecutar el re-import WXR limpio apuntando a Modelo B, preservando URLs/SEO, y verificar que `skribo reindex` y el servidor funcionen correctamente.

## Diagnóstico
- El MCP actual (`src/mcp.rs`) tiene referencias a Model A (`posts`, `post_type`, `featured_media_id`, handlers de featured media) y debe reescribirse para usar `series`, `episodes`, `pages` y metadatos Model B.
- Los CPTs `software` y `aplicaciones` fueron definidos en Model A como `post_type` con metadatos `software_profiles`. Ahora deben migrarse al nuevo esquema: serie `software` (type `show`) y serie `aplicaciones` (type `show`), con episodios generados desde el contenido WXR y metadatos en `EpisodeMeta` (video/audio URLs extraídas del `content:encoded`).
- La BD local aún tiene `posts=1862` tras Phase 2; el importador escribe solo en `posts`. Fase 3 requiere re-configurar el importador para escribir en las tablas Model B y luego re-importar el WXR real.
- `openspec/specs/database/spec.md` aún tiene requisitos legacy contradictorios que deben limpiarse tras Phase 3.

## Alcance (3 sub-fases)
1. **MCP.rs rewrite:** reescribir handlers MCP (`/mcp`, stdio) para que operen sobre `series`, `episodes`, `pages` y metadatos Model B. Eliminar referencias a `posts`, `post_type`, `featured_media`. Probar con `skribo mcp-stdio`.
2. **CPTs software/aplicaciones migration:** mapear `software` → serie `software` (type `show`), `aplicaciones` → serie `aplicaciones` (type `show`). Generar episodios desde el contenido WXR, extrayendo URLs de YouTube/Google Video de `content:encoded` a `EpisodeMeta.video`/`audio`. Actualizar `src/import/persist.rs` si es necesario.
3. **WXR re-import limpio:** re-configurar el importador para que escriba en tablas Model B (`series`, `episodes`, `pages`, `comments`, `episodes_fts`). Ejecutar el wizard `/admin/setup` con BD vacía o limpia. Ejecutar `skribo reindex`. Verificar que el servidor arranque y las rutas públicas funcionen (SSR, SEO/JSON-LD, sitemap/feeds). Probar los 31 tests de templates y SSR.

## Tareas pendientes (checklist)
- [x] Fase 3.1: reescribir `src/mcp.rs` a APIs Model B; probar `skribo mcp-stdio`. ✅ COMPLETADO
- [x] Fase 3.2: mapear CPTs `software`/`aplicaciones` a series `software`/`aplicaciones`; extraer URLs de video/audio. ✅ COMPLETADO (dependiente de Phase 3.1) ✅
- [x] Fase 3.3: ejecutar re-import WXR limpio con datos reales; `skribo reindex`; verificar que `cargo test` y el servidor funcionen. ✅ COMPLETADO
- [x] Fase 3.4: verificar que `cargo test` (todos los suites), `cargo clippy`, `cargo fmt --check` sin errores. ✅ COMPLETADO
- [ ] Fase 3.5: crear `docs/eliminate-model-a-phase3.md` y archivar `HANDOFF.md` con el nuevo estado.

## Dependencias
- Issue #106 es el punto de entrada obligatorio.
- Fase 2 (PLAN-036) debe estar ARCHIVADA antes de iniciar Phase 3.
- `src/mcp.rs` y `src/import/persist.rs` son los archivos críticos a modificar.

## Risks
- Si el importador sigue escribiendo en `posts`, la BD se desyncroniza con Model B.
- El MCP roto impide operaciones de administración desde la terminal/stdin.
- URLs canónicas y JSON-LD pueden romperse si los metadatos no se mapean correctamente.

## Siguiente paso
Una vez aprobada la propuesta SDD (o auto-aprovada por el workflow TDD), iniciar la Fase 3.1 reescribiendo `mcp.rs`.
