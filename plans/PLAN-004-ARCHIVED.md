# PLAN-004-ARCHIVED — SSR público + SEO

## Cierre de la Fase 3
**ESTADO: ARCHIVADO**
**Issue:** #12 (https://github.com/atareao/skribo/issues/12)
**Commits:** `8e2a51f`, `befd0f8`, `d3c3327`, `de77099`, `3f7ae8f` + cierre (docs/archive/handoff)
**Resumen validado:** suite backend 218 tests verdes + frontend (tsc/lint/vitest/build) verde; auditoría @rust-reviewer APROBADA (2 vueltas). Change archivado en `openspec/changes/archive/2026-12-11-public-ssr-seo/`; specs mergeadas en `openspec/specs/{public-ssr,url-invariants,sitemap-feeds,structured-data}/`.

# PLAN-004: Public SSR and SEO Implementation (Issue #12)

**Issue:** #12 (https://github.com/atareao/skribo/issues/12)
**Change:** `public-ssr-seo`
**State:** Pendiente de aprobación de la spec

**Objetivo:** Materializar el SSR público con MiniJinja y asegurar cumplimiento total de SEO (sitemaps, structured data, URL invariants) para Skribo.

**Alcance:** Implementación de `public-ssr`, `url-invariants`, `sitemap-feeds`, y `structured-data`. Uso de `content_html` precompilado.
**No-goals:** No se implementará protección por contraseña (`password`) en esta fase. No se modificarán las convenciones de datos existentes (e.g., `posts` table structure).

**Artefactos:**
- `openspec/changes/public-ssr-seo/proposal.md`
- `openspec/changes/public-ssr-seo/specs/*/*.md`
- `openspec/changes/public-ssr-seo/tasks.md`
- `docs/public-ssr-seo.md` (A crear tras aprobación)

**Tareas (Resumen):**
- [ ] Implementar SSR con MiniJinja y pre-compilado.
- [ ] Implementar middleware para trailing slash y redirecciones.
- [ ] Implementar sitemap index (RAM cache) y feeds (RSS/Atom/Podcast).
- [ ] Implementar JSON-LD tipado por `post_type` y meta tags.
- [ ] Ejecutar TDD (RED->GREEN->REFACTOR) y verificar sin regresiones.

**Verificación de Cierre:**
- Todos los escenarios en los `spec.md` deben pasar la validación.
- `openspec validate public-ssr-seo --strict` debe pasar.
- Pruebas unitarias/integración (`cargo test`) deben ser 100% verdes.

**Roadmap Posterior:**
- Panel admin completo (SPA React 19).
- Integraciones (Matrix, Valet, Mastodon, OpenGist).
- MCP nativo (HTTP/stdio).
- Despliegue inmutable en contenedor.
