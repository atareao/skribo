# Handoff — skribo — 2026-12-12

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable) sucesor de WordPress preservando URLs y SEO.

## Estado
- Fases 1 (`config-setup-auth`, #3, PR #9), 2 (`content-domain`, #10, PR #11) y 3 (`public-ssr-seo`, #12, PR #13) **cerradas, mergeadas en `development` y archivadas**.
- **Fase 4 `admin-panel` (issue #14) EN CURSO** en rama `feature/admin-panel`.
  - Plan + propuesta OpenSpec: commit `a11902c` → `plans/PLAN-005.md` y `openspec/changes/admin-panel/` (proposal + specs `admin-shell`/`admin-posts`/`admin-settings` + tasks.md).
  - **Lote 1 `admin-shell` CERRADO** — commits `887c6de` (shell), `a779bbe` (cleanup), `43a0fb5` (propaga 401). Migrado el enrutado de `window.location.pathname` a **react-router-dom v7**; `AdminGate` (guard de sesión) → `AdminLayout` (Drawer <768px / Sider ≥md, menú con navegación, logout, Outlet); **cliente API tipado** (`api/client.ts`) con `apiRequest` + `setUnauthorizedHandler` que propaga 401/403 a la sesión (logout automático). Rutas: `/admin`, `/admin/posts[/new|/:id]`, `/admin/settings`; `/admin/setup` fuera del shell. Auditoría `@react-reviewer` **APROBADA**. Gates verdes: `npm run build`, `npm run lint`, `npx vitest run` (42/42). tasks.md sección `admin-shell` marcada `[x]`.
  - **Lote 2 `admin-posts` PENDIENTE** — lista (filtros `post_type`/`status`, búsqueda vía `/api/admin/search`, paginación, borrado con confirmación), editor (crear/editar: `title`, `slug`, `summary`, `content_md` con previsualización — el `content_html` lo precompila el backend al guardar —, `status`, `visibility`), metadatos 1:1 (`podcast_episodes` para `podcast`, `software_profiles` para `software`), taxonomías (`terms`/`post_terms`), manejo de errores 409 (slug duplicado)/400/404.
  - **Lote 3 `admin-settings` PENDIENTE** — formulario por categorías sobre `GET/PUT /api/admin/settings`; **secretos enmascarados** (`{has_value,masked}`, no reenviar en claro si no se tocan); botones "Probar" por integración (`/settings/test/{matrix,valet,mastodon,opengist,umami,smtp}`).
- Tras cerrar la Fase 4: `@react-reviewer` del change completo → `openspec archive admin-panel` → `docs/admin-panel.md` → PR a `development`.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/admin-panel
# Frontend (oráculo de compilación = npm run build, NO tsc --noEmit)
cd admin-ui && npm run build && npm run lint && npx vitest run
# Backend (sin cambios en Fase 4, pero sin regresiones)
cd .. && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

## APIs admin disponibles (backend, `src/api.rs` `admin_routes`)
`GET /api/admin/me` · `GET|PUT /api/admin/settings` · `POST /api/admin/settings/test/{matrix,valet,mastodon,opengist,umami,smtp}` · `GET /api/admin/search` · `GET|POST /api/admin/posts` · `GET|PUT|DELETE /api/admin/posts/{id}`. Auth por cookie `skribo_session`.

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive; `docs/<feature>.md` por capability.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo a protegidas). Commits conventional + gitmoji.
- **Pitfall compilación:** en `admin-ui` el oráculo es `npm run build` (`tsc -b && vite build`); `npx tsc --noEmit` NO valida la app.
- **Pitfall subagentes:** los lotes grandes agotan el límite de pasos de `frontend-dev` y dejan árboles rotos. Trocear en sub-tareas pequeñas (una capability o una por objetivo), exigir build/lint/vitest verdes antes de commitear y commitear un estado que compile si se acerca al límite.
- No-goals de Fase 4: integraciones reales y MCP (fase posterior), subida de media, migrador WordPress.

## Riesgos y notas
- (Heredados Fase 3) El lookup de `redirects` degrada destinos inseguros a 404 renderizada en silencio; vigilar tras migraciones masivas. `ring 0.17.14` con `#[allow(deprecated)]` justificado en `emails_match()`.
- Follow-ups Fase 3 no bloqueantes: rate limiting en `/auth/oidc/*`; test de `ftp://`→400; E2E automatizado.