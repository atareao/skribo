# PLAN-046 — Detalle de serie: ruta por slug + rediseño

Change openspec: `series-detail-redesign` · Rama: `feature/series-detail-redesign` · Issue: por asignar

## Resumen

Rediseño de la vista de detalle de serie del admin
(`/admin/series/:id` → `/admin/series/:slug`, `SeriesDetail`):

1. **Ruta por slug**: el detalle se identifica por el slug (endpoint nuevo
   `GET /api/admin/series/by-slug/:slug`); corte duro (las viejas `/<id>` →
   «serie no encontrada»).
2. **Encabezado limpio**: fuera la descripción («Serie (tipo) · estado») y los
   botones «Mostrar» / «Archivar»; se conserva el título.
3. **Slug editable** en la pestaña General; al cambiarlo se navega a la nueva
   slug (`replace`).
4. **Intro con pestañas**: `MarkdownEditor` pasa (global) a pestañas exclusivas
   «Editar» / «Vista previa».
5. **Episodios en tabla plana**: columnas Temporada, Número, Título, Estado,
   Fecha y Acciones (Editar / Mostrar / Publicar-Des-Publicar); sin drag-drop.
6. **SEO editable** (`seo_title` + `seo_description`).
7. **Fuera la pestaña Comentarios** (se gestionará por episodio, en el futuro).

## Decisiones de diseño (confirmadas por el usuario)

- Ruta por slug con **corte duro**; las mutaciones siguen usando el `id`
  numérico. `series.slug` es globalmente `UNIQUE` (búsqueda inequívoca).
- Encabezado: solo `<PageHeader title>`; archivar la serie se hace desde el
  campo «Estado» de General.
- `MarkdownEditor`: pestañas **globales** (afecta a PageEditor, EpisodeEditor
  y al formulario de episodio).
- Acciones de episodio: Editar, Mostrar y Publicar/Des-Publicar (Des-Publicar →
  `draft`). «Archivar» desaparece de la fila.
- Tabla plana **sin drag-drop**; `EpisodesList` / `SeasonEpisodeTable` no
  cambian.

## Criterios de aceptación

- [ ] `GET /api/admin/series/by-slug/:slug` devuelve la serie completa (200);
      slug inexistente → 404.
- [ ] `/admin/series/:slug` carga la serie por slug; «Editar» en SeriesList
      navega por slug.
- [ ] `SeriesDetail`: encabezado solo con el título (sin descripción ni
      botones); slug editable en General (navega con `replace` al cambiar);
      Intro con pestañas exclusivas; tabla plana de episodios con las columnas
      y acciones pedidas; SEO editable; sin pestaña Comentarios.
- [ ] `MarkdownEditor` muestra «Editar» / «Vista previa» como pestañas
      exclusivas en todos sus usos.
- [ ] Gates completos en verde (clippy/fmt/`cargo test`, `tsc -b`/eslint/
      `vitest`/`npm run build`).

## Ficheros implicados

- Backend: `src/api/series.rs` (`get_series_by_slug`), `src/api.rs` (ruta
  `GET /series/by-slug/{slug}`).
- Frontend: `admin-ui/src/router.tsx`, `admin-ui/src/api/series.ts`,
  `admin-ui/src/hooks/useSeries.ts`, `admin-ui/src/pages/SeriesDetail.tsx`,
  `admin-ui/src/components/MarkdownEditor.tsx`,
  `admin-ui/src/pages/SeriesList.tsx`.
- Tests: `tests/admin_api.rs`, `admin-ui/src/pages/SeriesDetail.test.tsx`,
  `admin-ui/src/components/MarkdownEditor.test.tsx`,
  `admin-ui/src/pages/SeriesList.test.tsx`.

## Riesgos

- Corte duro: los bookmarks viejos a `/admin/series/<id>` dejan de resolver
  (aceptado; admin interno, única nav interna actualizada).
- `MarkdownEditor` global: toca PageEditor / EpisodeEditor / form. episodio →
  actualizar `MarkdownEditor.test.tsx` para no romper regresiones.
- `SeriesDetail.test.tsx` prueba el comportamiento viejo (ruta por id, pestaña
  Comentarios, SEO solo lectura) → rehacer completo en RED.
- La transición published→draft ya la soporta `update_episode`; verificar con
  test (borde: `archived` solo puede volver a `draft`).
- La acción «Mostrar» de episodio necesita la URL pública
  `/<series-slug>/<episode-slug|number>/` (convención `episode_public_n`); el
  frontend la compone desde `series.slug` + `episode.slug ?? number`.