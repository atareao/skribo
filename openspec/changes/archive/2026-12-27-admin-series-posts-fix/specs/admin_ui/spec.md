# admin_ui — Delta

## MODIFIED Requirements

### Requirement: Componentes de Series

`SeriesList` SHALL:

- Soportar filtros por tipo (solo `post`, `podcast`, `show`), estado
  (`draft`, `published`, `archived`) y búsqueda.
- Paginación resuelta por el backend (parámetros `limit`/`offset` enviados en
  la query; `total` de la respuesta alimenta el `Pagination`).
- En cada fila: botón **Editar** que navega a `/admin/series/:id` (edición
  completa); botón **Mostrar** que abre la URL pública `/<slug>/` en pestaña
  nueva (solo si `status === 'published'`); botón **Borrar** con confirmación
  (`Popconfirm`) que llama a `DELETE /api/admin/series/:id` y refresca la lista.
- NO tener link de navegación en el título de la fila.

`SeriesDetail` SHALL:

- Proveer edición completa (General, Intro, Episodios, SEO, Comentarios) vía
  `PUT /api/admin/series/:id`.
- Incluir acción **Mostrar** (enlace a `/<slug>/` en pestaña nueva).
- Incluir acción **Borrar** con confirmación (`Popconfirm` +
  `useDeleteSeries`) que tras borrar navega a `/admin/series`.

Los tipos válidos de serie en todo el panel SHALL ser exactamente `post`,
`podcast` y `show` (sin `lesson` ni `newsletter`). Los estados SHALL ser
`draft`, `published` y `archived`, alineados con el backend.

#### Scenario: Detalle de serie

- **GIVEN** una serie existe
- **WHEN** se accede a `/admin/series/:id`
- **THEN** se muestran pestañas para General, Intro/Post, Episodios, SEO y Comentarios
- **AND** la información de SEO (`seo_title`, `seo_description`) es de solo lectura y auto-generada

#### Scenario: Selector de tipos sin opciones inválidas

- **Given** la vista Series
- **When** el usuario abre el filtro de tipo
- **Then** las opciones son exactamente Post, Podcast y Show
- **And** no existe la opción "Lección" ni "Newsletter"

#### Scenario: Filtro por estado funciona

- **Given** la vista Series con series en distintos estados
- **When** el usuario selecciona estado "Publicado"
- **Then** se solicitan series con `status=published` al backend
- **And** la lista se actualiza con solo series publicadas

#### Scenario: Acciones de fila en SeriesList

- **Given** la vista Series con una serie publicada de slug `mi-serie`
- **Then** el título de la fila NO es un enlace
- **And** el botón "Editar" navega a `/admin/series/:id`
- **And** el botón "Mostrar" abre `/<mi-serie>/` en una pestaña nueva
- **And** el botón "Borrar" muestra confirmación antes de eliminar

#### Scenario: Acciones en SeriesDetail

- **Given** `/admin/series/:id` de una serie publicada de slug `mi-serie`
- **Then** existe la acción "Mostrar" que enlaza a `/<mi-serie>/`
- **And** existe la acción "Borrar" con Popconfirm
- **When** el usuario confirma el borrado
- **Then** se llama a `DELETE /api/admin/series/:id`
- **And** se navega a `/admin/series`

## REMOVED Requirements

### Requirement: Vista legacy Posts

**Motivation:** La vista legacy `Posts` (`/admin/posts`) no tiene sentido en
Model B; la gestión de contenido pasa por Series y Episodios.

**Migration:** Los flujos de listado/filtrado de posts legacy se sustituyen por
las vistas `SeriesList`, `SeriesDetail`, `EpisodesList` y `EpisodeEditor`. Se
elimina el componente `Posts.tsx`, su ruta en `router.tsx` y su entrada en el
menú lateral (`AdminLayout.tsx`). Quedan sin efecto los requisitos de
listado/filtrado de posts legacy descritos en el spec `admin-posts`.