# Tasks: Admin — retirar vista legacy Posts y arreglar vista Series (#117)

## Fase 0 — Caracterización (si hace falta)

- [ ] Verificar que `cargo test` y `npx vitest run` pasan en verde antes de
      tocar nada (baseline). Anotar fallos preexistentes (2 en
      `SettingsForm.test.tsx` conocidos).

## Fase 1 — RED (tests fallidos)

### Backend

- [ ] `tests/series_repo.rs`: test `list_with_pagination` — crear N series,
      llamar `list(..., limit, offset)` y comprobar que devuelve solo el
      subconjunto pedido y un `total` real.
- [ ] `tests/admin_api.rs`: extender `admin_api_series_list` — crear >10
      series, pedir `?limit=10&offset=0`, assert `items.len()==10` y
      `total==N`; añadir caso con filtro `type=podcast` y `total` correcto;
      añadir caso `status=published`.

### Frontend

- [ ] `SeriesList.test.tsx`: test "filtro de tipo solo muestra post/podcast/show"
      (assert que no existen opciones Lección/Newsletter).
- [ ] `SeriesList.test.tsx`: test "filtro de estado envía status=published al
      backend" (mock fetch captura query string).
- [ ] `SeriesList.test.tsx`: test "fila sin link; Editar navega a /admin/series/:id;
      Mostrar abre /<slug>/; Borrar con Popconfirm".
- [ ] `SeriesDetail.test.tsx`: test "existe acción Mostrar con enlace a /<slug>/"
      y "existe acción Borrar con Popconfirm que llama DELETE y navega a lista".
- [ ] `App.router.test.tsx`: actualizar test de navegación — ya no espera vista
      Posts; assert que `/admin/posts` redirige a `/admin` (o que el ítem de
      menú no existe).
- [ ] Ejecutar `npx vitest run` → los nuevos tests FALLAN (RED).
- [ ] Ejecutar `cargo test series` → los nuevos tests FALLAN (RED).

## Fase 2 — GREEN (implementación mínima)

### Backend

- [ ] `src/content/series_repo.rs`: modificar `list` para aceptar `limit`/
      `offset` y aplicar `LIMIT ? OFFSET ?` en SQL; añadir `count_series` con
      los mismos filtros; devolver `(Vec<Series>, i64)`.
- [ ] `src/api/series.rs::list_series`: usar el nuevo `list` con paginación y
      `total` real de `count_series`.
- [ ] `cargo test series` → GREEN.
- [ ] `cargo test` suite completa → sin regresiones.

### Frontend — tipos y helpers

- [ ] `admin-ui/src/types/content.ts`: `SeriesType = 'post'|'podcast'|'show'`;
      `SeriesStatus = 'draft'|'published'|'archived'`.
- [ ] Crear helper compartido `admin-ui/src/utils/series-labels.ts` (o ampliar
      `episode-helpers.ts`) con `TYPE_LABELS` y `STATUS_LABELS` únicos.
- [ ] `rg "'lesson'|'newsletter'" admin-ui/src` → corregir todos los usos rotos
      por tsc.

### Frontend — SeriesList

- [ ] `SeriesList.tsx`: `TYPE_FILTER_OPTIONS` y `STATUS_FILTER_OPTIONS` usan
      los nuevos tipos/estados (importar del helper compartido).
- [ ] `SeriesList.tsx`: quitar link del título de fila; botón Editar →
      `navigate(/admin/series/${id})`; añadir botón Mostrar (`href=/${slug}/`,
      `target=_blank`, solo si `published`); mantener Borrar con Popconfirm.
- [ ] `SeriesList.tsx`: paginación ya usa `limit`/`offset`/`total` del backend
      (verificar que el hook `useSeries` pasa bien los params).

### Frontend — SeriesDetail

- [ ] `SeriesDetail.tsx`: añadir en PageHeader acciones **Mostrar** (enlace
      `/<slug>/` target=_blank) y **Borrar** (Popconfirm + `useDeleteSeries` +
      `navigate('/admin/series')`).

### Frontend — EpisodesList / EpisodeEditor

- [ ] `EpisodesList.tsx` y `EpisodeEditor.tsx`: importar `TYPE_LABELS` del
      helper compartido; quitar las copias locales con lesson/newsletter.

### Frontend — retiro vista Posts

- [ ] Borrar `admin-ui/src/pages/Posts.tsx` y `Posts.test.tsx`.
- [ ] `router.tsx`: quitar lazy import y ruta `posts` (legacy). Verificar si
      `posts/new` y `posts/:id` siguen referencia'dos; si no, retirar también.
- [ ] `AdminLayout.tsx`: quitar entrada "Posts" de `NAV_ITEMS`.
- [ ] `App.router.test.tsx`: actualizar/eliminar test de navegación a Posts.
- [ ] `AdminLayout.test.tsx`: actualizar si referencia la ruta posts.
- [ ] `npx tsc --noEmit` → sin errores.
- [ ] `npx vitest run` → GREEN (salvo 2 fallos preexistentes en
      `SettingsForm.test.tsx`).

## Fase 3 — REFACTOR

- [ ] `cargo clippy --all-targets -- -D warnings` → 0 errores.
- [ ] `cargo fmt --check` → OK.
- [ ] `npx eslint .` (admin-ui) → sin errores nuevos.
- [ ] Revisar duplicaciones restantes de labels de tipo/estado.
- [ ] `cargo test` + `npx vitest run` → todo verde.

## Fase 4 — CONSOLIDATE & ARCHIVE

- [ ] Marcar tasks completadas.
- [ ] `openspec archive admin-series-posts-fix`.
- [ ] Renombrar `plans/PLAN-042.md` → `plans/PLAN-042-ARCHIVED.md`.
- [ ] Crear `docs/admin-series-posts-fix.md` (qué es, ficheros, decisiones,
      follow-ups).
- [ ] PR a `development` vía `gh` con `Closes #117`.
- [ ] Commits gitmoji: `✨ feat(admin)`, `🐛 fix(admin)`, `🔧 chore`, `✅ test`.