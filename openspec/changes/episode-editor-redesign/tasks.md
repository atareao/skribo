# Tasks — episode-editor-redesign

## 1. Backend (RED → GREEN)

- [ ] 1.1 RED: test `admin_api_episode_get_by_slugs` en `tests/admin_api.rs` (200 con
      `episode`+`prev`+`next`; `prev`=null en el primero; `next`=null en el último; 404 si
      la serie o el episodio no existen por slug).
- [ ] 1.2 GREEN: `episode_repo::get_neighbors` (prev/next por season→number, sin-envolver,
      desempate `id`) + handler `get_episode_by_slugs` en `src/api/episodes.rs` + ruta
      `/episodes/by-slug/{series_slug}/{episode_slug}` en `src/api.rs`.
- [ ] 1.3 Gates backend: `cargo test admin_api`, `cargo fmt --check`,
      `cargo clippy --all-targets -- -D warnings`.

## 2. Frontend — glue (types/api/hooks/router)

- [ ] 2.1 `types/content.ts`: `EpisodeNeighbor` + `EpisodeWithNeighbors`.
- [ ] 2.2 `api/episodes.ts`: `getEpisodeBySlugs(seriesSlug, episodeSlug)`.
- [ ] 2.3 `hooks/useEpisodes.ts`: `useEpisodeDetail(seriesSlug, episodeSlug)` (queryKey
      `['episode','by-slug',seriesSlug,episodeSlug]`).
- [ ] 2.4 `router.tsx`: añadir `series/:slug/:episodeSlug` → EpisodeEditor; quitar
      `episodes/:id`.

## 3. Frontend — EpisodeEditor redesign

- [ ] 3.1 RED: reescribir `EpisodeEditor.test.tsx` (resolución por slug, breadcrumb,
      prev/next sin-envolver, pestaña General con extracto por defecto, Contenido solo
      Markdown, Comentarios, botón «Borrador»).
- [ ] 3.2 GREEN: `EpisodeEditor.tsx` — params `slug`+`episodeSlug`, cabecera
      breadcrumb+prev/next, pestañas General/Contenido/Metadatos/SEO/Publicación/Comentarios,
      extracto=primer párrafo (`firstParagraphMd` en `episode-helpers.ts`), CommentThread
      con moderación, botón «Borrador».
- [ ] 3.3 Enlaces: `SeriesDetail.tsx` (Editar → `/admin/series/:slug/:episodeSlug`) y
      `EpisodesList.tsx` (handleEdit con slug de serie+episodio); actualizar tests.

## 4. Verificación

- [ ] 4.1 `npx vitest run` (suite admin-ui), `npx eslint src/`,
      `./node_modules/.bin/tsc -b`, `npm run build`.
- [ ] 4.2 `openspec validate episode-editor-redesign`.
- [ ] 4.3 PR a `development`.