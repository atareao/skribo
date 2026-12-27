# admin-posts — Delta

## REMOVED Requirements

### Requirement: Post Listing and Filtering

**Motivation:** La vista legacy de listado de posts (`/admin/posts`,
`Posts.tsx`) se retira del panel admin. En Model B la gestión de contenido pasa
por Series y Episodios (vistas `SeriesList`, `SeriesDetail`, `EpisodesList`,
`EpisodeEditor`).

**Migration:** Este requirement deja de aplicarse. El resto del spec
`admin-posts` (editor de posts, filtros de búsqueda del editor) se mantiene
salvo que requiera ajuste por la eliminación del listado.