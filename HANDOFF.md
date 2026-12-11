# Handoff — skribo — 2026-12-11

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable) sucesor de un WordPress preservando URLs y SEO. Fases 1 (`config-setup-auth`, #3) y 2 (`content-domain`, #10) cerradas y archivadas.

## Estado
- **Fase 3 `public-ssr-seo` (issue #12) CERRADA y archivada.** SSR público MiniJinja (autoescape, `content_html` precompilado), invariantes de URL (301 barra final + lookup `redirects` same-site, incl. rechazo de separadores percent-encoded en la autoridad — fix `3f7ae8f` con test RED→GREEN), sitemap/feeds cacheados en RAM y JSON-LD tipado HTML-safe. Auditoría `@rust-reviewer` APROBADA; suite backend/frontend verde.
- Rama **`feature/public-ssr-seo` lista para PR a `development`** (issue #12). Commits de la fase: `8e2a51f`, `befd0f8`, `d3c3327`, `de77099`, `3f7ae8f` + cierre (docs/archive/plan/handoff).
- Specs mergeadas en `openspec/specs/{public-ssr,url-invariants,sitemap-feeds,structured-data}/`; change en `openspec/changes/archive/2026-12-11-public-ssr-seo/`. Docs: `docs/{public-ssr,structured-data,url-invariants,sitemap-feeds}.md`. Plan: `plans/PLAN-004-ARCHIVED.md`.

## Pendiente / siguiente paso
- Abrir PR de `feature/public-ssr-seo` → `development` (issue #12). Sin push hecho por el agente de cierre.
- **Siguiente fase (roadmap PLAN-001): panel admin completo** — SPA React/Ant Design sobre las APIs existentes — **+ integraciones/MCP** (bus de eventos Matrix/Valet, Mastodon, OpenGist, MCP HTTP/stdio).

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/public-ssr-seo
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
cd admin-ui && npx tsc --noEmit && npm run lint && npx vitest run && npm run build
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive; `docs/<feature>.md` por capability.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo a protegidas).
- Commits conventional + gitmoji (`✨ feat`, `🐛 fix`, `📝 docs`, `♻️ refactor`, `✅ test`, `📦️ chore`).

## Riesgos y notas
- El lookup de `redirects` degrada destinos inseguros (externos, `//`, encoded, CR/LF, self-loop) a 404 renderizada: correcto por seguridad, pero un redirect mal dado de alta en BD «desaparece» en silencio — vigilar tras migraciones masivas.
- `ring 0.17.14`: `constant_time::verify_slices_are_equal` `@deprecated`, con `#[allow(deprecated)]` justificado en `emails_match()`.
