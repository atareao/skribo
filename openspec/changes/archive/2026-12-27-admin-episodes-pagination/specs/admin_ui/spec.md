# admin_ui — Delta

## MODIFIED Requirements

### Requirement: Gestión de Episodios

La UI SHALL implementar `EpisodesList` (agrupado por `season`) y `EpisodeEditor` para gestionar episodios. `EpisodesList` debe permitir reordenamiento por arrastrar y soltar (drag-drop) y filtrar por temporada/estado.

La pestaña Episodios del detalle de serie (`/admin/series/:id`) SHALL:

- Mostrar los episodios en una tabla paginada resuelta por el backend
  (`limit`/`offset` en la query; `total` de la respuesta alimenta el
  paginador; mismo patrón UX que la vista Series).
- Ofrecer filtros por temporada (`season`), número (`number`), estado
  (`status`) y título (`q`, búsqueda parcial case-insensitive).
- Ofrecer orden por temporada, número, estado y título con dirección
  configurable; por defecto temporada DESC y número DESC.
- NO mostrar el bloque «Publicar episodios (acción inline)»: la publicación
  rápida es una acción por fila de la tabla (botón Publicar, deshabilitado si
  el episodio ya está publicado).
- Deshabilitar el reordenamiento drag-drop cuando hay filtros/orden activo o
  la lista abarca más de una página (el reorder entre páginas no es posible).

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

#### Scenario: Publicar episodio desde la fila

- **GIVEN** la pestaña Episodios con un episodio en borrador
- **WHEN** el usuario pulsa Publicar en la fila del episodio
- **THEN** se llama a POST `/api/admin/episodes/:id/publish` con `published_at: "now"`
- **AND** la lista se refresca
- **AND** el botón Publicar de ese episodio queda deshabilitado

#### Scenario: Sin bloque de publicación inline

- **GIVEN** el detalle de una serie con episodios
- **THEN** no existe el bloque «Publicar episodios (acción inline)»