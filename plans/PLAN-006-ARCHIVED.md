# PLAN-006 — Integraciones reales de settings (Fase 5)

**Issue:** #17 (cerrado — PR #18) · **OpenSpec change:** `settings-integrations` · **Rama:** `feature/settings-integrations`

## Objetivo
Sustituir la validación de formato de `POST /api/admin/settings/test/*` por verificaciones
reales con timeout y feedback honesto, con manejo correcto de secretos enmascarados.

## Alcance
- Backend `src/api.rs`: handlers `test_matrix|valet|mastodon|opengist|umami|smtp`.
- Contrato de máscara: secreto con máscara exacta → usar valor persistido del `RuntimeConfig`.
- Tests deterministas (sin red real).

## Fuera de alcance
- Cambios de contrato para el frontend (mismo `ApiResponse {ok,error?}`).
- MCP y subida de media (otras capabilities de Fase 5).

## Tareas
Ver `openspec/changes/settings-integrations/tasks.md`.

## Criterios de aceptación
- Los 6 endpoints devuelven `ok:true` en éxito y `ok:false` con mensaje en fallo/timeout.
- Timeout ≈10 s; el servidor no se bloquea más allá.
- Secretos enmascarados resueltos desde la BD.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` verdes.
- Auditoría `@rust-reviewer` APROBADA.
