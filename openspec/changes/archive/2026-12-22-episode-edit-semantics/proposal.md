# Proposal: Semántica de edición de episodios

## Why

Deuda registrada tras el slice admin (issue #89, `docs/admin-api-ui.md` §7): `PUT /api/admin/episodes/{id}` ignora `published_at` y `series_id` del payload (los conserva; la fecha se fija con `POST .../publish`), no hay semántica documentada para despublicar (`PUT status=draft`) y el estado `scheduled` no admite `scheduled_at` en el payload. El schema y los triggers FTS ya soportan todo; solo falta la capa de API y los tipos del panel.

## What Changes

- PUT respeta y persiste `published_at` y `series_id` cuando vienen en el payload, validando integridad referencial de la serie destino (404 si no existe), revalidando la meta contra el tipo de la serie destino y devolviendo 409 en colisión de slug/número.
- Máquina de estados de episodios documentada: transiciones permitidas y 4xx en transiciones inválidas (`archived` solo sale vía `draft`).
- `scheduled` exige fecha efectiva (`scheduled_at` del payload o la existente); `published` vía PUT asegura fecha (`now` si falta, misma semántica que `POST /publish`).
- Despublicar (`PUT status=draft` sobre publicado/scheduled) explícitamente soportado y testeado.
- Tipos TS del panel (`NewEpisodePayload`) actualizados y campo de fecha `scheduled_at` en EpisodeEditor cuando status=scheduled.

## Impact

- Affected specs: `admin_api` — delta MODIFIED sobre el requirement "Gestión de Episodios".
- Affected code: `src/api/episodes.rs`, `admin-ui/src/types/content.ts`, `admin-ui/src/pages/EpisodeEditor.tsx`, `tests/` (nuevos tests de integración).
- Sin cambios de schema (columnas `scheduled_at`/`published_at` y estados ya existen), sin env/flags nuevos, sin migraciones. Escrituras solo por `write_pool`.

## Notas de traza

- Issue #89 (punto de entrada obligatorio, asignada al usuario). Plan: `plans/PLAN-031.md`.
- Rama: `feature/episode-edit-semantics` (desde `development` @ 208a17e).
- Verificación previa 2026-12-22: `NewEpisodePayload.published_at` marcado `#[allow(dead_code)]`; `update_episode` fija `series_id/published_at/scheduled_at = existing.*`; triggers FTS `episodes_fts_*` sincronizan solos; `map_db_error` ya mapea UNIQUE → 409.