# Spec Delta: Admin UI (React 19 + Ant Design v6)

## Contracts

### Routes (React Router v6, SPA under `/admin`)

```tsx
const routes = [
  { path: '/series', element: <SeriesList /> },
  { path: '/series/:id', element: <SeriesDetail /> },
  { path: '/series/:id/episodes', element: <EpisodesList /> },
  { path: '/episodes/:id', element: <EpisodeEditor /> },
  { path: '/pages', element: <PagesList /> },
  { path: '/pages/:id', element: <PageEditor /> },
  { path: '/comments', element: <CommentsDashboard /> },
  { path: '/redirects', element: <RedirectsList /> },
  { path: '/settings', element: <SettingsForm /> },
];
```

### API Client (Axios + React Query)

```ts
// admin-ui/src/api/series.ts
export const seriesApi = {
  list: (params: ListSeriesParams) => api.get<Paginated<Series>>('/series', { params }),
  create: (data: CreateSeriesPayload) => api.post<Series>('/series', data),
  get: (id: number) => api.get<SeriesWithEpisodes>(`/series/${id}`),
  update: (id: number, data: UpdateSeriesPayload) => api.put<Series>(`/series/${id}`, data),
  delete: (id: number) => api.delete(`/series/${id}`),
  reorder: (id: number, episodeIds: number[]) => api.post(`/series/${id}/reorder`, { episode_ids: episodeIds }),
};

// Similar for episodesApi, pagesApi, commentsApi, redirectsApi, settingsApi
```

### Hooks

```ts
// admin-ui/src/hooks/useSeries.ts
export function useSeries(params?: ListSeriesParams) {
  return useQuery({ queryKey: ['series', params], queryFn: () => seriesApi.list(params) });
}
export function useCreateSeries() {
  const qc = useQueryClient();
  return useMutation({ mutationFn: seriesApi.create, onSuccess: () => qc.invalidateQueries({ queryKey: ['series'] }) });
}
// ... useUpdateSeries, useDeleteSeries
```

## Components

### SeriesList (`/admin/series`)
- **Table** (desktop) / **List** (mobile <768px)
- Columns: Type (badge), Title, Slug, Status, Episodes count, Actions
- Filters: Type (select), Status (select), Search (title/slug)
- Pagination server-side
- "Nueva serie" → Drawer (mobile) / Modal (desktop) with SeriesForm

### SeriesDetail (`/admin/series/:id`) — Tabs
1. **General**: title, slug, type (readonly), cover, status, sort_order
2. **Intro/Post**: Markdown editor for `intro_content_md` + preview, `allow_comments_on_intro`
3. **Episodios**: Link to `/series/:id/episodes` + inline summary (count by status/season)
4. **SEO**: seo_title, seo_description, seo_json_ld (readonly, auto-gen)
5. **Comentarios**: Link to `/comments?episode_id=0` (virtual para intro)

### EpisodesList (`/admin/series/:id/episodes`)
- **SeasonEpisodeTable**: grouped by `season` (collapsible sections)
- Columns per row: Number, Slug, Title, Status, Published, Sort (drag handle), Actions
- Drag-drop reorder → `POST /episodes/reorder`
- Inline status toggle (draft/published/archived)
- Filter by season, status
- "Nuevo episodio" → navigates to `/episodes/new?series_id=:id`

### EpisodeEditor (`/admin/episodes/:id`)
- **Header**: series title + type badge, back link
- **Tabs**:
  - **Contenido**: MarkdownEditor (textarea + preview toggle + toolbar)
  - **Metadatos**: EpisodeMetaForm (dynamic per series.type)
  - **SEO**: seo_title, seo_description, seo_json_ld (readonly)
  - **Publicación**: status, published_at, scheduled_at, slug
- **Actions**: Guardar borrador, Publicar, Programar, Eliminar

### EpisodeMetaForm (Dynamic)
```tsx
// Renderizado según series.type:
{type === 'podcast' && <AudioMetaFields />}      // url, duration, guid, size, mime
{type === 'show' && <VideoMetaFields />}         // url, platform, embed_id, duration
{type === 'post' && <SoftwareMetaFields />}      // repo_url, license, category, stars, language
{/* Siempre visibles: */}
<GistIdField />
<TocDisplay />            // Auto-generado, readonly
<CustomMetaField />       // JSON editor para meta.custom
```

### PagesList + PageEditor
- Standard CRUD table/form
- Template selector (dropdown: page.html.j2, contact.html.j2, etc.)

### CommentsDashboard (`/admin/comments`)
- **Global view**: all comments across episodes
- Filters: Status (pending/approved/spam), Episode (search), Date range
- Table: Author, Episode (link), Content preview, Status, Actions, Created
- Bulk actions: Approve selected, Mark spam, Delete
- Row actions: View thread (modal), Approve, Spam, Reply, Delete

### CommentThread (Modal/Component)
- Tree view: parent → replies (indented)
- Each node: author, content_html, status badge, actions
- Reply form (Markdown) at each level

### RedirectsList + Editor
- Table: From, To, Status, Series (nullable), Pattern
- **RedirectPatternBuilder**: visual helper
  - Source pattern input with placeholders: `{number}`, `{slug}`, `{season}`, `{series_slug}`
  - Target pattern input with same placeholders
  - Preview: "Input: /podcast/atareao/episodio/42/ → Output: /blog/episodio-42-docker/"

### SettingsForm
- Sections: Contacto (webhook, SMTP), Federación (Mastodon), General (default_series_type, episodes_per_page)
- Password fields for secrets (smtp_pass, mastodon_token) — write-only
- "Guardar" → PUT `/settings` + toast

## Responsive Behavior

```tsx
// Breakpoint: 768px
const isMobile = useMediaQuery('(max-width: 767px)');

if (isMobile) {
  // Drawer for forms (SeriesForm, EpisodeEditor, PageEditor)
  // List instead of Table (Card per item)
  // Sider collapses to hamburger → Drawer navigation
} else {
  // Sider (240px) + Content layout
  // Tables with pagination, sorters, filters
  // Modals for forms
}
```

## Scenarios (BDD)

### Scenario: Create series via mobile drawer
**Given** user on `/admin/series` on mobile (<768px)
**When** taps "Nueva serie"
**Then** Drawer slides from right with SeriesForm
**When** fills required fields (slug, type, title) and submits
**Then** Drawer closes, list refreshes, new series appears

### Scenario: Episode meta form shows only relevant fields
**Given** editing episode in podcast series
**When** EpisodeMetaForm renders
**Then** AudioMetaFields visible and required
**And** VideoMetaFields hidden
**And** SoftwareMetaFields hidden
**Given** editing episode in show series
**Then** VideoMetaFields visible and required
**And** others hidden

### Scenario: Drag-drop reorder episodes
**Given** EpisodesList with 3 episodes in season 1
**When** user drags episode 3 to position 1
**Then** optimistic UI updates order
**And** `POST /episodes/reorder` sent with new sort_orders
**And** on success, list reflects server order

### Scenario: Comment thread shows nested replies
**Given** comment with 2 replies, one reply has a reply
**When** opening CommentsDashboard and clicking "Ver hilo"
**Then** modal shows tree:
  - Parent comment (author, content, status)
    - Reply 1 (author, content, status)
      - Reply 1.1 (author, content, status)
    - Reply 2 (author, content, status)
**And** each has "Responder" button opening inline form

### Scenario: Redirect pattern builder preview works
**Given** RedirectsList, editing redirect with series_id=1
**When** user enters source pattern `episodio/{number}` and target `/blog/{slug}/`
**And** types "42" in preview input
**Then** preview shows: "Matches: /podcast/atareao/episodio/42/ → Redirects to: /blog/episodio-42-docker/"

### Scenario: Settings masks secrets
**Given** settings with smtp_pass configured
**When** opening SettingsForm
**Then** smtp_pass field shows `••••••••` with "Actualizar" checkbox
**When** checkbox checked, field becomes editable
**On save**, new value sent, masked again on reload
