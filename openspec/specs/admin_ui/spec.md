# admin_ui Specification

## Purpose
Definir la interfaz de usuario (UI) de administración en React 19 con Ant Design v6, cubriendo rutas, componentes, hooks y comportamientos responsivos, asegurando una experiencia de usuario coherente y funcional.

## Requirements

### Requirement: Estructura y Navegación
La UI SHALL utilizar React Router v6 para definir rutas (`/series`, `/series/:slug`, `/pages`, `/comments`, etc.) y debe ser una SPA bajo `/admin`. La navegación debe ser responsiva: usar **Drawer** en dispositivos móviles (<768px) y **Sider** en escritorio.
#### Scenario: Creación de serie vía drawer móvil
- **GIVEN** usuario en `/admin/series` en móvil (<768px)
- **WHEN** pulsa "Nueva serie"
- **THEN** Drawer se desliza desde la derecha con SeriesForm
- **WHEN** rellena campos requeridos (slug, tipo, título) y envía
- **THEN** Drawer se cierra, lista se actualiza, nueva serie aparece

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
- En cada fila: botón **Editar** que navega a `/admin/series/:slug` (edición
  completa); botón **Mostrar** que abre la URL pública `/<slug>/` en pestaña
  nueva (solo si `status === 'published'`); botón **Archivar** con
  confirmación (`Popconfirm`) que llama a `DELETE /api/admin/series/:id`
  (borrado suave: `status='archived'`) y refresca la lista.
- NO tener link de navegación en el título de la fila.

`SeriesDetail` SHALL:

- Identificarse por el **slug** de la serie: la ruta es `/admin/series/:slug`
  y la serie se carga vía `GET /api/admin/series/by-slug/:slug`. Las
  mutaciones (actualizar/archivar) siguen usando el `id` numérico de la serie.
- Mostrar un encabezado (`PageHeader`) únicamente con el **título** de la
  serie. NO SHALL mostrar descripción («Serie (tipo) · estado») ni los botones
  **Mostrar** / **Archivar**.
- Proveer edición completa vía pestañas **General**, **Intro**, **Episodios**
  y **SEO** (NO pestaña **Comentarios**) vía `PUT /api/admin/series/:id`.
- En **General**: campos editables que incluyen el **slug**. Guardar con un
  slug distinto navega a `/admin/series/<nuevo-slug>` (`replace`). Archivar la
  serie se hace desde el campo **Estado** (`archived`).
- En **Intro**: edición Markdown con pestañas exclusivas de edición /
  previsualización (ver requirement «Editor Markdown»).
- En **Episodios**: tabla plana (ver requirement «Gestión de Episodios»).
- En **SEO**: campos `seo_title` y `seo_description` **editables** con su propio
  «Guardar» (dejan de ser solo lectura / auto-generada).

Los tipos válidos de serie en todo el panel SHALL ser exactamente `post`,
`podcast` y `show` (sin `lesson` ni `newsletter`). Los estados SHALL ser
`draft`, `published` y `archived`, alineados con el backend.

#### Scenario: Detalle de serie

- **GIVEN** una serie con slug `mi-serie` existe
- **WHEN** se accede a `/admin/series/mi-serie`
- **THEN** se muestran pestañas para General, Intro, Episodios y SEO (sin Comentarios)
- **AND** el encabezado muestra solo el título (sin descripción ni botones Mostrar/Archivar)
- **AND** la información de SEO (`seo_title`, `seo_description`) es editable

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
- **And** el botón "Editar" navega a `/admin/series/mi-serie`
- **And** el botón "Mostrar" abre `/mi-serie/` en una pestaña nueva
- **And** el botón "Archivar" muestra confirmación antes de archivar

#### Scenario: Acciones en SeriesDetail

- **Given** `/admin/series/mi-serie` de una serie publicada
- **Then** el encabezado muestra solo el título (ya NO existen los botones
  "Mostrar" ni "Archivar")
- **When** el usuario quiere archivar la serie
- **Then** lo hace desde el campo "Estado" de la pestaña General (`archived`)
  y guarda los cambios

### Requirement: Gestión de Episodios

La UI SHALL implementar `EpisodesList` (agrupado por `season`) y `EpisodeEditor` para gestionar episodios. `EpisodesList` debe permitir reordenamiento por arrastrar y soltar (drag-drop) y filtrar por temporada/estado.

La pestaña Episodios del detalle de serie (`/admin/series/:slug`) SHALL
mostrar los episodios en una **tabla plana** (NO agrupada por temporadas),
paginada y resuelta por el backend (`limit`/`offset` en la query; `total` de
la respuesta alimenta el paginador). La tabla SHALL tener las columnas
**Temporada**, **Número**, **Título**, **Estado**, **Fecha** y **Acciones**.

Las acciones por fila de esta tabla SHALL ser:

- **Editar**: navega a `/admin/episodes/:id`.
- **Mostrar**: abre la URL pública `/<series-slug>/<episode-slug-o-número>/`
  en pestaña nueva (solo si el episodio está `published`).
- **Publicar/Borrador**: botón con conmutador — «Publicar» si el episodio
  no está publicado (`POST /api/admin/episodes/:id/publish` con
  `published_at: "now"`), «Borrador» si lo está (lo devuelve a `draft` vía
  `PUT /api/admin/episodes/:id` con `status:"draft"`).

La pestaña SHALL ofrecer filtros por temporada (`season`), estado (`status`) y
título (`q`, búsqueda parcial case-insensitive), y orden por temporada,
número, estado y título con dirección configurable (por defecto temporada
DESC). NO SHALL ofrecer reordenamiento drag-drop ni una acción **Archivar**
por fila.

#### Scenario: Reordenar episodios

- **GIVEN** EpisodesList con 3 episodios en temporada 1
- **WHEN** el usuario arrastra el episodio 3 a la posición 1
- **THEN** la UI se actualiza optimísticamente
- **AND** se envía POST `/episodes/reorder` con los nuevos `sort_orders`
- **AND** la lista refleja el orden del servidor tras el éxito

#### Scenario: Pestaña Episodios pagina contra el backend

- **GIVEN** el detalle de una serie con 25 episodios
- **WHEN** el usuario abre la pestaña Episodios
- **THEN** se pide `GET /api/admin/series/:id/episodes?limit=10&offset=0`
- **AND** el paginador muestra `total` episodes y permite cambiar de página
- **AND** al cambiar de página se pide de nuevo al backend con el nuevo offset

#### Scenario: Filtros y orden de la pestaña Episodios

- **GIVEN** la pestaña Episodios de una serie
- **WHEN** el usuario filtra por temporada 2 o busca "docker" en el título
- **THEN** se recarga la lista con los params de filtro correspondientes
- **AND** el paginador refleja el `total` filtrado
- **WHEN** el usuario elige orden por título ascendente
- **THEN** la lista se pide con `sort=title&order=asc`

#### Scenario: Tabla plana de episodios en el detalle

- **GIVEN** la pestaña Episodios de una serie con episodios de las temporadas 1 y 2
- **THEN** los episodios se listan en una única tabla plana (sin agrupación por temporadas)
- **AND** las columnas son Temporada, Número, Título, Estado, Fecha y Acciones

#### Scenario: Publicar episodio desde la fila

- **GIVEN** la pestaña Episodios con un episodio en borrador y otro publicado
- **WHEN** el usuario pulsa "Publicar" en la fila del borrador
- **THEN** se llama a POST `/api/admin/episodes/:id/publish` con `published_at: "now"`
- **AND** la lista se refresca y esa fila pasa a mostrar "Borrador"
- **WHEN** el usuario pulsa "Borrador" en la fila del publicado
- **THEN** se llama a PUT `/api/admin/episodes/:id` con `status:"draft"`
- **AND** la lista se refresca y esa fila pasa a mostrar "Publicar"

#### Scenario: Sin bloque de publicación inline

- **GIVEN** el detalle de una serie con episodios
- **THEN** no existe el bloque «Publicar episodios (acción inline)»

### Requirement: Metadatos Dinámicos
La UI SHALL usar `EpisodeMetaForm` para renderizar campos de metadatos dinámicamente según el `series.type` (ej. `AudioMetaFields` para `podcast`, `VideoMetaFields` para `show`, `SoftwareMetaFields` para `post`), manteniendo campos universales como `GistIdField` y `TocDisplay`.
#### Scenario: Formulario de meta muestra solo campos relevantes
- **GIVEN** edición de episodio en serie `podcast`
- **WHEN** se renderiza `EpisodeMetaForm`
- **THEN** `AudioMetaFields` visible y requerido
- **AND** `VideoMetaFields` y `SoftwareMetaFields` ocultos
- **GIVEN** edición de episodio en serie `show`
- **THEN** `VideoMetaFields` visible y requerido
- **AND** otros ocultos

### Requirement: Comentarios y Redirecciones
La UI SHALL implementar `CommentsDashboard` (vista global con filtros) y `CommentThread` (vista en modal/componente de árbol). `RedirectsList` debe incluir un `RedirectPatternBuilder` visual para construir patrones dinámicos (`{number}`, `{slug}`).
#### Scenario: Hilo de comentarios muestra respuestas anidadas
- **GIVEN** comentario con 2 respuestas, una respuesta tiene una respuesta
- **WHEN** se abre CommentsDashboard y se pulsa "Ver hilo"
- **THEN** modal muestra árbol:
- **AND** cada nodo tiene botón "Responder" que abre formulario en línea
#### Scenario: Previsualización del constructor de patrones de redirección funciona
- **GIVEN** RedirectsList, editando redirección con `series_id=1`
- **WHEN** el usuario introduce patrón fuente `episodio/{number}` y destino `/blog/{slug}/`
- **AND** escribe "42" en la entrada de previsualización
- **THEN** previsualización muestra: "Coincide: /podcast/atareao/episodio/42/ → Redirige a: /blog/episodio-42-docker/"

### Requirement: Configuración y Seguridad
La UI SHALL implementar `SettingsForm` para gestionar configuraciones (SMTP, Mastodon, etc.), asegurando que los campos de secretos (`smtp_pass`, `mastodon_token`) sean de solo escritura y se enmascaren en la interfaz.
#### Scenario: Configuración enmascara secretos
- **GIVEN** configuración con `smtp_pass` configurado
- **WHEN** se abre SettingsForm
- **THEN** el campo `smtp_pass` muestra `••••••••` con casilla "Actualizar"
- **WHEN** la casilla está marcada, el campo se vuelve editable
- **ON save**, se envía el nuevo valor y se enmascara de nuevo al recargar

### Requirement: Estabilidad de la suite de tests en paralelo
La suite de tests de admin-ui SHALL ejecutarse de forma determinista en modo paralelo: tres o más ejecuciones consecutivas de `npx vitest run` han de terminar con todos los tests verdes y sin excepciones no capturadas después del teardown del entorno. Los tests SHALL NOT depender de temporizadores reales (delays de user-event, animaciones de componentes) cuya duración se estire bajo contención de CPU, y la mitigación de flakiness SHALL NOT usar mecanismos de reintento.

#### Scenario: Tres ejecuciones paralelas consecutivas verdes
- **GIVEN** la suite completa de admin-ui
- **WHEN** se ejecuta `npx vitest run` tres veces consecutivas en modo paralelo
- **THEN** las tres ejecuciones terminan con 0 tests fallidos
- **AND** no hay excepciones no capturadas después del teardown del entorno

#### Scenario: Interacciones de modal bajo carga paralela
- **GIVEN** un test que abre un Modal o un Popconfirm de antd y lo confirma con user-event
- **WHEN** se ejecuta junto al resto de la suite en paralelo, con contención de CPU
- **THEN** el test termina dentro de su timeout sin depender de delays de tiempo real

#### Scenario: Mitigación sin retries
- **WHEN** se configura el runner de tests (`vite.config.ts` o `package.json`)
- **THEN** no se usa `retry`, `retryFailures` ni ningún mecanismo de reintento como solución a la flakiness

### Requirement: Tamaño de chunk del bundle de producción
El build de producción de admin-ui (`npm run build`) SHALL NOT emitir avisos de chunk superior a 500 kB. Las páginas del router SHALL cargarse de forma diferida (lazy), reutilizando el patrón existente, y el bundle SHALL mantener intactos el comportamiento Mobile-First y la navegación del panel.

#### Scenario: Build sin warning de chunk
- **GIVEN** el código de admin-ui de la feature
- **WHEN** se ejecuta `npm run build`
- **THEN** no aparece ningún aviso de chunk superior a 500 kB
- **AND** `npx tsc -b` termina con 0 errores

#### Scenario: Rutas diferidas sin romper la navegación
- **GIVEN** el router con páginas cargadas vía lazy
- **WHEN** se navega a cualquier ruta del panel
- **THEN** la página correspondiente se renderiza mostrando su fallback de carga mientras resuelve
- **AND** el comportamiento Mobile-First (Drawer <768px, Sider en escritorio) es intacto

#### Scenario: Excepción documentada
- **GIVEN** que el code-splitting no consigue bajar el chunk más grande de 500 kB
- **WHEN** se decide mantener el chunk grande
- **THEN** la excepción con su justificación queda documentada en `docs/`

### Requirement: Editor Markdown

El componente `MarkdownEditor` SHALL presentar la edición y la previsualización
como **pestañas exclusivas** («Editar» / «Vista previa»): o se ve la edición o
se ve la previsualización, no ambas a la vez. Esto aplica a **todos** sus usos
(pestaña Intro del detalle de serie, formulario de creación de episodio,
`PageEditor` y `EpisodeEditor`).

#### Scenario: Pestañas exclusivas en el editor Markdown

- **GIVEN** el editor Markdown con contenido
- **THEN** existen las pestañas "Editar" y "Vista previa"
- **AND** por defecto se muestra la pestaña de edición (textarea + toolbar)
- **WHEN** el usuario cambia a "Vista previa"
- **THEN** se muestra la previsualización renderizada y el textarea deja de verse

### Requirement: Editor de Episodios

`EpisodeEditor` SHALL vivir en la ruta `/admin/series/:slug/:episodeSlug` (slug de la
serie + slug del episodio) y resolver el episodio vía
`GET /api/admin/episodes/by-slug/:series_slug/:episode_slug`, que devuelve
`{episode, prev, next}`. La ruta antigua `/admin/episodes/:id` SHALL eliminarse (corte
duro): los enlaces de edición (pestaña Episodios del detalle de serie y listado global de
episodios) SHALL navegar a la nueva ruta.

La cabecera del editor SHALL mostrar un breadcrumb `Título serie > Título episodio` (la
serie enlaza a `/admin/series/:slug`) y los enlaces **Anterior**/**Siguiente** por orden
temporada→número dentro de la serie, sin-envolver (deshabilitados en los extremos), que
navegan a `/admin/series/:slug/:episode-slug`. Las acciones actuales (Eliminar,
Publicar/Borrador, Guardar cambios) SHALL conservarse.

El editor SHALL tener las pestañas **General** (Título, Slug, Extracto, Plantilla),
**Contenido** (solo el `MarkdownEditor`), **Metadatos** (serie, temporada, número, meta),
**SEO**, **Publicación** (estado, fechas) y **Comentarios**.

El campo **Extracto** de la pestaña General SHALL prellenarse con el primer párrafo de
`content_md` en texto plano cuando `excerpt` venga vacío al cargar; sigue siendo editable
y se persiste al guardar.

La pestaña **Comentarios** SHALL embeber `CommentThread` con `useComments({ episode_id })`
y moderación completa (aprobar, spam, responder, borrar), cargando al activarla por
primera vez.

El conmutador de publicación del editor SHALL rotular **«Borrador»** (no «Despublicar»)
para los episodios publicados, con mensaje «Episodio devuelto a borrador» al acertar.

#### Scenario: Editor resuelve episodio por slug de serie

- **GIVEN** una serie `mi-serie` con un episodio `mi-episodio`
- **WHEN** el usuario navega a `/admin/series/mi-serie/mi-episodio`
- **THEN** el editor carga el episodio vía GET `/api/admin/episodes/by-slug/mi-serie/mi-episodio`
- **AND** el breadcrumb muestra «Título de la serie > Título del episodio»

#### Scenario: Enlaces de edición usan la nueva ruta

- **GIVEN** el detalle de una serie (pestaña Episodios) o el listado global de episodios
- **WHEN** el usuario pulsa Editar en la fila de un episodio
- **THEN** navega a `/admin/series/:slug-serie/:slug-episodio`
- **AND** la ruta `/admin/episodes/:id` ya no resuelve al editor

#### Scenario: Anterior y siguiente sin-envolver

- **GIVEN** el editor del episodio T1N2 de una serie con T1N1 y T1N3
- **THEN** Anterior navega a T1N1 y Siguiente navega a T1N3
- **GIVEN** el editor del primer episodio de la serie
- **THEN** el enlace Anterior aparece deshabilitado
- **GIVEN** el editor del último episodio de la serie
- **THEN** el enlace Siguiente aparece deshabilitado

#### Scenario: Pestaña General con extracto por defecto

- **GIVEN** un episodio con `excerpt` vacío y `content_md` con contenido
- **WHEN** carga el editor
- **THEN** la pestaña General muestra Título, Slug, Extracto y Plantilla
- **AND** Extracto viene prellenado con el primer párrafo de `content_md` en texto plano
- **WHEN** el usuario guarda sin tocar Extracto
- **THEN** el extracto prellenado se persiste

#### Scenario: Contenido solo contiene Markdown

- **GIVEN** el editor de un episodio
- **THEN** la pestaña Contenido solo muestra el `MarkdownEditor` (sin título, slug, extracto ni plantilla)

#### Scenario: Pestaña Comentarios modera los comentarios del episodio

- **GIVEN** un episodio con comentarios
- **WHEN** el usuario abre la pestaña Comentarios por primera vez
- **THEN** se renderiza `CommentThread` con los comentarios del episodio
- **AND** ofrece las acciones aprobar, spam, responder y borrar
