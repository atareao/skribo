# Handoff — skribo — 2026-12-11 19:29

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable), sucesor de un WordPress preservando URLs y SEO. Fase 1 (change OpenSpec `config-setup-auth`) con Grupos 1–3 cerrados y auditados; solo falta la verificación E2E manual (Grupo 4.4) y archivar el change.

## Estado
- Hecho:
  - Fase 0 (PR #2, change `scaffold-project` archivado): andamiaje, SQLite WAL, HTTP `/health`, `admin-ui` React19+AntD6, `Containerfile` 3 etapas.
  - Grupo 1 `dynamic-config`: `src/config/settings.rs` (ArcSwap, reload en caliente), `GET/PUT /api/admin/settings`, tests de conexión; auditado APROBADO.
  - Grupo 2 `setup-wizard`: `src/web.rs` (middleware 302 → `/admin/setup`, SPA embebida), `GET/POST /admin/setup`, `reset-auth`, `SetupWizard.tsx`; auditado APROBADO.
  - Grupo 3 `oidc-auth` COMPLETO y auditado: `src/api/auth.rs` (OIDC PKCE S256 + state + nonce, JWKS cache TTL 1h, cookie `skribo_session` HMAC-SHA256 24h, cookie temporal `oidc_pkce` 600s), `GET /auth/oidc/{login,callback,logout}`, `auth_middleware` en `src/web.rs` (protege `/admin*` y `/api/admin*`, excluye `/admin/setup` y `/auth/oidc/*`; 401 JSON API / 302 HTML; inyecta `AdminEmail`), `GET /api/admin/me`, `Login.tsx` + `context/AuthContext.tsx` (`useAuth` con AbortController/última-petición-gana y 401/403→Login vs red/5xx→Alert+Reintentar), `App.tsx` responsive (`Grid.useBreakpoint`: Drawer solo móvil / Sider escritorio).
  - Audits: `@rust-reviewer` APROBADO (menores aplicados: mensajes 401 `Token inválido`/`Token expirado`, email constant-time, Set-Cookie robusto, limpieza PKCE en fallos); `@react-reviewer` CAMBIOS REQUERIDOS aplicados (abort/carrera/loading/responsive).
  - Quality gates finales verdes: backend `cargo test` 84 passed · `clippy --all-targets -D warnings` 0 · `fmt --check` limpio; frontend `tsc`/`lint`/`vitest` 26 passed/`build` OK.
  - tasks 3.1–3.9 y 4.1–4.3 marcadas `[x]` en `openspec/changes/config-setup-auth/tasks.md`.
- En curso: Fase 1 — solo queda task 4.4 (E2E manual) y archivar el change.
- Rama actual: `feature/config-setup-auth` (base: `development`).
- Working tree: modificados `src/api.rs`, `src/web.rs`, `src/api/auth.rs` (nuevo), `src/config/settings.rs`, tests `tests/oidc_auth_test.rs` + `tests/api_settings*_test.rs`/`tests/setup_wizard_test.rs`, `admin-ui/src/{App.tsx,Login.tsx,AuthContext.tsx,+tests}`, `openspec/.../tasks.md`, `HANDOFF.md`.
- PR abierto: #4 (feature/config-setup-auth → development). Nota: #2 (feature/scaffold-project) sigue OPEN aunque Fase 0 ya está en `development`.

## Pendiente
Ejecutar la task 4.4 (E2E manual): BD vacía → `cargo run -- serve` → `/admin` redirige a `/admin/setup` → completar wizard → login Pocket ID → `/admin/dashboard` → cambiar setting en `/admin/settings` (aplica sin reiniciar) → `skribo reset-auth` reactiva el wizard. Tras pasar, `openspec archive config-setup-auth` y marcar 4.4 `[x]`.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/config-setup-auth && git pull origin feature/config-setup-auth
openspec show config-setup-auth                 # spec del change
cargo test                                       # 84 verdes
# E2E manual (task 4.4): requiere un Pocket ID configurado
cargo run -- serve
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo).
- Commits conventional + gitmoji (`✨ feat`, `🐛 fix`, `📝 docs`, `♻️ refactor`, `✅ test`, `🔧 chore`).
- Gates obligatorios: `clippy --all-targets -- -D warnings`, `fmt --check`, `cargo test`; frontend `tsc`, lint, `vitest run`, build.

## Riesgos y notas
- `ring 0.17.14`: `constant_time::verify_slices_are_equal` está `@deprecated`; se usa con `#[allow(deprecated)]` localizado en `emails_match()` (no se añadió `subtle`).
- Decisiones fijadas en Grupo 3: JWKS TTL 1h · cookie sesión 24h sin refresh · sin rate limiting en `/auth/oidc/*` (diferido a hardening) · `session_secret` inválido (<32b) = error de config (500) coherente en login/callback.
- Sin test de integración dedicado para `session_secret` inválido (el fixture fija secreto válido); coherencia fijada por código + doc en `signing_key()`.
- `tasks.md` referencia `src/web/mod.rs` pero el fichero real es `src/web.rs` (nota menor).
- Rate limiting y E2E automatizado quedan como follow-ups de hardening para fases posteriores.
