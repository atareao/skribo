# Handoff — skribo — 2026-12-12

## Objetivo
CMS Rust skribo (binario único, sucesor de WordPress preservando URLs/SEO). **Fases 1–5 completas y publicadas**.

## Estado
- **Release `v0.1.0` en producción (`main`)**: tag `v0.1.0` + GitHub Release https://github.com/atareao/skribo/releases/tag/v0.1.0. `main` y `development` sincronizadas (mismo commit).
- Fases cerradas:
  - **Fase 1** Fundaciones: config dinámica en BD, Setup Wizard, OIDC (Pocket ID).
  - **Fase 2** Dominio de contenido: tabla única `posts` (7 tipos), CRUD admin.
  - **Fase 3** Público SSR + SEO: sitemap, feeds RSS/Atom/podcast, JSON-LD, invariantes de URL.
  - **Fase 4** Panel admin (React 19 + Ant Design v6).
  - **Fase 5** Integraciones/MCP/media/migrador: `settings-integrations` (#18), `mcp-native` (#23), `media-library` (#26), `wp-migrator` (#29).
- PR de release #30 (`development` → `main`) mergeado.
- **Despliegue local verificado**: imagen podman `skribo:local` (Containerfile multi-stage, runtime distroless) corriendo en http://localhost:18080; migrador de WordPress probado dentro del contenedor (import + redirect 301 de URLs antiguas + idempotencia).
- Gates verdes: `cargo test` (23 suites), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- Rama actual: `chore/handoff-v0.1.0` (base `development`)
- Working tree: limpio

## Pendiente
Nada bloqueante. El proyecto está entregado y publicado en `v0.1.0`. Opcionales: configurar CI en GitHub (hoy no hay checks), desplegar en un host real, y abordar los follow-ups.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout development && git pull
# Contenedor local:
just podman-build
podman run -d --name skribo-local -p 18080:8080 -v <dir-datos>:/data:U skribo:local
# Migrador de WordPress:
skribo import wordpress --input <export.wxr> [--media-dir <uploads>] [--map <mapa.json>] [--dry-run]
# Gates: cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
# Frontend (si se toca admin-ui): cd admin-ui && npm run build && npm run lint && npx vitest run
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan (`plans/PLAN-NNN.md`) → RED→GREEN→REFACTOR → auditoría (`@rust-reviewer`/`@react-reviewer`) → `openspec archive` → PR.
- Ramas `feature/*` desde `development`; PR a `development` (o `main` para release/hotfix); nunca commits directos a protegidas. Commits conventional + gitmoji.
- `docs/<feature>.md` por capability. Oráculo frontend = `npm run build` (NO `tsc --noEmit`).

## Riesgos y notas
- **CI**: el repo no tiene checks configurados en GitHub.
- **Pitfall `@plan-writer`**: puede desviarse (creó un `PLAN.md` erróneo); verificar su salida y delegar a `@general` si falla.
- **Pitfall subagentes**: agotan pasos y dejan árbol sin commitear; verificar gates con CLI y commitear a mano si hace falta.
- Follow-ups no bloqueantes: migrador (`docs/wordpress-migrator.md`: dump SQL, taxonomía `series`, shortcodes, mapeo de custom types); media (`docs/media.md`); MCP (`docs/mcp-native.md`).