# Handoff — skribo — 2026-12-11 19:43

## Objetivo
CMS monousuario en Rust (binario único, despliegue inmutable) sucesor de un WordPress preservando URLs y SEO. Fase 1 (`config-setup-auth`) con Grupos 1–3 cerrados, auditados y en `development`; solo falta la verificación E2E manual (Grupo 4.4) y archivar el change.

## Estado
- Hecho:
  - Fase 0 (línea canónica en `development`): andamiaje, SQLite WAL, HTTP `/health`, `admin-ui` React19+AntD6. Artefactos de build portados desde la rama huérfana: `Containerfile` (multi-stage → distroless), `Justfile`, `templates/base.html`, `static/.gitkeep`; y `.opencode/` (comandos `opsx-*` + skills `openspec-*`).
  - Grupo 1 `dynamic-config`: `src/config/settings.rs` (ArcSwap, reload en caliente), `GET/PUT /api/admin/settings`; auditado APROBADO.
  - Grupo 2 `setup-wizard`: middleware 302 → `/admin/setup`, `GET/POST /admin/setup`, `reset-auth`, `SetupWizard.tsx`; auditado APROBADO.
  - Grupo 3 `oidc-auth`: `src/api/auth.rs` (OIDC PKCE S256+state+nonce, JWKS TTL 1h, cookie `skribo_session` HMAC 24h, `oidc_pkce` 600s), `GET /auth/oidc/{login,callback,logout}`, `auth_middleware` (`/admin*` y `/api/admin*`, excluye `/admin/setup` y `/auth/oidc/*`), `GET /api/admin/me`, `Login.tsx`+`AuthContext`, `App.tsx` responsive. `@rust-reviewer` APROBADO y `@react-reviewer` cambios aplicados.
  - PRs mergeados: **#4** (Fase 1 Grupos 1–3), **#5** (port Containerfile/Justfile), **#6** (HANDOFF), **#7** (port `.opencode`); **#2 CLOSED** (Fase 0 huérfana).
  - Divergencia Fase 0 RESUELTA: `feature/scaffold-project` era un esqueleto vacío (módulos de 1 byte), sin código valioso; su change ya estaba archivado en `development`. Rama **borrada** (local y remoto). Repo limpio: solo `development` y `main`.
  - Quality gates finales verdes: backend `cargo test` 84 passed · `clippy --all-targets -D warnings` 0 · `fmt --check` limpio; frontend `tsc`/`lint`/`vitest` 26/`build` OK.
  - tasks 3.1–3.9 y 4.1–4.3 `[x]` en `openspec/changes/config-setup-auth/tasks.md`.
- En curso: Fase 1 — solo task 4.4 (E2E manual) y archivar el change.
- Rama base: `development` (todo integrado). Working tree limpio.

## Pendiente
Task 4.4 (E2E manual, requiere Pocket ID real): BD vacía → `just run` (cargo run -- serve) → `/admin` redirige a `/admin/setup` → wizard → login Pocket ID → `/admin/dashboard` → cambiar setting en `/admin/settings` (aplica sin reiniciar) → `skribo reset-auth` reactiva el wizard. Tras pasar: `openspec archive config-setup-auth` y marcar 4.4 `[x]`.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout development && git pull origin development
just test            # 84 verdes
just lint && just fmt
just run             # E2E manual (task 4.4), requiere Pocket ID configurado
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan → RED→GREEN→REFACTOR → archive.
- Ramas: `feature/*` desde `development`, PR a `development` (nunca commit directo).
- Commits conventional + gitmoji (`✨ feat`, `🐛 fix`, `📝 docs`, `♻️ refactor`, `✅ test`, `🔧 chore`).
- Gates obligatorios: `clippy --all-targets -- -D warnings`, `fmt --check`, `cargo test`; frontend `tsc`, lint, `vitest run`, build.

## Riesgos y notas
- `ring 0.17.14`: `constant_time::verify_slices_are_equal` `@deprecated`; usado con `#[allow(deprecated)]` en `emails_match()`.
- Decisiones fijadas: JWKS TTL 1h · cookie sesión 24h sin refresh · sin rate limiting en `/auth/oidc/*` (diferido a hardening) · `session_secret` <32b = error de config (500).
- `static/` solo tiene `.gitkeep` (assets no usados aún; rust-embed solo incrusta `admin-ui/dist`).
- Follow-ups: rate limiting en `/auth/oidc/*`; E2E automatizado.
