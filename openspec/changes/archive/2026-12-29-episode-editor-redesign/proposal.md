# episode-editor-redesign

## Why

El editor de episodio vive en `/admin/episodes/:id` (numérico), lejos de la jerarquía
serie→episodio que usa el resto del panel, y su pestaña «Contenido» mezcla título, slug,
extracto y plantilla con el Markdown. Los episodios no tienen acceso rápido a
anterior/siguiente ni a sus comentarios dentro del editor. El usuario pidió alinear la
edición con la URL canónica por slugs y enriquecer la cabecera.

## What Changes

- **URL**: el editor pasa a `/admin/series/:slug-serie/:slug-episodio`. Corte duro: la
  ruta `/admin/episodes/:id` desaparece; los enlaces de edición (pestaña Episodios del
  detalle de serie y listado global de episodios) apuntan a la nueva ruta.
- **Backend**: endpoint nuevo `GET /api/admin/episodes/by-slug/:series_slug/:episode_slug`
  → `{episode, prev, next}` (vecinos por orden temporada→número, sin-envolver). Reutiliza
  `series_repo::get_by_slug` + `episode_repo::get_by_slug`; añade consulta de vecinos.
- **Cabecera**: breadcrumb `Título serie > Título episodio` (la serie enlaza a
  `/admin/series/:slug`) + enlaces Anterior/Siguiente. Se conservan las acciones
  (Eliminar, Publicar/Borrador, Guardar cambios).
- **Pestañas**: **General** (Título, Slug, Extracto, Plantilla) · **Contenido** (solo
  MarkdownEditor) · **Metadatos** (serie, temporada, número, meta) · **SEO** ·
  **Publicación** (estado, fechas) · **Comentarios** (CommentThread con moderación).
- **Extracto por defecto**: si `excerpt` viene vacío, el campo se prellena con el primer
  párrafo de `content_md` en texto plano (editable; se persiste al guardar).
- **Renombre**: el botón de des-publicar en el editor pasa de «Despublicar» a «Borrador»
  (mensaje «Episodio devuelto a borrador»), alineado con #138.

## Impact

- Affected specs: `admin_api` (MODIFIED «Gestión de Episodios»: endpoint por slug +
  vecinos), `admin_ui` (ADDED «Editor de Episodios»).
- Affected code: `src/api/episodes.rs`, `src/api.rs`, `src/content/episode_repo.rs`,
  `tests/admin_api.rs`; `admin-ui/src/router.tsx`, `pages/EpisodeEditor.tsx` (+test),
  `pages/SeriesDetail.tsx` (+test), `pages/EpisodesList.tsx` (+test),
  `api/episodes.ts`, `hooks/useEpisodes.ts`, `types/content.ts`,
  `pages/episode-helpers.ts` (+test).
- Sin cambios de esquema (BBDD). El listado de episodios del admin no trae `series_slug`;
  los enlaces de edición se resuelven con el slug de la serie ya disponible en cada vista
  (serie seleccionada en EpisodesList, `series.slug` en SeriesDetail).