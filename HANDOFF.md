# Handoff — skribo — 2026-12-12

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable) sucesor de WordPress preservando URLs y SEO.

## Estado
- Fases 1–3 **cerradas, mergeadas y archivadas**.
- **Fase 4 `admin-panel` (issue #14) COMPLETA — PR #15 abierto a `development`** (rama `feature/admin-panel`, push hecho).
  - **admin-shell** — react-router-dom v7, `AdminLayout` (Drawer/Sider, guard de sesión), cliente API tipado con propagación 401/403. Auditado ✅.
  - **admin-posts** — listado (filtros + búsqueda real `/api/admin/search` + paginación con `total` real), editor crear/editar (previsualización Markdown, errores 409/400/404), metadatos 1:1 (podcast/software) + términos.
  - **admin-settings** — formulario por categorías, secretos enmascarados, botones «Probar» por integración.
  - **Backend (mínimo, con spec delta)** — `AdminPostResponse` (metadatos 1:1 + `term_slugs`) sin tocar la serialización pública; sync de términos en transacción; `/api/admin/search` filtra por `post_type`/`status`.
  - Auditorías `@rust-reviewer` y `@react-reviewer` **APROBADAS** (tras fixes).
  - OpenSpec `admin-panel` **archivado** (`openspec/changes/archive/2026-12-12-admin-panel/`); specs consolidadas en `openspec/specs/`.
  - `docs/admin-panel.md` escrito con decisiones y follow-ups.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout development && git pull
# Frontend (oráculo de compilación = npm run build, NO tsc --noEmit)
cd admin-ui && npm run build && npm run lint && npx vitest run
# Backend
cd .. && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

## Tarea pendiente
**Mergear PR #15 a `development`** (tras revisión) y, a continuación, iniciar la **Fase 5** (integraciones reales y MCP, subida de media, migrador WordPress — ver no-goals de Fase 4 y follow-ups de `docs/admin-panel.md`).

## APIs admin (backend, `src/api.rs` `admin_routes`)
`GET /api/admin/me` · `GET|PUT /api/admin/settings` · `POST /api/admin/settings/test/{matrix,valet,mastodon,opengist,umami,smtp}` · `GET /api/admin/search` (acepta `q`,`post_type`,`status`,`limit`,`offset`) · `GET|POST /api/admin/posts` · `GET|PUT|DELETE /api/admin/posts/{id}` (`GET` devuelve `AdminPostResponse`). Auth por cookie `skribo_session`.

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive; `docs/<feature>.md` por capability.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo a protegidas). Commits conventional + gitmoji.
- **Pitfall compilación:** en `admin-ui` el oráculo es `npm run build` (`tsc -b && vite build`); `npx tsc --noEmit` NO valida la app.
- **Pitfall subagentes:** los lotes grandes agotan el límite de pasos de `frontend-dev`/`backend-dev` y dejan árboles rotos. Trocear en sub-tareas pequeñas, exigir build/lint/vitest (o cargo) verdes antes de commitear y commitear un estado que compile si se acerca al límite.
- **`@plan-writer`** puede desviarse (escribió un `PLAN.md` en vez de editar `openspec/`); verificar el resultado.

## Riesgos y notas
- (Heredados Fase 3) El lookup de `redirects` degrada destinos inseguros a 404 renderizada en silencio. `ring 0.17.14` con `#[allow(deprecated)]` justificado en `emails_match()`.
- Follow-ups Fase 4 (en `docs/admin-panel.md`): integraciones reales de `/settings/test/*`; contraseñas de post (hash + preservar-en-ausencia); extracción de subcomponentes del editor; `lazy()` por ruta; test combinado de filtros de búsqueda; normalizar eco de `limit`/`offset` en `/api/admin/search`.
