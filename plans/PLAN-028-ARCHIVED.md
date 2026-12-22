# PLAN-028 — Fase 5: Comentarios + Federación Mastodon

**ARCHIVADO (2026-12-22):** Fase 5 (Comentarios + Federación Mastodon) completada y mergeada vía PR #84 (2026-12-18, «Fases 0–6 slice público»). Los checkboxes internos de este plan nunca se marcaron en su momento; la evidencia de cierre está en openspec/changes/archive/2026-12-18-series-episodes-refactor/tasks.md (T5.1–T5.7 todas [x]). Renombrado a plans/PLAN-028-ARCHIVED.md siguiendo AGENTS.md IX.

- **Feature:** `series-episodes-refactor` (OpenSpec)
- **PR:** #84 (base `development`)
- **Rama:** `feature/phase0-legacy-char-tests`
- **Estado:** en ejecución
- **Fecha:** 2026-12-17

## Objetivo

Cerrar la Fase 5 del refactor: comentarios con hilos en episodios e intro de serie, moderación en el panel admin, y federación con Mastodon (salida al aprobar, entrada por inbox ActivityPub), preservando el modelo series/episodes y las invariantes de rutas/SEO.

## Alcance

- T5.1 Completar `CommentRepo`: listado paginado con filtros (`episode_id`, `status`), `count_pending`, `reply`, `create_from_activitypub`; mantener `create`, `get_thread`, `set_status`, `delete`.
- T5.2 Handlers:
  - Público SSR: `POST /{series_slug}/{identifier}/comments/` (form-urlencoded) → validar episodio publicado, compilar Markdown a HTML saneado, `ip_hash = SHA256(ip + site_url)`, rate-limit 10/hora por IP → 429, estado `pending`, `303` a `#comments`.
  - Admin JSON en `/api/admin/comments`: `GET` paginado con filtros, `PUT /:id/approve`, `PUT /:id/spam`, `POST /:id/reply`, `DELETE /:id`.
- T5.3 `src/events/` con `Event::{CommentCreated, CommentApproved, CommentSpam}` y bus `tokio::sync::broadcast`; `AppState.events`; suscriptor arrancado en `create_router`.
- T5.4 `src/integrations/mastodon.rs`: `federate_comment_to_mastodon` usando la API REST de Mastodon (`POST /api/v1/statuses`) con Bearer token de settings; solo si `mastodon.enabled` y token; texto plano truncado + URL canónica del episodio. Se documenta la desviación respecto al nombre «ActivityPub Create/Note» del spec (la entrega AP real exigiría firmas HTTP y colecciones de seguidores, fuera de alcance).
- T5.5 `POST /inbox`: aceptar `Create/Note` ActivityPub, mapear `inReplyTo` a episodio por URL canónica y crear comentario `approved` con `mastodon_url` y `mastodon_account`. Sin verificación de firma HTTP en este slice (deuda registrada).
- T5.6 Tests: `tests/comment_repo.rs` ampliado y `tests/comment_handlers.rs`; salida federada contra mock `httptest`; entrada desde JSON AP local.
- T5.7 Render del hilo (solo `approved`) + formulario en `templates/episode.html` y en la landing de serie cuando `allow_comments_on_intro`.

## Decisiones técnicas

1. **Bus de eventos** con `broadcast` y suscriptor desacoplado; los handlers solo emiten, la federación no bloquea la respuesta HTTP.
2. **Mastodon vía API REST**, no entrega AP directa: encaja con los settings existentes (`instance_url`, `access_token`).
3. **Inbox sin firma HTTP** en este slice; se acepta y documenta como deuda, con validación estricta de payload y deduplicación por `mastodon_url`.
4. **IP**: `ConnectInfo<SocketAddr>` opcional + `X-Forwarded-For` si `trust_proxy`; fallback estable para tests.
5. **Sanitizado**: reutilizar `crate::markdown::render_markdown` (comrak + ammonia); nunca insertar HTML del cliente.
6. **Intro de serie**: comentarios de intro usan un episodio virtual (id 0) resuelto en repo, según spec.

## Tareas TDD

- [ ] T5.1 RED: tests de listado paginado, `count_pending`, reply y `create_from_activitypub`.
- [ ] T5.1 GREEN: completar `src/content/comment_repo.rs` y re-exports.
- [ ] T5.3 RED/GREEN: `src/events/{mod,comment}.rs`, campo en `AppState`, suscriptor.
- [ ] T5.2 RED/GREEN: handler público (form) + módulo `src/api/comments.rs` y rutas admin.
- [ ] T5.4 RED/GREEN: cliente Mastodon con mock HTTP; emisión desde approve.
- [ ] T5.5 RED/GREEN: `POST /inbox` y mapeo AP.
- [ ] T5.6 RED/GREEN: `tests/comment_handlers.rs` (6 escenarios BDD).
- [ ] T5.7: hilo + formulario en `episode.html` y landing de serie.
- [ ] Gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --no-fail-fast`.
- [ ] Auditoría `@rust-reviewer` y `@react-reviewer` si toca UI.
- [ ] `docs/comments-federation.md` y acta en `PLAN.md`.

## Invariantes

- Escrituras solo por `write_pool`; lecturas públicas por `read_pool`.
- Ningún 404 sin consultar `redirects` (Fase 4 intacta).
- Comentarios `pending`/`spam` jamás visibles en público.
- Secretos de Mastodon nunca se registran ni se devuelven.
- Cero ficheros de configuración nuevos; todo en tabla `settings`.

## Riesgos

- Duplicados de inbox → índice/consulta por `mastodon_url`.
- Rate-limit sin IP real detrás de proxy mal configurado → fallback conservador y test explícito.
- Fallo de Mastodon no debe romper la aprobación local (errores solo a log).
