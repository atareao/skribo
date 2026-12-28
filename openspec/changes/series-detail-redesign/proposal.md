# Proposal: series-detail-redesign

Issue: por asignar · Plan: `plans/PLAN-046.md`

## Goal

Rediseñar la vista de detalle de serie del admin
(`/admin/series/:id` → `/admin/series/:slug`, componente `SeriesDetail`) con
los cambios pedidos:

1. **Ruta por slug**: el detalle se identifica por el slug de la serie, no por
   su id numérico.
2. **Encabezado limpio**: quitar la línea descriptiva («Serie (tipo) · estado»)
   y los botones **Mostrar** / **Archivar**; se conserva el título de la serie.
3. **Slug editable**: la pestaña General permite editar el slug; al cambiarlo,
   la URL pasa a la nueva slug.
4. **Intro con pestañas**: edición y previsualización en pestañas exclusivas
   (o se ve la edición o se ve la previsualización). El cambio es **global** al
   componente `MarkdownEditor` (afecta también a PageEditor, EpisodeEditor y al
   formulario de creación de episodio).
5. **Episodios en tabla plana**: sin agrupación por temporadas; columnas
   **Temporada, Número, Título, Estado, Fecha y Acciones**. Acciones:
   **Editar**, **Mostrar** (URL pública) y conmutador **Publicar/Des-Publicar**
   (Des-Publicar devuelve a borrador). Sin drag-drop.
6. **SEO editable**: la pestaña SEO permite editar `seo_title` y
   `seo_description` (hoy son solo lectura / auto-generada).
7. **Sin pestaña Comentarios**: se elimina; los comentarios se mostrarán en los
   episodios (feature futura).

## Decisiones de diseño (confirmadas por el usuario)

- **Ruta por slug con corte duro**: `router.tsx` pasa de `series/:id` a
  `series/:slug`. El SPA obtiene la serie con un endpoint nuevo
  `GET /api/admin/series/by-slug/:slug` (usa `series_repo::get_by_slug`, que ya
  existe). Las mutaciones (PUT/DELETE) siguen usando el `id` numérico que trae
  la serie. Las viejas `/admin/series/<id>` dejan de resolver (→ «serie no
  encontrada»); **no** hay fallback por id. `series.slug` es globalmente
  `UNIQUE`, así que la ruta es inequívoca.
- **Encabezado**: se conserva `<PageHeader title={series.title} />`; se retiran
  `description` y `extra` (botones Mostrar/Archivar). Archivar la serie se hace
  desde el campo **Estado** de la pestaña General (`status='archived'`).
- **MarkdownEditor global**: la edición/preview pasa a pestañas dentro del
  propio componente (todos sus usos), no solo en la pestaña Intro.
- **Acciones de episodio**: Editar, Mostrar y Publicar/Des-Publicar.
  «Publicar» usa `POST /api/admin/episodes/:id/publish` (existente);
  «Des-Publicar» devuelve a `draft` vía `PUT /api/admin/episodes/:id` con
  `status:"draft"` (la transición published→draft ya está soportada por
  `update_episode`). **Archivar desaparece** de la fila de episodios.
- **Tabla plana de episodios**: se retira el reordenamiento drag-drop de esta
  vista (incompatible con lista plana + paginada). `EpisodesList` y
  `SeasonEpisodeTable` **no** cambian (siguen con su tabla agrupada + DnD).
- **SEO editable**: `seo_title` + `seo_description` como formulario editable con
  su propio «Guardar» (el backend ya los acepta en `PUT`). Se retira el Alert de
  «solo lectura / auto-generada».

## Scope

### Backend

- `src/api/series.rs`: nuevo handler `get_series_by_slug`
  (`Path(slug)` → `series_repo::get_by_slug`).
- `src/api.rs`: ruta `GET /series/by-slug/{slug}` dentro del scope `/api/admin`
  (segmento estático `by-slug`, sin conflicto con `/series/{id}`).
- Sin cambios en episodios: Publicar usa el endpoint publish existente y
  Des-Publicar usa `PUT /api/admin/episodes/:id`.

### Frontend (admin-ui)

- `src/router.tsx`: `series/:id` → `series/:slug`.
- `src/api/series.ts`: `getSeriesBySlug(slug)` →
  `GET /api/admin/series/by-slug/:slug`.
- `src/hooks/useSeries.ts`: `useSeriesDetail(slug)` obtiene por slug (queryKey
  propio, p. ej. `['series', 'by-slug', slug]`, para no chocar con el de id).
- `src/pages/SeriesDetail.tsx`:
  - `useParams<{ slug }>()`; carga la serie por slug.
  - `PageHeader` solo con `title`; fuera `description` y `extra`.
  - General: campo **Slug** editable; al guardar con un slug distinto,
    `navigate('/admin/series/<nuevo>', { replace: true })`.
  - Intro: hereda las pestañas de `MarkdownEditor` (editar/preview).
  - Episodios: tabla **plana** (Temporada, Número, Título, Estado, Fecha,
    Acciones) con Editar / Mostrar / Publicar-DesPublicar; fuera
    `SeasonEpisodeTable` + drag-drop; se mantienen filtros, orden y paginación.
  - SEO: `seo_title` + `seo_description` editables + botón «Guardar».
  - Fuera la pestaña **Comentarios** + todo su código muerto (hooks de
    comentarios, `CommentThread`, `handleCommentAction`,
    `selectedCommentEpisodeId`).
- `src/components/MarkdownEditor.tsx`: edición/preview en pestañas
  («Editar» / «Vista previa») en lugar de apiladas.
- `src/pages/SeriesList.tsx`: el botón **Editar** navega a
  `/admin/series/<slug>` (antes `<id>`).

### Tests

- Backend (`tests/admin_api.rs`): `GET /api/admin/series/by-slug/:slug`
  devuelve la serie (200, campos completos) y 404 si el slug no existe.
- Frontend (vitest + testing-library):
  - `SeriesDetail.test.tsx`: rehacer (ruta por slug, header solo título, slug
    editable, intro con pestañas, tabla plana de episodios con las acciones, SEO
    editable, sin pestaña Comentarios).
  - `MarkdownEditor.test.tsx`: edición/preview en pestañas exclusivas.
  - `SeriesList.test.tsx`: el botón Editar navega por slug.

## Fuera de alcance

- Comentarios en episodios (aquí solo se retira la pestaña del detalle de
  serie; su gestión en episodios es otra feature).
- `EpisodesList` / `SeasonEpisodeTable` (siguen igual: tabla agrupada + DnD).
- Servicio systemd/quadlet para producción (tema aparte).