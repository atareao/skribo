# Semántica de edición de episodios (issue #89)

## 1. Qué es
PUT /api/admin/episodes/{id} pasa a respetar la semántica completa de edición: `published_at` y `scheduled_at` del payload (RFC3339), movimiento de `series_id`, despublicar vía `status=draft` sin borrar fechas, y una máquina de estados de episodios con 4xx en transiciones inválidas. El panel admin (EpisodeEditor) envía `scheduled_at` cuando status='scheduled'. Antes: el handler ignoraba published_at/series_id/scheduled_at (los conservaba de `existing`) y no validaba transiciones.

## 2. Ficheros implicados
- src/api/episodes.rs — `NewEpisodePayload` (+`series_id`, +`scheduled_at`, `published_at` activado) y `update_episode` reescrito. POST create_episode NO cambia (ignora los campos nuevos).
- tests/admin_episodes_edit.rs — 14 tests de integración (nuevo).
- admin-ui/src/types/content.ts — `NewEpisodePayload` TS += `series_id?`, `scheduled_at?`.
- admin-ui/src/pages/EpisodeEditor.tsx — campo "Fecha programación" (DatePicker) + buildPayload envía `scheduled_at` solo si status='scheduled'.
- admin-ui/src/pages/EpisodeEditor.test.tsx — +4 tests (ISO cuando scheduled, null cuando no, Despublicar PUT draft, error 400 visible).
- openspec/changes/episode-edit-semantics/ y plans/PLAN-031.md (proceso SDD+TDD).

## 3. Cómo funciona
Orden de validaciones en update_episode: episodio existe → serie destino existe (404 si no) → slug no reservado (400) → parseo de status + máquina de estados (400) → meta revalidada contra el tipo de la serie DESTINO (400) → fechas RFC3339 del payload (400 si inválidas) → reglas de fecha por estado objetivo.
Máquina de estados (from→to): draft→cualquiera; published→draft|scheduled|archived (+published no-op); scheduled→draft|published|archived (+scheduled no-op); archived→SOLO draft (restaurar); archived→published/scheduled = 400; mismo estado = 200 no-op.
Reglas de fecha: `scheduled` exige fecha efectiva (payload o existente) si no 400; `published` garantiza published_at (~now UTC si no hay); despublicar (→draft) NO borra fechas; cualquier fecha del payload no RFC3339 = 400.
Movimiento de serie: destino inexistente = 404; colisión de slug/number en la serie destino = 409 (UNIQUE vía map_db_error); meta revalidada contra el tipo destino (podcast exige audio, show exige video) = 400 si no cumple.
El order de validaciones pone la máquina de estados ANTES de la meta (hallazgo de auditoría: un archived→published con meta inválida debe reportar la transición, no la meta).
Persistencia: episode_repo::update vía write_pool; los triggers SQLite mantienen episodes_fts sincronizado.

## 4. Variables/Config
Ninguna: sin env/flags/migraciones nuevas (las columnas scheduled_at/status ya existían en el esquema).

## 5. Cómo habilitar/desplegar
Forma parte del binario. Orden de release habitual: `cd admin-ui && npm ci && npm run build` (rust-embed incrusta dist) → `cargo build --release`.

## 6. Decisiones Clave
- Se extendió el `NewEpisodePayload` compartido (POST/PUT) en vez de crear struct nueva; POST ignora series_id/scheduled_at.
- archived solo restaura a draft (no saltos a published/scheduled).
- Mismo estado = 200 no-op (permite PUT de otros campos sin efecto de transición).
- Despublicar conserva published_at/scheduled_at (no se borran fechas).
- El tipo TS `series_id?` existe anticipando la API, pero la UI aún NO envía series_id (mover de serie desde el editor es follow-up).
- TDD estricto: RED verificado (9 fallos genuinos) → GREEN → auditorías Rust/React con hallazgos resueltos.

## 7. Deudas y Follow-ups
- UI de movimiento de serie en EpisodeEditor (la API ya lo soporta: series_id + 404/409/400).
- episode_repo::update re-hace get_by_id redundante para verificar existencia (nota de auditoría Rust; fuera del alcance de #89).
- Deuda #91 reconfirmada: vitest full-suite flaky bajo carga paralela (Media/Posts/Redirects/SettingsForm/PostEditor); en aislado 101/101.