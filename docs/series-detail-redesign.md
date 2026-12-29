# Detalle de serie: ruta por slug y rediseño

PR: #137 (merge `d43f075`) + #138 (merge `b5f9f3a`, etiqueta «Borrador») · Change openspec: `openspec/changes/archive/2026-12-29-series-detail-redesign` · Plan: `plans/PLAN-046-ARCHIVED.md`

Sin issue asociado (queda por asignar).

## Qué es

Rediseño de la vista de detalle de serie del admin
(`/admin/series/:id` → `/admin/series/:slug`, componente `SeriesDetail`):

1. **Ruta por slug**: el detalle se identifica por el slug mediante el
   endpoint nuevo `GET /api/admin/series/by-slug/:slug`. **Corte duro**: las
   viejas `/<id>` dejan de resolver (admin interno, única navegación interna
   actualizada).
2. **Encabezado limpio**: fuera la descripción («Serie (tipo) · estado») y los
   botones «Mostrar» / «Archivar»; se conserva el título.
3. **Slug editable** en la pestaña General; al guardarlo con cambio navega a la
   nueva slug con `replace`.
4. **Intro con pestañas**: `MarkdownEditor` pasa (global) a pestañas exclusivas
   «Editar» / «Vista previa».
5. **Episodios en tabla plana**: columnas Temporada, Número, Título, Estado,
   Fecha y Acciones (Editar / Mostrar / Publicar-Borrador); **sin drag-drop**
   y con paginación, búsqueda y filtros.
6. **SEO editable** (`seo_title` + `seo_description`).
7. **Fuera la pestaña Comentarios** (se gestionará por episodio).
8. **(#138)** el conmutador de episodios publicado usa **«Borrador»** en vez
   de «Des-Publicar» (mensaje «Episodio devuelto a borrador»).

## Ficheros implicados

Backend (`f82908d`):
- `src/api/series.rs` — handler `get_series_by_slug` (resuelve la serie por
  slug; 404 si no existe).
- `src/api.rs` — ruta `GET /series/by-slug/{slug}` (no colisiona con
  `/series/{id}` por número de segmentos).
- `tests/admin_api.rs` — `admin_api_series_get_by_slug` (200 + 404).

Frontend (`2de03fa` + `0929245`):
- `admin-ui/src/api/series.ts`, `hooks/useSeries.ts` — `getSeriesBySlug` /
  `useSeriesDetail(slug)` (queryKey `['series','by-slug',slug]`).
- `admin-ui/src/router.tsx` — ruta `series/:slug`.
- `admin-ui/src/pages/SeriesDetail.tsx` — rediseño completo (encabezado, slug
  editable, Intro con pestañas, tabla plana de episodios, SEO editable, fuera
  Comentarios; conmutador «Borrador»).
- `admin-ui/src/components/MarkdownEditor.tsx` — pestañas exclusivas
  «Editar» / «Vista previa» (global).
- `admin-ui/src/pages/SeriesList.tsx` — «Editar» navega por slug.

Tests:
- `tests/admin_api.rs`, `SeriesDetail.test.tsx`, `MarkdownEditor.test.tsx`,
  `SeriesList.test.tsx`.

## Cómo funciona

- **Resolución por slug**: `series.slug` es globalmente `UNIQUE`, así que
  `GET /api/admin/series/by-slug/:slug` es inequívoco. El detalle carga la
  serie por slug; **las mutaciones (PUT/DELETE) siguen usando el `id`
  numérico** que trae la serie resuelta.
- **Edición de slug**: al guardar la General con slug nuevo, `SeriesDetail`
  navega con `replace` a `/admin/series/<nuevo-slug>` (sin duplicar historial).
- **MarkdownEditor global**: las pestañas «Editar» / «Vista previa» son
  exclusivas y se heredan en todos sus usos (PageEditor, EpisodeEditor,
  formulario de episodio e Intro de serie).
- **Tabla plana de episodios**: ya no se agrupa por temporada; lista única con
  paginación (`?page=`), búsqueda por título (`q=`) y filtros de temporada /
  estado. Acciones por fila según estado: borrador → «Publicar»; publicado →
  «Mostrar» + «Borrador».
- **«Borrador» (Des-Publicar)**: `PUT /api/admin/episodes/:id` con payload
  **completo** + `status:"draft"`. El backend no preserva campos omitidos, por
  lo que el conmutador reenvía el episodio entero (listado → PUT).

## Decisiones

- **Corte duro** de la ruta por `id` (sin redirecciones): admin interno, el
  coste de mantener ambas rutas superaba el beneficio.
- **Encabezado solo con el título**: archivar la serie se hace desde el campo
  «Estado» de la pestaña General, no desde un botón.
- **`MarkdownEditor` global** con pestañas en lugar de por-uso: consistencia
  visual y menos código; obligó a actualizar `MarkdownEditor.test.tsx`.
- **Acciones de episodio** Editar / Mostrar / Publicar-Borrador, **sin
  Archivar** en la fila (el archivado de serie vive en General).
- **«Borrador» en vez de «Des-Publicar»** (#138): cambio solo de UI (botón,
  aria-label y mensaje); el scenario canónico de backend «Despublicar episodio»
  no se toca.
- **Tabla plana sin drag-drop**: se retira la reordenación por arrastre en el
  detalle (queda la paginación + filtros).

## Follow-ups

- Issue asociado (queda por asignar).
- Comentarios por episodio (pestaña Comentarios del editor de episodio —
  ver change `episode-editor-redesign`, PR #139).