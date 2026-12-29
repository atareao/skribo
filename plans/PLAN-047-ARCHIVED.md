# PLAN-047 — episode-editor-redesign

## Resumen

Mover la edición de episodio a `/admin/series/:slug-serie/:slug-episodio` con cabecera
breadcrumb + anterior/siguiente, pestaña General (Título, Slug, Extracto=primer párrafo,
Plantilla), Contenido solo Markdown, y pestaña Comentarios con moderación. Endpoint nuevo
`GET /api/admin/episodes/by-slug/:series_slug/:episode_slug` → `{episode, prev, next}`.

## Decisiones

- **D1 URL antigua**: corte duro (la ruta `/admin/episodes/:id` desaparece; enlaces de
  SeriesDetail y EpisodesList actualizados a la nueva ruta).
- **D2 Resolución + vecinos**: endpoint nuevo único `{episode, prev, next}` (orden
  temporada→número, sin-envolver), reutilizando `series_repo::get_by_slug` +
  `episode_repo::get_by_slug` y añadiendo consulta de vecinos.
- **D3 Pestañas**: General (Título, Slug, Extracto, **Plantilla**) · Contenido (solo
  Markdown) · Metadatos · SEO · Publicación · Comentarios.
- **D4 Extracto por defecto**: prellenar con el primer párrafo de `content_md` (texto
  plano) si `excerpt` viene vacío; editable; se persiste al guardar.
- **D5 Comentarios**: `CommentThread` + `useComments({episode_id})`, moderación completa
  (aprobar/spam/responder/borrar), carga lazy al activar la pestaña.
- **D6 Cabecera**: breadcrumb serie→episodio (serie enlaza a `/admin/series/:slug`) +
  prev/next sin-envolver; acciones (Eliminar, Publicar/Borrador, Guardar) conservadas.
- **D7 Renombre**: «Despublicar» → «Borrador» en el editor (mensaje «Episodio devuelto a
  borrador»), alineado con #138.

## Criterios de aceptación

- `/admin/series/:slug/:episodeSlug` resuelve y edita el episodio; `/admin/episodes/:id`
  deja de existir.
- El endpoint por slug devuelve `{episode, prev, next}`; `prev`/`next` son `null` en los
  extremos; 404 si serie o episodio no existen por slug.
- La cabecera muestra breadcrumb + Anterior/Siguiente (deshabilitados en extremos).
- General tiene Título, Slug, Extracto (prellenado con el primer párrafo si venía vacío)
  y Plantilla; Contenido solo el MarkdownEditor.
- Comentarios integra CommentThread con moderación.
- El conmutador dice «Borrador».
- Gates verdes: `cargo test`/`clippy`/`fmt`, `vitest`, `eslint`, `tsc -b`, `npm run build`,
  `openspec validate`.

## Ficheros implicados

- Backend: `src/api/episodes.rs`, `src/api.rs`, `src/content/episode_repo.rs`,
  `tests/admin_api.rs`.
- Frontend: `admin-ui/src/router.tsx`, `pages/EpisodeEditor.tsx` (+test),
  `pages/SeriesDetail.tsx` (+test), `pages/EpisodesList.tsx` (+test), `api/episodes.ts`,
  `hooks/useEpisodes.ts`, `types/content.ts`, `pages/episode-helpers.ts` (+test).

## Riesgos

- La ruta `/episodes/by-slug/{a}/{b}` convive con `/episodes/{id}` y `/episodes/reorder`
  (matchit distingue por número de segmentos y prefiere estáticos; sin colisión).
- EpisodesList no trae `series_slug` en las filas: el enlace de edición usa el slug de la
  serie seleccionada (`selectedSeries.slug`, ya disponible en la vista).
- Cambio de slug de episodio durante la edición: el guardado conserva el slug salvo que el
  usuario lo edite (comportamiento actual; sin redirecciones, corte duro ya asumido en
  series con #137).