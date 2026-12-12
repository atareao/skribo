# Handoff — skribo — 2026-12-12

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable) sucesor de WordPress preservando URLs y SEO.

## Estado
- Fases 1–3 **cerradas, mergeadas y archivadas**.
- **Fase 4 `admin-panel` (issue #14) COMPLETA y MERGEADA en `development`** (PR #15, merge commit `7b383ca`).
  - **admin-shell** — react-router-dom v7, `AdminLayout` (Drawer/Sider, guard de sesión), cliente API tipado con propagación 401/403. Auditado ✅.
  - **admin-posts** — listado (filtros + búsqueda real `/api/admin/search` + paginación con `total` real), editor crear/editar (previsualización Markdown, errores 409/400/404), metadatos 1:1 (podcast/software) + términos.
  - **admin-settings** — formulario por categorías, secretos enmascarados, botones «Probar» por integración.
  - **Backend (mínimo, con spec delta)** — `AdminPostResponse` (metadatos 1:1 + `term_slugs`) sin tocar la serialización pública; sync de términos en transacción; `/api/admin/search` filtra por `post_type`/`status`.
  - Auditorías `@rust-reviewer` y `@react-reviewer` **APROBADAS** (tras fixes).
  - OpenSpec `admin-panel` **archivado** (`openspec/changes/archive/2026-12-12-admin-panel/`); specs consolidadas en `openspec/specs/`.
  - `docs/admin-panel.md` escrito con decisiones y follow-ups.
- **Fase 5 · capability 1 `settings-integrations` (issue #17) COMPLETA y MERGEADA en `development`** (PR #18, merge commit `bdfd8fb`).
  - **HTTP real** (`reqwest`, rustls, timeout ~10 s): `matrix`, `valet`, `mastodon`, `opengist`, `umami` → 2xx `{ok:true}`, si no `{ok:false, error}`.
  - **Correo vía apimail**: `smtp.*` → `mail.*` (`enabled`, `api_url`, `api_key` [secreto], `from_email`, `from_name`); `test/mail` verifica `GET {api_url}/api/whoami` con Bearer. **`lettre` eliminado.**
  - **Contrato de máscara**: `resolve_secret` usa el valor persistido en BD si el campo llega con la máscara exacta.
  - Fix: `room_id` de Matrix percent-encoded como segmento único.
  - Auditorías `@rust-reviewer` y `@react-reviewer` **APROBADAS**; OpenSpec archivado (`openspec/changes/archive/2026-12-12-settings-integrations/`); docs `dynamic-config.md`/`admin-panel.md` actualizadas.
  - Verificación: backend **251 tests** ✅ · clippy/fmt ✅ · frontend build/lint/**83 tests** ✅.
- **Fase 5 · capability 2 `mcp-native` (issue #22) COMPLETA y MERGEADA en `development`** (PR #23, merge commit `6ee12f0`).
  - **Servidor MCP nativo** con `rmcp` tras **feature Cargo `mcp` opt-in** (sin ella no se compilan `rmcp`/`schemars`, `/mcp` → 404 y `mcp-stdio` avisa «no compilado»).
  - **6 tools de contenido** delegando en `content::*`: `list_posts`, `get_post`, `search_posts` (lectura) · `create_post`, `update_post`, `delete_post` (escritura, invalidan sitemap). Errores de dominio → tool errors (`isError:true`) con códigos estables.
  - **Transportes mutuamente excluyentes**: HTTP Streamable en `mcp.http_path` (default `/mcp`) con `Authorization: Bearer {mcp.bearer_token}` (comparación en tiempo constante, fail-closed: token vacío → 401) y `skribo mcp-stdio` (JSON-RPC limpio por stdout).
  - Gating runtime fail-closed: `enabled`/`transport`/`bearer_token` en vivo; `http_path` fijo en arranque.
  - Auditorías `@rust-reviewer` **APROBADAS** (tras fix de exención dinámica de `http_path` y tests de protocolo); OpenSpec archivado (`openspec/changes/archive/2026-12-12-mcp-native/`); spec consolidada en `openspec/specs/mcp-server/`; `docs/mcp-native.md`.
  - Verificación: **254 tests** sin feature ✅ · **284 tests** con `--features mcp` ✅ · clippy `-D warnings` (con y sin feature) ✅ · fmt ✅.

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
Continuar la **Fase 5**. Capabilities 1 (integraciones reales) y 2 (**MCP nativo**) cerradas. Siguientes: **subida de media** y **migrador WordPress**. Flujo: issue → OpenSpec change → plan → TDD → auditoría → archive → PR.

## APIs admin (backend, `src/api.rs` `admin_routes`)
`GET /api/admin/me` · `GET|PUT /api/admin/settings` · `POST /api/admin/settings/test/{matrix,valet,mastodon,opengist,umami,mail}` · `GET /api/admin/search` (acepta `q`,`post_type`,`status`,`limit`,`offset`) · `GET|POST /api/admin/posts` · `GET|PUT|DELETE /api/admin/posts/{id}` (`GET` devuelve `AdminPostResponse`). Auth por cookie `skribo_session`.

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive; `docs/<feature>.md` por capability.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo a protegidas). Commits conventional + gitmoji.
- **Pitfall compilación:** en `admin-ui` el oráculo es `npm run build` (`tsc -b && vite build`); `npx tsc --noEmit` NO valida la app.
- **Pitfall subagentes:** los lotes grandes agotan el límite de pasos de `frontend-dev`/`backend-dev` y dejan árboles rotos. Trocear en sub-tareas pequeñas, exigir build/lint/vitest (o cargo) verdes antes de commitear y commitear un estado que compile si se acerca al límite.
- **`@plan-writer`** puede desviarse (escribió un `PLAN.md` en vez de editar `openspec/`); verificar el resultado.

## Riesgos y notas
- (Heredados Fase 3) El lookup de `redirects` degrada destinos inseguros a 404 renderizada en silencio. `ring 0.17.14` con `#[allow(deprecated)]` justificado en `emails_match()`.
- Follow-ups MCP (en `docs/mcp-native.md`): comparación de token con fuga de longitud (usar digest/HMAC); hot-reload de `mcp.http_path`; tools de settings/media.
- Follow-ups Fase 4 (en `docs/admin-panel.md`): integraciones reales de `/settings/test/*`; contraseñas de post (hash + preservar-en-ausencia); extracción de subcomponentes del editor; `lazy()` por ruta; test combinado de filtros de búsqueda; normalizar eco de `limit`/`offset` en `/api/admin/search`.
