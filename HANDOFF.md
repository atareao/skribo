# Handoff — skribo — 2026-12-11

## Objetivo
CMS monousuario Rust, binario único, despliegue inmutable. Fase 0 completada (andamiaje, BD, HTTP, admin-ui). Fase 1 en curso (change `config-setup-auth`): Grupo 1 dynamic-config completado; siguiente Grupo 2 setup-wizard.

## Estado
- Hecho: 
  - Repo `atareao/skribo` público, ramas `main`/`development`
  - Fase 0: `Cargo.toml` stack completo, `src/` 10 módulos, SQLite WAL (pools read/write, PRAGMAs, migraciones embebidas), esquema inicial (11 tablas + FTS5), 8 tests TDD (5 BD + 3 HTTP), HTTP `/health` + logging + graceful shutdown, `Justfile` 18 recetas, `admin-ui` Vite+React19+AntD6 → `dist/`, `Containerfile` 3 etapas
  - Quality gates: `cargo build --release`, `clippy -D warnings`, `fmt --check`, `cargo test` (8/8) ✅
  - PR #2 merged (Fase 0), change `scaffold-project` archivado
  - Grupo 1 `dynamic-config` completo: `src/config/settings.rs` (`RuntimeConfig` tipado + `SettingsStore` con `ArcSwap`, reload atómico en caliente), `GET/PUT /api/admin/settings` (9 categorías, secretos enmascarados `MASKED_SECRET`, PUT transaccional con allowlist/validación), `POST /api/admin/settings/test/{matrix,valet,mastodon,opengist,umami,smtp}` sin persistir; documentado en `docs/dynamic-config.md`, tasks 1.1–1.5 `[x]` en `openspec/changes/config-setup-auth/tasks.md`
  - Grupo 1 auditado APROBADO: 45 tests verdes, `clippy -D warnings` y `fmt --check` limpios ✅
- En curso: Fase 1, change `config-setup-auth` — Grupo 1 cerrado, pendiente Grupo 2 setup-wizard
- Nota: la protección auth de `/api/admin/*` está diferida al Grupo 3 (tarea 3.7); hoy las rutas admin dynamic-config no llevan middleware de auth
- Rama actual: `feature/config-setup-auth` (base: `development`)

## Pendiente
Grupo 2 (setup-wizard, tareas 2.1–2.5): middleware/`GET|POST /admin/setup`, wizard en BD vacía con `session_secret`, `skribo reset-auth`, `SetupWizard.tsx`. Después Grupo 3 (oidc-auth, incl. 3.7 protección `/api/admin/*`).

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/config-setup-auth
# Grupo 1 cerrado: revisar docs/dynamic-config.md y tasks 1.1–1.5 [x]
openspec show config-setup-auth
cargo test   # 45 verdes en Grupo 1
# Siguiente: Grupo 2 setup-wizard
# /opsx-apply  (o pedir al agente que continúe con el Grupo 2)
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
