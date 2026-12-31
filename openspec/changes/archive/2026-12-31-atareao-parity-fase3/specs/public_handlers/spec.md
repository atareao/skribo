# public_handlers delta — atareao-parity-fase3

## ADDED Requirements

### Requirement: Listado de serie podcast por temporadas

La landing de una serie de tipo `podcast` SHALL mostrar los episodios
agrupados por temporada, con paridad con el listado real de atareao.es:

- `GET /<slug>/` SHALL mostrar la **temporada más reciente** (mayor `season`
  con al menos un episodio publicado), ordenada por `number` DESC.
- `GET /<slug>/?season={n}` SHALL filtrar a la temporada `n` (misma paginación
  y orden). `season` no numérico o inexistente SHALL comportarse como la
  temporada por defecto (sin 404).
- La paginación SHALL ser de **50 episodios por página**, con ruta
  `GET /<slug>/page/{p}/?season={n}` dentro de la temporada.
- El **canonical SHALL ser la URL base** `/<slug>/` en la variante base y en
  `?season={n}`. En `/<slug>/page/{p}/?season={n}` (p>1) el canonical SHALL ser
  la propia URL `/<slug>/page/{p}/` (paridad con el sitio real: WordPress emite
  canonical por página, sin query). No SHALL emitirse `rel=next`/`rel=prev`
  de paginación plana.
- La respuesta SHALL incluir navegación de temporadas: dropdown con las
  temporadas existentes (T_máx…T_1), botones prev/next temporada
  (`?season=n±1`, deshabilitado en los extremos) y el recuento de la temporada
  visible («N episodios»).
- La cabecera SHALL ser `<h1>Podcasts</h1>` con una intro
  «El podcast de Linux y Open Source — Temporada {n}».

Las URLs legacy de paginación plana SHALL redirigir **301** a la base:
- `GET /<slug>/page/{p}/` **sin** `?season` → 301 `/<slug>/`.
- `GET /<slug>/?page={n}` → 301 `/<slug>/` (o `/<slug>/?season={m}` si viene
  `season` en la query).
- `GET /<slug>/page/{p}/?season={n}` con `p` fuera de rango → 301
  `/<slug>/?season={n}`.

El comportamiento anterior (grid plano 10/página con `/page/{p}/` funcional y
canonical por página) SHALL quedar retirado para series podcast. Las series de
otros tipos SHALL conservar su comportamiento actual.

#### Scenario: Landing por defecto muestra la temporada más reciente
- **GIVEN** una serie podcast con temporadas 1 y 2, y 60 episodios publicados
  (30 en T1, 30 en T2)
- **WHEN** se pide `GET /podcast/`
- **THEN** la respuesta es 200 y lista los 30 episodios de T2 por número DESC
- **AND** el canonical es la URL base `/<slug>/`
- **AND** el dropdown de temporadas incluye T2 (seleccionada) y T1
- **AND** el botón de temporada anterior («<») enlaza `?season=1` y el de
  temporada siguiente («>») aparece deshabilitado (T2 es la más reciente)

#### Scenario: Filtrar por temporada
- **GIVEN** la misma serie con T1 y T2
- **WHEN** se pide `GET /podcast/?season=1`
- **THEN** la respuesta es 200 y lista los 30 episodios de T1
- **AND** el canonical sigue siendo la base `/<slug>/`

#### Scenario: Paginación dentro de temporada grande
- **GIVEN** una serie podcast con 120 episodios publicados en una sola
  temporada
- **WHEN** se pide `GET /podcast/page/2/?season=1`
- **THEN** la respuesta es 200 y muestra los episodios 51-100 (número DESC:
  posiciones 51-100 del orden de la temporada)
- **AND** el canonical es la propia URL `/podcast/page/2/` (paridad real)
- **AND** la navegación enlaza `/podcast/?season=1` (anterior, página 1 → base)
  y `/podcast/page/3/?season=1` (siguiente)

#### Scenario: URLs legacy de paginación plana
- **GIVEN** una serie podcast publicada
- **WHEN** se pide `GET /podcast/page/2/` sin `?season`
- **THEN** la respuesta es 301 con `Location: /podcast/`
- **WHEN** se pide `GET /podcast/?page=3`
- **THEN** la respuesta es 301 con `Location: /podcast/`

#### Scenario: Página fuera de rango
- **GIVEN** una serie podcast cuya temporada más reciente tiene 30 episodios
  (1 página)
- **WHEN** se pide `GET /podcast/page/2/?season=9` (temporada con 1 página)
- **THEN** la respuesta es 301 a `/<slug>/?season=9`

### Requirement: Tarjeta de episodio del listado podcast

Cada episodio del listado podcast SHALL renderizarse como
`<article class="podcast-card" data-url="{url}">` con:

- Miniatura **150x150** enlazada al episodio: SHALL usar la variante
  `-150x150` del fichero destacado si existe en disco; en caso contrario la URL
  destacada actual (1200x1200). Sin imagen destacada SHALL renderizarse tarjeta
  solo texto, **sin overlay de número**.
- **Overlay con el número de episodio** sobre la miniatura
  (`episode-number-overlay`).
- Título enlazado (`h2`).
- Fecha **con día de semana en español** («lunes, 28 de diciembre de 2026»),
  machine-readable vía `<time datetime>`.
- Extracto.
- Botón **toggle-player** (`aria-expanded`) que muestra/oculta un contenedor de
  reproductor inline con `<audio>` cuyo `src` es `meta.audio.url` (cuando
  existe).

#### Scenario: Tarjeta con imagen y audio
- **GIVEN** un episodio publicado con `featured_image_url` (cuya variante
  `-150x150` existe) y `meta.audio.url`
- **WHEN** se renderiza el listado de su temporada
- **THEN** la tarjeta incluye el img 150x150, el overlay con su número, la
  fecha con día de semana y el botón toggle-player
- **AND** el contenedor del reproductor inline contiene el `<audio>` con la URL
  de `meta.audio.url`

#### Scenario: Tarjeta sin imagen
- **GIVEN** un episodio publicado sin `featured_image_url`
- **WHEN** se renderiza el listado
- **THEN** la tarjeta es solo texto (título, fecha, extracto) y no lleva overlay
  de número ni miniatura

### Requirement: Detalle de episodio — paridad atareao.es

El detalle de episodio (`/<slug>/<identifier>/` de series podcast) SHALL
renderizar, con paridad del sitio real:

- **Meta**: `<time>` con día de semana + fecha española («jueves, 01 de octubre
  de 2026»), autor «atareao» (texto plano; no existe ruta de autor pública),
  «**Duración:** HH:MM:SS» con cero inicial **sólo si** `meta.audio.duration`
  existe (segundos → H:MM:SS), y enlace a `#comments` con el número de
  comentarios aprobados.
- **Reproductor**: player custom (`<audio preload="metadata">` + controles de
  play/pausa, barra de progreso, tiempo y volumen) con `meta.audio.url`.
- **Prev/next**: navegación «Anterior»/«Siguiente» con badge del número de
  episodio, título y extracto de cada vecino; adyacencia **por número**
  (temporada→número, sin-envolver; en los extremos no se renderiza el lado).
  Se conserva `rel="prev"`/`rel="next"`.
- **Comentarios**: fecha con día de semana y hora («sábado, 03 de octubre de
  2026 a las 12:46»); el formulario SHALL incluir un campo honeypot oculto; un
  POST con el honeypot relleno SHALL rechazarse (sin persistir) con el mismo
  flujo de éxito que un comentario válido (no revelar el honeypot).

El meta anterior «Temporada X · Episodio Y · Duración: H:MM:SS» SHALL
desaparecer del detalle podcast.

#### Scenario: Meta con duración
- **GIVEN** un episodio publicado con `meta.audio.duration = 1425`
- **WHEN** se pide su detalle
- **THEN** el HTML incluye «Duración:</strong> 00:23:45» y el `<time>` con día
  de semana
- **AND** el reproductor `<audio>` apunta a `meta.audio.url`

#### Scenario: Prev/next por número pese al cruce de fechas
- **GIVEN** dos episodios publicados donde el de menor número tiene
  `published_at` posterior (cruce número/fecha)
- **WHEN** se pide el detalle del de mayor número
- **THEN** su «Anterior» es el episodio de menor número (adyacencia por
  número), no el cronológicamente anterior

#### Scenario: Honeypot de comentarios
- **GIVEN** el formulario de comentarios de un episodio publicado
- **WHEN** se hace POST con el campo honeypot relleno
- **THEN** el comentario NO se persiste
- **AND** la respuesta no revela la razón del rechazo

### Requirement: Ruta /feed/

El sistema SHALL servir `GET /feed/` con el mismo RSS que `/feed.xml`
(preserva la URL de feed del WordPress real; el footer del sitio enlaza a
`/feed/`).

#### Scenario: Feed en /feed/
- **WHEN** se pide `GET /feed/`
- **THEN** la respuesta es 200 con content-type RSS y el mismo cuerpo que
  `/feed.xml`