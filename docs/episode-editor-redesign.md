# Editor de episodio: ruta por slug de serie y rediseño

PR: #139 (merge `a7c6548`) · Change openspec: `openspec/changes/archive/2026-12-29-episode-editor-redesign` · Plan: `plans/PLAN-047-ARCHIVED.md`

Sin issue asociado (queda por asignar).

## Qué es

Rediseño del editor de episodio (`EpisodeEditor`):

1. **Ruta por slug**: `/admin/series/:slug/:episodeSlug` (**corte duro** de `/admin/episodes/:id`).
2. **Cabecera**: breadcrumb «serie > episodio» + enlaces **Anterior/Siguiente** (orden temporada→número, sin-envolver, deshabilitados en los extremos).
3. **Pestaña General**: Título, Slug, **Extracto** (por defecto = primer párrafo de `content_md` en texto plano) y **Plantilla**.
4. **Pestaña Contenido**: solo el editor Markdown.
5. **Pestaña Comentarios**: hilo con moderación completa (lazy-load al activarla).
6. **«Despublicar» → «Borrador»** en el editor.
7. Enlaces de edición de `SeriesDetail` y `EpisodesList` a la nueva ruta.

## Ficheros implicados

Backend (`099e55f`):
- `src/api/episodes.rs` — handler `get_episode_by_slugs` (resuelve serie por slug y episodio por `(series_id, slug)`, reutilizando `episode_repo::get_by_slug`).
- `src/api.rs` — ruta `GET /episodes/by-slug/{series_slug}/{episode_slug}` (no colisiona con `/episodes/{id}`).
- `src/content/episode_repo.rs` — struct `EpisodeNeighbor` + `get_neighbors` (prev/next por season→number, sin-envolver, desempate `id`).
- `tests/admin_api.rs` — `admin_api_episode_get_by_slugs` (200 con `episode`+`prev`+`next`; `null` en los extremos; 404).

Frontend (`bde10ce`):
- `types/content.ts` — `EpisodeNeighbor`, `EpisodeWithNeighbors`.
- `api/episodes.ts` — `getEpisodeBySlugs(seriesSlug, episodeSlug)`.
- `hooks/useEpisodes.ts` — `useEpisodeDetail` (queryKey `['episode','by-slug',seriesSlug,episodeSlug]`).
- `hooks/useComments.ts` — parámetro `enabled` (carga lazy).
- `router.tsx` — ruta `series/:slug/:episodeSlug`; fuera `episodes/:id`.
- `pages/episode-helpers.ts` — `firstParagraphMd` (strip de Markdown: encabezados, negrita, enlaces).
- `pages/EpisodeEditor.tsx` — rediseño (params `slug`+`episodeSlug`, cabecera breadcrumb+prev/next, pestañas General/Contenido/Metadatos/SEO/Publicación/Comentarios, extracto por defecto, «Borrador»).
- `pages/SeriesDetail.tsx`, `pages/EpisodesList.tsx` — enlaces de edición a la nueva ruta.

Tests:
- `tests/admin_api.rs`, `EpisodeEditor.test.tsx`, `SeriesDetail.test.tsx`.

## Cómo funciona

- **Resolución por slug**: `GET /api/admin/episodes/by-slug/:series_slug/:episode_slug` devuelve `{episode, prev, next}`. Resuelve la serie por slug y el episodio por `(series_id, slug)`. `prev`/`next` los calcula `get_neighbors` (orden season→number dentro de la serie, **sin-envolver**, desempate `id`) → `{id, title, slug, season, number} | null`.
- **Una sola petición**: el editor carga episodio + vecinos con `useEpisodeDetail` (evita resolver en cliente desde el listado, que tendría problemas de paginación).
- **Extracto por defecto**: si `excerpt` viene vacío, el campo se prellena con el primer párrafo de `content_md` en texto plano (`firstParagraphMd`). Es editable; si se guarda tal cual, se persiste.
- **Comentarios**: `CommentThread` + `useComments({episode_id})` con moderación completa (aprobar/spam/borrar/responder); se carga al activar la pestaña por primera vez (`commentsVisited`).
- **Anterior/Siguiente**: navegan a `/admin/series/:slug/:neighborSlug`; deshabilitados en el primero/último (no hay wrap).
- **Guardado**: `PUT /api/admin/episodes/:id` con payload **completo** (`buildPayload(form)`); el conmutador «Borrador» reenvía el episodio entero con `status:"draft"`.

## Decisiones

- **Corte duro** de la URL antigua `/admin/episodes/:id` (admin interno; única navegación interna actualizada). Precedente: detalle de serie (#137).
- **Endpoint nuevo con vecinos** (una petición) en lugar de resolución en cliente desde el listado de episodios.
- **Plantilla en la pestaña General** (junto a Título/Slug/Extracto).
- **Extracto = primer párrafo** por defecto (editable, se persiste al guardar).
- **Comentarios con moderación completa** y carga lazy.
- **prev/next sin-envolver** (deshabilitados en los extremos, sin wrap).
- **«Borrador»** en vez de «Despublicar» en el editor (coherente con #138).

## Follow-ups

- Issue asociado (queda por asignar).
- Las URL antiguas `/admin/episodes/:id` dejan de resolver (aceptado).