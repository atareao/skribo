# PLAN-042 — Admin: retirar vista legacy Posts y arreglar vista Series

**Issue:** #117 — https://github.com/atareao/skribo/issues/117
**Change openspec:** `openspec/changes/admin-series-posts-fix/`
**Rama:** `feature/admin-series-posts-fix`
**Base:** `development`

## Resumen

Cerrar la deuda operativa de la vista Series del panel admin y retirar la vista
legacy Posts (sin sentido en Model B). Seis frentes:

1. Retirar vista legacy Posts (componente, ruta, menú, tests).
2. Paginación real de Series en backend (`LIMIT`/`OFFSET` en SQL + `total` real).
3. Tipos válidos en selectores: solo `post`, `podcast`, `show` (quitar
   `lesson`/`newsletter` del frontend y alinear `SeriesType`).
4. Selector de estado arreglado: alinear `SeriesStatus` frontend con backend
   (`draft`/`published`/`archived`).
5. Acciones en lista Series: sin link de fila; Editar → `/admin/series/:id`;
   Mostrar → `/<slug>/`; Borrar con Popconfirm.
6. Acciones en detalle Series: Mostrar + Borrar (edición ya funciona).

## Tareas

Ver `openspec/changes/admin-series-posts-fix/tasks.md` (checklist TDD completo).

## Criterios de aceptación

- [ ] La vista legacy Posts no es accesible desde el panel ni queda ruta muerta.
- [ ] La paginación de Series la resuelve el backend y funciona (cambio de
      página real, total correcto).
- [ ] Solo se ofrecen los tipos Post, Podcast y Show (sin lesson/newsletter).
- [ ] El selector de estado de Series funciona.
- [ ] En la lista: sin link; Editar → edición completa; Mostrar → URL pública.
- [ ] En `/admin/series/:id`: Editar funciona, y existen Borrar y Mostrar.
- [ ] `cargo clippy --all-targets -- -D warnings` limpio.
- [ ] `cargo fmt --check` OK.
- [ ] `cargo test` verde.
- [ ] `npx tsc --noEmit` + `npx vitest run` verdes (salvo 2 fallos
      preexistentes en `SettingsForm.test.tsx`).

## Ficheros implicados (estimación)

**Backend:**
- `src/content/series_repo.rs` (list + count_series)
- `src/api/series.rs` (list_series con total real)
- `tests/series_repo.rs`, `tests/admin_api.rs`

**Frontend:**
- `admin-ui/src/types/content.ts` (SeriesType, SeriesStatus)
- `admin-ui/src/utils/series-labels.ts` (nuevo helper compartido)
- `admin-ui/src/pages/SeriesList.tsx` (filtros, acciones, paginación)
- `admin-ui/src/pages/SeriesDetail.tsx` (acciones Mostrar/Borrar)
- `admin-ui/src/pages/EpisodesList.tsx`, `EpisodeEditor.tsx` (labels)
- `admin-ui/src/pages/Posts.tsx` + `Posts.test.tsx` (borrar)
- `admin-ui/src/router.tsx`, `components/AdminLayout.tsx` (retirar Posts)
- `admin-ui/src/App.router.test.tsx`, `AdminLayout.test.tsx` (actualizar)

**Specs/docs:**
- `openspec/changes/admin-series-posts-fix/` (proposal, specs, tasks)
- `docs/admin-series-posts-fix.md` (al cerrar)

## Riesgos

- `SeriesType` se reduce a 3 valores: revisar todos los usos de `lesson`/
  `newsletter` en frontend (rg) para no romper tsc.
- `admin-posts` spec queda huérfano → delta REMOVED en el change.
- Tests de router/menú que referencian Posts → actualizar.
- La ambigüedad delete suave vs hard de `admin_api` spec se deja como está
  (hard DELETE); issue aparte si se quiere soft delete.

## Notas

- Siguiente tras este: #120 (episodios de serie paginados en backend con
  filtros y orden). Probablemente conviene planificarla junto con esta por
  tocar la misma vista admin.