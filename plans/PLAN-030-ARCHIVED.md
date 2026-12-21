# PLAN-030 — Admin API + admin-ui para Series/Episodios (Issue #86)

**Repo:** skribo · **Rama:** feature/admin-api-ui-series-episodes (base: development, PR a development)
**Change OpenSpec:** admin-api-ui-series-episodes (válido, 46 tareas) · **Specs:** specs/admin_api/spec.md, specs/admin_ui/spec.md
**Issue:** #86 · **Fecha:** 2026-12-18
**Predecesor:** PR #84 (slice público, fases 0–6, merge commit 476da37)

## Objetivo

Completar el refactor WordPress → Series/Episodios por el lado admin: API CRUD/reorder/publish sobre el modelo nuevo (Series, Episodes, Pages, Comments, Redirects y Settings), UI del panel en React 19 + Ant Design v6 y verificación final del refactor completo. El slice público ya está mergeado; este plan cubre exclusivamente las tareas T7–T9 del change `admin-api-ui-series-episodes`.

## No-objetivos

- Nuevas funcionalidades públicas (ya cubiertas por el change archivado `series-episodes-refactor`).
- Verificación de firma HTTP en el inbox ActivityPub, federación ActivityPub directa (la REST de Mastodon es la decisión adoptada) y CI: deuda registrada, fuera de alcance.
- Retirar tablas legacy (`posts`, `podcast_episodes`, `software_profiles`): deuda futura, fuera de alcance.

## Decisiones técnicas

1. **Rama y flujo.** `feature/admin-api-ui-series-episodes` desde `development`; commits conventional + gitmoji; PR a `development` con merge commit (convención del repo, ver PRs #83/#84).
2. **Admin API (T7).** Seguir el patrón existente de `src/api.rs` (`admin_routes`) y de los módulos en `src/api/` (posts.rs, comments.rs, redirects.rs, templates.rs): `AppResult` + `Json<ApiResponse>`, auth vía cookie firmada `skribo_session`, toda mutación por `write_pool`, lecturas por `read_pool`. Reorder mediante `sort_order`/orden; publish mediante `status`.
3. **Settings y secretos.** Endpoints Settings GET/PUT con allowlist; secretos (`is_secret`) responden `{"has_value":true,"masked":"•••"}` y conservan el valor previo si el formulario se guarda sin tocar el campo enmascarado; nunca en logs.
4. **Slugs reservados (deuda del Issue #86).** La validación de slug de serie debe rechazar los sombreados por handlers/rutas públicas: `contacto`, `search`, `admin`, `sitemap*`, `feed*`, `health`, `inbox`, `mcp` y ficheros con extensión. Cubierto como escenario en `tests/admin_api.rs` (T7.1).
5. **admin-ui (T8).** React 19 + Ant Design v6; React Query para cliente API y hooks; React Router v6 con layout responsive: Drawer en < 768px, Sider en ≥ 768px (convención Mobile-First del repo). El build de admin-ui debe ejecutarse ANTES del embed Rust (rust-embed): orden de release admin-ui → `cargo build --release`.
6. **Tests.** Backend: `tests/admin_api.rs` (auth, validación, CRUD, reorder, publish, secretos enmascarados, slug reservado). Frontend: vitest + @testing-library/react para los componentes clave (render, interacciones, validación), ejecución single-pass (`npm test`).
7. **Delegación.** T7 → @backend-dev; T8 → @frontend-dev; auditoría @rust-reviewer y @react-reviewer; verificación de tareas contra este plan con qa-plan-verifier. La dirección no escribe ficheros de código.

## Tareas (SDD+TDD)

- [x] 0. Baseline: `git checkout development && git pull`; `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --no-fail-fast` en verde (esperado 766/0).
- [x] 1. Crear rama `feature/admin-api-ui-series-episodes` desde `development` y push.
- [x] 2. Presentar al usuario las specs `admin_api` + `admin_ui` y obtener aprobación explícita antes de escribir código/tests (OpenSpec fase 1).
- [x] 3. RED: `tests/admin_api.rs` con escenarios de T7 (auth, CRUD de Series/Episodes/Pages/Comments/Redirects/Settings, reorder, publish, secretos enmascarados, slug reservado `contacto`) → deben fallar.
- [x] 4. GREEN T7.1–T7.6: endpoints de Series (CRUD + reorder), Episodes (CRUD + publish + reorder), Pages (CRUD), Comments (list, approve, spam, reply, delete), Redirects (CRUD con pattern) y Settings (GET/PUT, secretos enmascarados).
- [x] 5. GREEN T7.7–T7.8: suite completa en verde (`cargo test`), clippy `-D warnings` y fmt.
- [x] 6. Auditoría @rust-reviewer (correctitud, seguridad: secretos, auth, write_pool) → correcciones → re-ejecutar tests.
- [x] 7. T8.1–T8.3: cliente API + hooks React Query + rutas con Drawer/Sider responsive (@frontend-dev).
- [ ] 8. T8.4–T8.18: páginas y componentes (SeriesList, SeriesDetail, EpisodesList, EpisodeEditor, PagesList, PageEditor, CommentsDashboard, RedirectsList, SettingsForm, SeriesTypeSelector, EpisodeMetaForm, MarkdownEditor, SeasonEpisodeTable, CommentThread, RedirectPatternBuilder).
- [ ] 9. T8.19–T8.20: vitest de componentes clave; `npx tsc --noEmit` + `npm test` + `npm run build` en verde.
- [ ] 10. Auditoría @react-reviewer (hooks, a11y, tipos, perf) → correcciones.
- [ ] 11. T9.1–T9.4: `cargo clippy -- -D warnings`, `cargo fmt --check`, `cargo test` (100%), `cargo build --release` (admin-ui antes del embed) → binario funciona.
- [ ] 12. T9.5 E2E manual en preview local (puerto 8090, BD dev sembrada): `/admin` SPA carga y CRUD funciona, comentar → aprobar → federar (si está configurado), patrones de redirect, `/search/` FTS.
- [ ] 13. T9.6 docs: `docs/series-episodes-model.md`, `docs/comments-federation.md`, `docs/contact-page.md`, `docs/adr/001-series-episodes-model.md` + `docs/admin-api-ui.md` (esta feature) + acta de ejecución en el PLAN.md raíz.
- [ ] 14. PR a `development` (merge commit) y merge; `openspec archive admin-api-ui-series-episodes`.
- [ ] 15. Cierre: marcar tareas del change, renombrar a `plans/PLAN-030-ARCHIVED.md`, cerrar Issue #86 y actualizar HANDOFF.md.

## Criterios de aceptación (gate final)

- `cargo fmt --check` OK; `cargo clippy --all-targets -- -D warnings` limpio; `cargo test --no-fail-fast` con 0 fallos, incluidos los nuevos escenarios de admin_api.
- `npx tsc --noEmit` OK; vitest en verde; `npm run build` OK; binario release con admin-ui embebido sirve `/admin` correctamente.
- Secretos nunca en claro en respuestas ni logs; escrituras solo por write_pool; cero env/flags/ficheros de configuración nuevos.
- E2E manual (checklist T9.5) superado; docs actualizados; plan archivado.

## Acta de cierre (2026-12-21)
- **Entregado**: T7 Admin API completa (Series/Episodes/Pages/Comments/Redirects/Settings, secretos enmascarados, CRUD episodios PUT/DELETE) + T8 panel admin React 19/AntD v6 completo (infra API+hooks+router, 15 componentes/páginas, responsive Drawer/Sider, ~60 tests nuevos) + T9 verificación (suite Rust 797/0, clippy/fmt limpios; panel: tsc -b 0 errores, build OK, vitest 362 tests con únicos fallos preexistentes/flaky que pasan en aislado).
- **Commits clave**: 834158b, f5e6e07 (T7 API), e4fb028 (PUT/DELETE episodios), 58d7f37, d4805f4, 7d2789d, f35e740, 5ae04f6 (T8 infra+componentes+páginas), 527dc95, ea8e4f1 (EpisodeEditor), b31171e (Pages), 50743f8 (Comments), f8aad92 (Redirects), 744b74d (Settings), 206602c (responsive), 500a695, 5bf660c (T8.19/T8.20 tests+PostEditor), b7d74e3 (bloqueantes auditoría).
- **Auditoría**: @react-reviewer marcó 2 bloqueantes (params comments API limit/offset vs page/per_page; stale closure en EpisodeEditor.handlePublish) — corregidos en b7d74e3 y reverificados: APTO PARA PR.
- **Lección de proceso**: `npx tsc --noEmit` no verifica nada en admin-ui (tsconfig raíz = solution file con files: []); el chequeo real es `npx tsc -b` / `npm run build`.
- **Deudas documentadas**: en `docs/admin-api-ui.md` sección 7 (PUT episodio conserva published_at/series_id; sin endpoint despublicar; RedirectEntry sin hits; paginación redirects en memoria; flakiness Media/Posts/Redirects en paralelo; chunk >500 kB; deudas fuera de alcance ActivityPub/Mastodon AP/rate-limit/legacy/CI/token {year}).
- **Estado**: Issue #86, change OpenSpec `admin-api-ui-series-episodes` (archivar tras merge), plan renombrar a PLAN-030-ARCHIVED tras cierre.