# Tasks: series-detail-redesign (PLAN-046)

## Phase 0 — Baseline

- [ ] `cargo test series` → verde previo registrado.
- [ ] `npx vitest run src/pages/SeriesDetail.test.tsx src/components/MarkdownEditor.test.tsx src/pages/SeriesList.test.tsx` → verde previo (los fallos conocidos de `SettingsForm.test.tsx` son ajenos).

## Phase 1 — RED (backend)

- [ ] `tests/admin_api.rs`: `GET /api/admin/series/by-slug/:slug` devuelve la
      serie con todos sus campos (200). FALLA: la ruta no existe (404).
- [ ] `tests/admin_api.rs`: `GET /api/admin/series/by-slug/:slug` con un slug
      inexistente → 404.
- [ ] Ejecutar → FALLAN (RED).

## Phase 2 — GREEN (backend)

- [ ] `src/api/series.rs`: handler `get_series_by_slug` (`Path(slug)` →
      `series_repo::get_by_slug`).
- [ ] `src/api.rs`: ruta `GET /series/by-slug/{slug}` en el scope admin.
- [ ] `cargo test series` → verde.

## Phase 3 — RED (frontend)

- [ ] `SeriesDetail.test.tsx`: rehacer — ruta `/admin/series/:slug`, encabezado
      solo con el título (sin descripción ni botones Mostrar/Archivar), slug
      editable en General, tabla plana de episodios (columnas Temporada/Número/
      Título/Estado/Fecha/Acciones + acciones Editar/Mostrar/Publicar-
      Des-Publicar), SEO editable, sin pestaña Comentarios. FALLA.
- [ ] `MarkdownEditor.test.tsx`: edición y previsualización en pestañas
      exclusivas. FALLA.
- [ ] `SeriesList.test.tsx`: el botón Editar navega a `/admin/series/<slug>`.
      FALLA.

## Phase 4 — GREEN (frontend)

- [ ] `router.tsx`: `series/:id` → `series/:slug`.
- [ ] `api/series.ts` + `hooks/useSeries.ts`: `getSeriesBySlug` /
      `useSeriesDetail(slug)` (queryKey propio).
- [ ] `SeriesDetail.tsx`: rediseño completo (header solo título; slug editable
      con `navigate(replace)`; Intro con pestañas vía MarkdownEditor; tabla
      plana de episodios con Editar/Mostrar/Publicar-DesPublicar y sin DnD; SEO
      editable; fuera Comentarios + código muerto).
- [ ] `MarkdownEditor.tsx`: pestañas «Editar» / «Vista previa».
- [ ] `SeriesList.tsx`: botón Editar navega por slug.
- [ ] `npx vitest run` (ficheros afectados) → verde.

## Phase 5 — Verificación + REFACTOR

- [ ] `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check`.
- [ ] `cargo test` (suite completa Rust).
- [ ] Borrar `admin-ui/node_modules/.tmp/*.tsbuildinfo`; `tsc -b`;
      `npx eslint src/`; `npx vitest run`; `npm run build`.
- [ ] `openspec validate series-detail-redesign`.
- [ ] Commit gitmoji en rama `feature/series-detail-redesign`; PR a
      `development`.