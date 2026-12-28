# admin_ui Specification

## Purpose
Definir la interfaz de usuario (UI) de administración en React 19 con Ant Design v6, cubriendo rutas, componentes, hooks y comportamientos responsivos, asegurando una experiencia de usuario coherente y funcional.

## Requirements

### Requirement: Estructura y Navegación
La UI SHALL utilizar React Router v6 para definir rutas (`/series`, `/series/:id`, `/pages`, `/comments`, etc.) y debe ser una SPA bajo `/admin`. La navegación debe ser responsiva: usar **Drawer** en dispositivos móviles (<768px) y **Sider** en escritorio.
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
