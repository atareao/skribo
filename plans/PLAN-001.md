# PLAN-001 — Andamiaje del proyecto Skribo

- **Issue:** https://github.com/atareao/skribo/issues/1
- **Change OpenSpec:** `openspec/changes/scaffold-project/`
- **Estado:** pendiente de aprobación de la spec

## Objetivo

Dejar un proyecto Rust compilable (`cargo build --release`) y arrancable
(`skribo serve`) con HTTP + SQLite funcionando, que fije la estructura de módulos,
el esquema de BD y el pipeline de build (embed del frontend admin) para las
capacidades posteriores.

## Alcance de esta fase

- Estructura de `src/` y `Cargo.toml` con el stack base.
- SQLite en WAL con pools lectura/escritura, PRAGMAs y migraciones embebidas.
- `migrations/0001_init.sql` con el esquema inicial del dominio.
- Servicio HTTP (`axum`) con `GET /health`, logging y apagado ordenado.
- Esqueleto `admin-ui/` (Vite + React 19 + Ant Design v6) compilando a `dist`.
- `Containerfile` multi-etapa y `Justfile`.

## No-goals

- Contenidos, SSR público, SEO, panel admin funcional, MCP, integraciones,
  migrador de WordPress, auth OIDC, configuración dinámica en caliente.

## Artefactos de planificación (OpenSpec)

- `proposal.md` — motivación y capacidades nuevas (`http-service`, `database`).
- `specs/http-service/spec.md` y `specs/database/spec.md` — contrato de comportamiento.
- `design.md` — decisiones técnicas (axum, sqlx, dos pools, rust-embed).
- `tasks.md` — checklist de implementación en 4 grupos.

## Tareas (resumen; detalle en tasks.md)

1. Andamiaje del repositorio (Cargo.toml, src/, Justfile, admin-ui/, Containerfile).
2. Persistencia SQLite (migración, pools, PRAGMAs, migraciones embebidas).
3. Servicio HTTP (`/health`, `serve`, logging, apagado ordenado).
4. Verificación de integración (clippy, fmt, tests, e2e).

## Verificación de cierre

- `cargo build --release` verde.
- `cargo clippy -- -D warnings` y `cargo fmt --check` limpios.
- `cargo test` con los escenarios de `http-service` y `database` en verde.
- `cargo run -- serve` sobre BD nueva aplica migraciones y responde `GET /health` 200.

## Roadmap posterior (fases futuras, cada una con su issue + change)

Config en caliente + Setup Wizard · Auth OIDC · Dominio de contenidos + Markdown/FTS5 ·
SSR público + SEO · Panel admin React · Integraciones (Matrix/Valet, Mastodon, OpenGist,
Umami) · MCP · CLI migrate/check/backup/reindex · Despliegue definitivo.
