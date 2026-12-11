# Handoff — skribo — 2026-12-11 19:39

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable) sucesor de un WordPress preservando URLs y SEO. Fase 1 (`config-setup-auth`) con Grupos 1–3 cerrados, auditados y en `development`; solo falta la verificación E2E manual (Grupo 4.4) y archivar el change.

## Estado
- Hecho:
  - Fase 0 (línea canónica en `development`): andamiaje, SQLite WAL, HTTP `/health`, `admin-ui` React19+AntD6. Artefactos de build `Containerfile` (multi-stage → distroless) y `Justfile` + `templates/base.html` + `static/.gitkeep` portados desde la rama huérfana y ya en `development`.
  - Grupo 1 `dynamic-config`: `src/config/settings.rs` (ArcSwap, reload en caliente), `GET/PUT /api/admin/settings`; auditado APROBADO.
  - Grupo 2 `setup-wizard`: middleware 302 → `/admin/setup`, `GET/POST /admin/setup`, `reset-auth`, `SetupWizard.tsx`; auditado APROBADO.
  - Grupo 3 `oidc-auth`: `src/api/auth.rs` (OIDC PKCE S256+state+nonce, JWKS TTL 1h, cookie `skribo_session` HMAC 24h, `oidc_pkce` 600s), `GET /auth/oidc/{login,callback,logout}`, `auth_middleware` (`/admin*` y `/api/admin*`, excluye `/admin/setup` y `/auth/oidc/*`), `GET /api/admin/me`, `Login.tsx`+`AuthContext`, `App.tsx` responsive. `@rust-reviewer` APROBADO y `@react-reviewer` cambios aplicados.
  - PRs: **#4 MERGED** (Fase 1 Grupos 1–3), **#5 MERGED** (port Containerfile/Justfile), **#2 CLOSED** (Fase 0 huérfana, layout divergente, superseded por #5).
  - Quality gates finales verdes: backend `cargo test` 84 passed · `clippy --all-targets -D warnings` 0 · `fmt --check` limpio; frontend `tsc`/`lint`/`vitest` 26/`build` OK.
  - tasks 3.1–3.9 y 4.1–4.3 `[x]` en `openspec/changes/config-setup-auth/tasks.md`.
- En curso: Fase 1 — solo task 4.4 (E2E manual) y archivar el change.
- Rama base: estás en `development` (todo integrado). `feature/config-setup-auth` quedó mergeada.
- Working tree: limpio (salvo este update de HANDOFF en su rama).

## Pendiente
Task 4.4 (E2E manual, requiere Pocket ID real): BD vacía → `cargo run -- serve` → `/admin` redirige a `/admin/setup` → wizard → login Pocket ID → `/admin/dashboard` → cambiar setting en `/admin/settings` (aplica sin reiniciar) → `skribo reset-auth` reactiva el wizard. Tras pasar: `openspec archive config-setup-auth` y marcar 4.4 `[x]`.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout development && git pull origin development
just test                                        # 84 verdes (usa la receta del Justfile)
just lint && just fmt                            # clippy -D warnings + fmt --check
# E2E manual (task 4.4), requiere Pocket ID configurado:
just run                                         # cargo run -- serve
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo).
- Commits conventional + gitmoji (`✨ feat`, `🐛 fix`, `📝 docs`, `♻️ refactor`, `✅ test`, `🔧 chore`).
- Gates obligatorios: `clippy --all-targets -- -D warnings`, `fmt --check`, `cargo test`; frontend `tsc`, lint, `vitest run`, build.

## Riesgos y notas
- Fase 0 huérfana `feature/scaffold-project` CERRADA: implementaba otra estructura de módulos (`src/api/mod.rs`, `src/db/{posts,comments,...}.rs`, `src/web/mod.rs`, `src/migrate/`, `src/mcp/`) incompatible con `development`; solo se portaron Containerfile/Justfile/templates/static.
- `ring 0.17.14`: `constant_time::verify_slices_are_equal` `@deprecated`; usado con `#[allow(deprecated)]` en `emails_match()`.
- Decisiones fijadas: JWKS TTL 1h · cookie sesión 24h sin refresh · sin rate limiting en `/auth/oidc/*` (diferido a hardening) · `session_secret` <32b = error de config (500).
- `static/` solo tiene `.gitkeep` (assets no usados aún por el código; rust-embed solo incrusta `admin-ui/dist`).
- Follow-ups: rate limiting, E2E automatizado, limpiar ramas remotas `feature/config-setup-auth` y `feature/scaffold-project`.
