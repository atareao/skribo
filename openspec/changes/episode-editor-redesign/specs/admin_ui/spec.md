# admin_ui delta — episode-editor-redesign

## ADDED Requirements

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