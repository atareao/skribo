# Proposal: Admin API + Admin UI para Series/Episodios

## Why

El change `series-episodes-refactor` cerró las fases 0–6 del refactor WordPress → Series/Episodios (migración, modelos/repos, FTS5, SSR público, redirects, comentarios + federación Mastodon y contacto) en el PR #84. Sus fases 7–9 (Admin API, admin-ui y verificación final) quedan diferidas a este change para archivar y mergear el slice público con un ledger OpenSpec consistente.

## What Changes

- Admin API sobre el modelo nuevo: endpoints CRUD/reorder/publish para Series, Episodios, Pages, Comments, Redirects y Settings (T7.1–T7.8).
- admin-ui (React 19 + Ant Design v6): cliente API, hooks React Query, rutas responsive (Drawer <768px / Sider), páginas y componentes del modelo nuevo (T8.1–T8.20).
- Verificación final del refactor completo: clippy/fmt/test, build release, E2E manual, docs y archive del plan (T9.1–T9.8).

## Impact

- Affected specs: `admin_api` y `admin_ui` — deltas movidos desde `series-episodes-refactor/specs/` (2026-12-18).
- Affected code: `src/api.rs` (`admin_routes`), `admin-ui/`.

## Notas de traza

- Origen: secciones Phase 7, 8 y 9 del tasks.md de `series-episodes-refactor`, movidas tal cual a `tasks.md` de este change.
- Verificación previa 2026-12-18 (slice público): `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` limpios; `cargo test --no-fail-fast` → 766 passed / 0 failed.
- Pendiente antes de implementar (reglas del repo): abrir GitHub Issue y crear plan numerado en `plans/PLAN-NNN.md`.
- Deuda conocida relevante: `CommentsDashboard` sin UI; slug `contacto` sombreado por el handler (validar en admin API).