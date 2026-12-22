# PLAN-031 — Semántica de edición de episodios (issue #89)

**Issue:** #89 — ✨ feat(episodes): semántica de edición de episodios (published_at, series_id, despublicar, scheduled_at)
**Change OpenSpec:** `episode-edit-semantics`
**Rama:** `feature/episode-edit-semantics` (desde `development` @ 208a17e)
**Fecha:** 2026-12-22

## Objetivo

Que `PUT /api/admin/episodes/{id}` respete y persista `published_at` y `series_id` del payload, soporte despublicar (`status=draft`) y programar (`status=scheduled` + `scheduled_at`) con una máquina de estados documentada, sin cambios de schema ni de configuración.

## Estado actual (verificado en CLI el 2026-12-22)

- `NewEpisodePayload` (`src/api/episodes.rs:47`): `published_at: Option<String>` existe pero está marcado `#[allow(dead_code)]` — se acepta y se ignora. No hay campos `series_id` ni `scheduled_at`.
- `update_episode` (`src/api/episodes.rs:246`): construye `NewEpisode` con `series_id/published_at/scheduled_at = existing.*` (L293, L305-306): el payload se descarta. `status` sí se parsea del payload.
- El schema ya soporta todo (`migrations/20261216000000_series_episodes_refactor.up.sql`): `episodes.scheduled_at TEXT`, `status CHECK IN ('draft','published','scheduled','archived')`, `UNIQUE(series_id, slug)`, `UNIQUE(series_id, number)`, FK `series_id → series(id) ON DELETE CASCADE`.
- FTS5 se sincroniza sola: triggers `episodes_fts_insert/delete/update` (misma migración). No hay trabajo manual de FTS.
- Errores (`src/error.rs`): `Validation` → 400, `Conflict` → 409, `NotFound` → 404. `map_db_error` (`src/content/episode_repo.rs:628`) ya mapea violaciones UNIQUE a 409.
- `episode_repo::update` ya persiste todos los campos del struct `NewEpisode` (series_id, published_at, scheduled_at) — la capa repo no necesita cambios.
- Panel: `EpisodeEditor.tsx` ya tiene select de estado (incluye `scheduled`), campo `published_at` (Dayjs) y botón Despublicar (PUT con `status:'draft'`). Tipos TS `NewEpisodePayload` (`admin-ui/src/types/content.ts:245`) sin `series_id`/`scheduled_at`. No hay campo para `scheduled_at`.
- Tests existentes de episodios en `tests/admin_api.rs` (`admin_api_episodes_update`, `admin_api_episodes_publish_honors_published_at`, etc.).

## Diseño propuesto (se aprueba/rechaza en la spec OpenSpec)

### Payload
Extender `NewEpisodePayload` (struct compartido por POST y PUT):
- `series_id: Option<i64>` — solo se aplica en PUT (POST toma la serie de la ruta).
- `scheduled_at: Option<String>` (RFC3339) — solo se aplica en PUT.
- `published_at: Option<String>` (RFC3339) — deja de estar dead-code; se aplica en PUT. POST sigue fijando fecha vía `POST /episodes/{id}/publish`.
- Formato de fecha inválido → 400 Validation.

### Máquina de estados (PUT status)
Permitidas: todo desde `draft`; `published → draft|scheduled|archived`; `scheduled → draft|published|archived`; `archived → draft` (restaurar).
Inválidas (400): `archived → published`, `archived → scheduled`. Mismo estado = no-op 200.

### Reglas de fecha
- `scheduled` exige fecha efectiva: `scheduled_at` del payload o la existente; si falta → 400.
- `published` vía PUT asegura fecha: si payload y existente son None → `now` (misma semántica que `POST /publish`).
- Despublicar (→ draft) no borra fechas (`published_at` es histórico; `scheduled_at` solo es significativo con status=scheduled).

### Integridad al mover de serie (PUT series_id)
- Serie destino inexistente → 404.
- Meta revalidada contra el tipo de la serie destino (podcast exige audio, show exige video) → 400 si no aplica.
- Colisión de slug/número en la serie destino → 409 (vía `map_db_error` existente).

## Tareas (checklist TDD completo en tasks.md del change)

- T0. Gate: proposal OpenSpec aprobada por el usuario ANTES de código.
- T1. RED: tests de integración nuevos (`tests/admin_episodes_edit.rs` o ampliación de `tests/admin_api.rs`): published_at, series_id (éxito/404/409/revalidación meta), despublicar, scheduled+scheduled_at (400 sin fecha), published asegura fecha, archived→published 400.
- T2. GREEN: implementación en `src/api/episodes.rs` (payload + validaciones + transiciones). Escrituras solo por write_pool.
- T3. Frontend: tipos TS (`series_id?`, `scheduled_at?`) + campo fecha en EpisodeEditor cuando status=scheduled + tests vitest; `npx tsc -b` (NUNCA `tsc --noEmit` en admin-ui).
- T4. Gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --no-fail-fast` 0 fallos; `npx tsc -b` + `npm run build` en admin-ui.
- T5. Docs: `docs/episode-edit-semantics.md`; marcar deuda resuelta en `docs/admin-api-ui.md` §7.
- T6. Cierre: PR a `development` (gitmoji ✨), issue #89 cerrado con evidencia, `openspec archive episode-edit-semantics`, renombrar plan a `plans/PLAN-031-ARCHIVED.md`.

## Criterios de aceptación (issue #89)

- Tests de integración RED→GREEN: PUT con published_at/series_id, despublicar, scheduled+scheduled_at, 4xx en transiciones inválidas.
- Gates limpios (fmt, clippy -D warnings, test 0 fallos, tsc -b 0 errores).
- Proposal aprobada antes de código; docs actualizado; PR a development.

## Restricciones

- Escrituras solo por `write_pool`; cero env/flags nuevos; sin migraciones (el schema ya soporta todo).
- Un issue = una sesión; este plan se archiva al cerrar.