# TDD Task Checklist: Semántica de edición de episodios

> Issue #89. Plan: `plans/PLAN-031.md`. Gate: T0.1 aprobada ANTES de cualquier código o test.

## Phase 0: Spec (gate)

- [ ] **T0.1** Proposal OpenSpec `episode-edit-semantics` aprobada por el usuario (máquina de estados y reglas de fecha)
- [ ] **T0.2** `openspec validate episode-edit-semantics` limpio

## Phase 1: RED (tests que fallan)

- [ ] **T1.1** Tests PUT respeta `published_at` (RFC3339 válido se persiste; formato inválido → 400)
- [ ] **T1.2** Tests PUT mueve `series_id` (éxito con persistencia; serie destino inexistente → 404; colisión slug/número → 409; meta revalidada contra tipo de serie destino → 400 si no aplica)
- [ ] **T1.3** Test despublicar: `PUT status=draft` sobre episodio published → status=draft, `published_at` se conserva
- [ ] **T1.4** Test programar: `status=scheduled` sin fecha efectiva → 400; con `scheduled_at` → se persiste
- [ ] **T1.5** Test `PUT status=published` sin published_at (payload ni existente) → fija `now`
- [ ] **T1.6** Test transiciones inválidas: `archived → published` y `archived → scheduled` → 400; `archived → draft` (restaurar) → 200; mismo estado → 200 no-op
- [ ] **T1.7** Ejecutar `cargo test` → los nuevos tests FALLAN (RED) y los legacy siguen verdes

## Phase 2: GREEN (implementación mínima)

- [x] **T2.1** Extender `NewEpisodePayload` en `src/api/episodes.rs`: `series_id: Option<i64>`, `scheduled_at: Option<String>`; activar `published_at` (quitar `#[allow(dead_code)]`)
- [x] **T2.2** Validaciones en `update_episode`: fechas RFC3339 (400), serie destino existe (404), meta revalidada contra tipo de serie destino, unicidad slug/número (409 vía `map_db_error`)
- [x] **T2.3** Máquina de estados + reglas de fecha (scheduled exige fecha; published asegura fecha; archived solo sale vía draft; transición inválida → 400)
- [x] **T2.4** Ejecutar `cargo test` → 100% verde sin regresiones

## Phase 3: Frontend (admin-ui)

- [ ] **T3.1** Tipos TS: `NewEpisodePayload` += `series_id?: number | null`, `scheduled_at?: string | null` (`admin-ui/src/types/content.ts`)
- [ ] **T3.2** EpisodeEditor: campo fecha (DatePicker/Dayjs) visible cuando status=scheduled; enviar `scheduled_at` en el payload
- [ ] **T3.3** Tests vitest del editor si aplica; `npx tsc -b` 0 errores (NUNCA `tsc --noEmit` en admin-ui)

## Phase 4: Gates y cierre

- [ ] **T4.1** `cargo fmt --check` && `cargo clippy --all-targets -- -D warnings` && `cargo test --no-fail-fast` (0 fallos)
- [ ] **T4.2** En admin-ui: `npx tsc -b` && `npm run build`
- [ ] **T4.3** Docs: `docs/episode-edit-semantics.md` (qué es, ficheros, cómo funciona, decisiones); marcar deuda resuelta en `docs/admin-api-ui.md` §7
- [ ] **T4.4** PR a `development` (gitmoji ✨); issue #89 cerrado con comentario de evidencia
- [ ] **T4.5** `openspec archive episode-edit-semantics`; renombrar plan a `plans/PLAN-031-ARCHIVED.md`