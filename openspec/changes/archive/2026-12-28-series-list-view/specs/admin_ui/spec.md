# admin_ui delta — series-list-view

## MODIFIED Requirements

### Requirement: Componentes de Series

`SeriesList` SHALL:

- Mostrar un encabezado (`PageHeader`) únicamente con el título de la página
  (renderizado sr-only para la jerarquía de encabezados). NO SHALL mostrar
  texto descriptivo.
- Soportar filtros por tipo (solo `post`, `podcast`, `show`), estado
  (`draft`, `published`, `archived`) y **búsqueda por título** (caja de
  texto). La caja de búsqueda, los combos de tipo/estado y el botón
  **Nueva serie** se muestran **alineados en la misma fila** (en móvil se
  apilan como el resto de la barra de filtros).
- El botón **Nueva serie** SHALL vivir en la fila de filtros (alineado con los
  combos), NO en el `extra` del encabezado.
- La búsqueda por título envía el parámetro `q` al backend (substringo del
  título, case-insensitive) y se combina con los filtros de tipo/estado; al
  cambiarla se reinicia la paginación a la página 1.
- Paginación resuelta por el backend (parámetros `limit`/`offset` enviados en
  la query; `total` de la respuesta alimenta el `Pagination`).
- La tabla muestra, por cada serie, el **número de episodios**
  (`episodes_count`) y la **fecha del último episodio** (`last_episode_at`,
  formateada `es-ES` dd/mm/aaaa; «—» si es `null`).
- En cada fila: botón **Editar** que navega a `/admin/series/:id` (edición
  completa); botón **Mostrar** que abre la URL pública `/<slug>/` en pestaña
  nueva (solo si `status === 'published'`); botón **Archivar** con
  confirmación (`Popconfirm`) que llama a `DELETE /api/admin/series/:id`
  (borrado suave: `status='archived'`) y refresca la lista.
- NO tener link de navegación en el título de la fila.

`SeriesDetail` SHALL:

- Proveer edición completa (General, Intro, Episodios, SEO, Comentarios) vía
  `PUT /api/admin/series/:id`.
- Incluir acción **Mostrar** (enlace a `/<slug>/` en pestaña nueva).
- Incluir acción **Archivar** con confirmación (`Popconfirm` +
  `useArchiveSeries`) que tras archivar navega a `/admin/series`.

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

#### Scenario: Filtro por título funciona

- **Given** la vista Series con series «Mi serie» y «Otra cosa»
- **When** el usuario escribe «mi serie» en la caja de título
- **Then** se solicitan series con `q=mi serie` al backend
- **And** la lista se refresca desde la página 1

#### Scenario: Botón Nueva serie y filtros alineados

- **Given** la vista Series
- **Then** el botón «Nueva serie» aparece en la misma fila que la caja de
  título y los combos de tipo/estado (no en el encabezado)
- **And** el encabezado no muestra texto descriptivo

#### Scenario: Columnas de episodios

- **Given** la vista Series con una serie de 3 episodios cuyo último es del
  15/12/2026 y otra serie sin episodios
- **Then** la primera fila muestra `3` en la columna «Episodios» y
  `15/12/2026` en «Último episodio»
- **And** la segunda fila muestra `0` y «—» respectivamente

#### Scenario: Acciones de fila en SeriesList

- **Given** la vista Series con una serie publicada de slug `mi-serie`
- **Then** el título de la fila NO es un enlace
- **And** el botón "Editar" navega a `/admin/series/:id`
- **And** el botón "Mostrar" abre `/<mi-serie>/` en una pestaña nueva
- **And** el botón "Archivar" muestra confirmación antes de archivar

#### Scenario: Acciones en SeriesDetail

- **Given** `/admin/series/:id` de una serie publicada de slug `mi-serie`
- **Then** existe la acción "Mostrar" que enlaza a `/<mi-serie>/`
- **And** existe la acción "Archivar" con Popconfirm
- **When** el usuario confirma el archivado
- **Then** se llama a `DELETE /api/admin/series/:id`
- **And** se navega a `/admin/series`