# Tasks — episode-editor-redesign

## 1. Backend (RED → GREEN)

- [x] 1.1 RED: test `admin_api_episode_get_by_slugs` en `tests/admin_api.rs` (200 con
      `episode`+`prev`+`next`; `prev`=null en el primero; `next`=null en el último; 404 si
      la serie o el episodio no existen por slug).
- [x] 1.2 GREEN: `episode_repo::get_neighbors` (prev/next por season→number, sin-envolver,
      desempate `id`) + handler `get_episode_by_slugs` en `src/api/episodes.rs` + ruta
      `/episodes/by-slug/{series_slug}/{episode_slug}` en `src/api.rs`.
- [x] 1.3 Gates backend: `cargo test admin_api`, `cargo fmt --check`,
      `cargo clippy --all-targets -- -D warnings`.

## 2. Frontend — glue (types/api/hooks/router)

- [x] 2.1 `types/content.ts`: `EpisodeNeighbor` + `EpisodeWithNeighbors`.
- [x] 2.2 `api/episodes.ts`: `getEpisodeBySlugs(seriesSlug, episodeSlug)`.
- [x] 2.3 `hooks/useEpisodes.ts`: `useEpisodeDetail(seriesSlug, episodeSlug)` (queryKey
      `['episode','by-slug',seriesSlug,episodeSlug]`).
- [x] 2.4 `router.tsx`: añadir `series/:slug/:episodeSlug` → EpisodeEditor; quitar
      `episodes/:id`.

## 3. Frontend — EpisodeEditor redesign

- [x] 3.1 RED: reescribir `EpisodeEditor.test.tsx` (resolución por slug, breadcrumb,
      prev/next sin-envolver, pestaña General con extracto por defecto, Contenido solo
      Markdown, Comentarios, botón «Borrador»).
- [x] 3.2 GREEN: `EpisodeEditor.tsx` — params `slug`+`episodeSlug`, cabecera
      breadcrumb+prev/next, pestañas General/Contenido/Metadatos/SEO/Publicación/Comentarios,
      extracto=primer párrafo (`firstParagraphMd` en `episode-helpers.ts`), CommentThread
      con moderación, botón «Borrador».
- [x] 3.3 Enlaces: `SeriesDetail.tsx` (Editar → `/admin/series/:slug/:episodeSlug`) y
      `EpisodesList.tsx` (handleEdit con slug de serie+episodio); test de navegación en
      `SeriesDetail.test.tsx` (EpisodesList no tiene suite de tests).

## 4. Verificación

- [x] 4.1 `vitest run` (suite admin-ui), `eslint src/`, `tsc -b`, `npm run build`.
- [x] 4.2 `openspec validate episode-editor-redesign`.
- [x] 4.3 PR a `development` (#139, mergeado `a7c6548`).