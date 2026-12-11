# Handoff — skribo — 2026-12-11

## Objetivo
CMS monousuario Rust, binario único, despliegue inmutable. Fase 0 completada (andamiaje, BD, HTTP, admin-ui). Fase 1 en curso (change `config-setup-auth`): Grupo 1 dynamic-config y Grupo 2 setup-wizard completados; siguiente Grupo 3 oidc-auth.

## Estado
- Hecho: 
  - Repo `atareao/skribo` público, ramas `main`/`development`
  - Fase 0: `Cargo.toml` stack completo, `src/` 10 módulos, SQLite WAL (pools read/write, PRAGMAs, migraciones embebidas), esquema inicial (11 tablas + FTS5), 8 tests TDD (5 BD + 3 HTTP), HTTP `/health` + logging + graceful shutdown, `Justfile` 18 recetas, `admin-ui` Vite+React19+AntD6 → `dist/`, `Containerfile` 3 etapas
  - Quality gates: `cargo build --release`, `clippy -D warnings`, `fmt --check`, `cargo test` (8/8) ✅
  - PR #2 merged (Fase 0), change `scaffold-project` archivado
  - Grupo 1 `dynamic-config` completo: `src/config/settings.rs` (`RuntimeConfig` tipado + `SettingsStore` con `ArcSwap`, reload atómico en caliente), `GET/PUT /api/admin/settings` (9 categorías, secretos enmascarados `MASKED_SECRET`, PUT transaccional con allowlist/validación), `POST /api/admin/settings/test/{matrix,valet,mastodon,opengist,umami,smtp}` sin persistir; documentado en `docs/dynamic-config.md`, tasks 1.1–1.5 `[x]` en `openspec/changes/config-setup-auth/tasks.md`
  - Grupo 1 auditado APROBADO: 45 tests verdes, `clippy -D warnings` y `fmt --check` limpios ✅
  - Grupo 2 `setup-wizard` completo: `src/web.rs` (`setup_wizard_middleware` + 302 → `/admin/setup`, SPA embebida `AdminUiAssets`/`serve_embedded_index` con base `/admin/`), `src/api.rs` (`SetupPayload` 7 campos sin prefijo, `GET /admin/setup` 200/404, `POST /admin/setup` transaccional + `setup_lock` anti-TOCTOU → 302 `/auth/oidc/login`, errores 400/409), `src/config/settings.rs` (`general.author_name`, `delete_keys()`), `src/main.rs` `reset-auth`, `admin-ui/src/pages/SetupWizard.tsx`; documentado en `docs/setup-wizard.md`, tasks 2.1–2.5 `[x]` en `openspec/changes/config-setup-auth/tasks.md`
  - Grupo 2 auditado APROBADO: 64 tests verdes, `clippy -D warnings` y `fmt --check` limpios, frontend typecheck/lint/test/build OK ✅
- En curso: Fase 1, change `config-setup-auth` — Grupos 1 y 2 cerrados, pendiente Grupo 3 oidc-auth
- Nota: la protección auth de `/api/admin/*` está diferida al Grupo 3 (tarea 3.7); hoy las rutas admin dynamic-config no llevan middleware de auth
- Método de cierre Grupo 2: `POST /admin/setup` responde 302 con `Location: /auth/oidc/login`; el SPA lo detecta con `fetch(..., {redirect:'manual'})` → `response.type==='opaqueredirect'` y navega a `/auth/oidc/login`
- Rama actual: `feature/config-setup-auth` (base: `development`)

## Pendiente
Grupo 3 completo (oidc-auth, tareas 3.1–3.9): OIDC Pocket ID (login/callback PKCE, cookie `skribo_session`), middleware de auth sobre `/admin*` y `/api/admin/*` (incl. 3.7 protección `/api/admin/*`, hoy sin auth), `Login.tsx`/`AuthContext`. Pendiente solo de bookkeeping el Grupo 4 (verificación de integración, tareas 4.1–4.4).

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/config-setup-auth
# Grupo 2 cerrado: revisar docs/setup-wizard.md y tasks 2.1–2.5 [x]
openspec show config-setup-auth
cargo test   # 64 verdes en Grupo 2
# Siguiente: Grupo 3 oidc-auth (incl. 3.7 protección /api/admin/*)
# /opsx-apply  (o pedir al agente que continúe con el Grupo 3)
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → TDD (RED→GREEN→REFACTOR) → archive
- Ramas: `feature/*` desde `development`, PR a `development`
- Commits: conventional + gitmoji (`✨ feat`, `🐛 fix`, `📝 docs`, `♻️ refactor`, `✅ test`, `🔧 chore`)
- Quality gates obligatorios: `clippy -D warnings`, `fmt --check`, `cargo test`

## Riesgos y notas
- Spec `config-setup-auth` define 3 capacidades: `dynamic-config` (ArcSwap, 9 categorías, test conexión), `setup-wizard` (condicional BD vacía, session_secret 64b, reset-auth), `oidc-auth` (Pocket ID PKCE+JWKS, cookie HMAC, middleware `/admin*`).
- Decisiones abiertas: TTL JWKS (1h?), duración cookie (24h fija?), rate limiting en `/auth/oidc/*` (¿esta fase o hardening?).
- `skribo reset-auth` borra `auth.setup_completed` y `session_secret` para reactivar wizard.
- Admin-ui: `SetupWizard.tsx`, `SiteSettings.tsx` (pestañas + test), `Login.tsx`, `AuthContext`/`useAuth`, `AdminLayout` condicional.
