# Handoff — skribo — 2026-12-12

## Objetivo
Completar el CMS Rust skribo (binario único, sucesor de WordPress preservando URLs/SEO) por fases. Fases 1–4 cerradas; **Fase 5** (integraciones, MCP, media, migrador) — todas las capabilities cerradas tras esta sesión.

## Estado
- Hecho (Fase 5, mergeado/commiteado en `development` hasta capability 3):
  - **cap. 1 `settings-integrations`** (issue #17, PR #18): integraciones HTTP; correo vía apimail.
  - **cap. 2 `mcp-native`** (issue #22, PR #23): MCP nativo con `rmcp`; HTTP `/mcp` + `skribo mcp-stdio`.
  - **cap. 3 `media-library`** (issue #25, PR #26): media, miniaturas, dedup sha256, imagen destacada.
- Hecho en esta sesión (**cap. 4 `wp-migrator`**, rama `feature/wp-migrator`, PR #29 a `development`):
  - Issue #28; change OpenSpec `wp-migrator` (archivado en `openspec/changes/archive/2026-12-12-wp-migrator/`); spec consolidada en `openspec/specs/wordpress-migrator/spec.md` (9 requisitos); plan `plans/PLAN-009.md`; doc `docs/wordpress-migrator.md`.
  - Subcomando `skribo import wordpress` (`--input`, `--media-dir`, `--map`, `--dry-run`); parser WXR (`quick-xml`), conversión HTML→Markdown (`htmd`) + pipeline propio, idempotencia por `posts.external_id`, medios con dedup sha256 + imagen destacada, términos + `post_terms`, redirects 301, reporte.
  - Auditoría `@rust-reviewer`: APROBADO CON CAMBIOS → hallazgos 1-7 resueltos (`d8200b9`, `5d24d83`).
  - Gates verdes: `cargo test` (23 suites, ~360 tests), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- Rama actual: `feature/wp-migrator` (base: `development`)
- Working tree: limpio

## Pendiente
## Pendiente\nRevisar y mergear el **PR #29** (`feature/wp-migrator` → `development`): https://github.com/atareao/skribo/pull/29. Con eso se cierra la Fase 5.

## Punto de partida
```bash
cd /data/rust/skribo
git checkout feature/wp-migrator && git push -u origin feature/wp-migrator
gh pr create --base development --head feature/wp-migrator --assignee atareao
# Gates: cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
# Frontend (si se toca admin-ui): cd admin-ui && npm run build && npm run lint && npx vitest run
```

## Metodología / reglas
- SDD + TDD: issue → OpenSpec change → plan (`plans/PLAN-NNN.md`) → RED→GREEN→REFACTOR → auditoría (`@rust-reviewer`/`@react-reviewer`) → `openspec archive` → PR.
- Ramas `feature/*` desde `development`; PR a `development` (nunca commit directo a protegidas). Commits conventional + gitmoji.
- `docs/<feature>.md` por capability. Oráculo frontend = `npm run build` (NO `tsc --noEmit`).

## Riesgos y notas
- **Pitfall `@plan-writer`:** se desvió (creó un `PLAN.md` erróneo en la raíz y se negó a escribir `docs/`); se corrigió delegando a `@general`. Verificar siempre su salida.
- **Pitfall subagentes:** agotan pasos y dejan árbol sin commitear; verificar gates (`cargo test`/clippy/fmt) y commitear a mano si hace falta.
- Follow-ups migrador (en `docs/wordpress-migrator.md`): dump SQL de MySQL (`--format sql`), taxonomía `series`, conversión de shortcodes, mapeo de custom types frecuentes.
- Follow-ups no bloqueantes de caps. previas: media (`docs/media.md`) y MCP (`docs/mcp-native.md`).
- No-goals Fase 5 restantes: nada más tras el migrador.

Termina con "OK" y las rutas modificadas. NO commitees.