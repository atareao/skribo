# media Specification

## Purpose

Permitir subir, almacenar, servir y gestionar ficheros de media (imágenes, audio, documentos)
desde el panel admin, reutilizándolos en el contenido y como imagen destacada, sin exponer
superficie nueva en el público más allá de la ruta de lectura de media.

## ADDED Requirements

### Requirement: Media Settings

La configuración SHALL residir en la tabla `settings` bajo la categoría `media`, recargable en
caliente, con estos valores y defaults:

- `media.max_size_mb` (entero, default `25`): tamaño máximo por fichero.
- `media.allowed_mime_types` (texto, lista separada por comas; default con imágenes
  `image/jpeg,image/png,image/webp,image/gif,image/avif`, audio `audio/mpeg,audio/ogg` y
  `application/pdf`).
- `media.thumbnail_widths` (texto, lista separada por comas de enteros ordenados; default
  `320,768,1280`): anchos de las miniaturas a generar.

#### Scenario: Defaults presentes en una BD nueva
- **GIVEN** una base de datos recién migrada
- **WHEN** se leen las settings de la categoría `media`
- **THEN** `media.max_size_mb` vale `25`, `media.allowed_mime_types` incluye `image/jpeg` y
  `media.thumbnail_widths` vale `320,768,1280`.

#### Scenario: Valor inválido rechazado
- **GIVEN** la categoría `media`
- **WHEN** se envía `media.max_size_mb` no numérico o `media.thumbnail_widths` con un valor
  no entero o negativo
- **THEN** la actualización se rechaza con un error de validación y no se persiste.

### Requirement: Media Upload

El endpoint admin `POST /api/admin/media` SHALL aceptar `multipart/form-data` con un campo de
fichero y campos opcionales `alt_text` y `caption`. SHALL validar el tamaño contra
`media.max_size_mb` y el tipo MIME por **inspección del contenido** (no de la cabecera del
cliente) contra `media.allowed_mime_types`; SHALL generar un identificador (UUID v7), un nombre
de fichero seguro y una ruta `<yyyy>/<mm>/<uuid>.<ext>` dentro de `media_dir`; SHALL leer las
dimensiones de las imágenes y, para las imágenes, generar miniaturas según
`media.thumbnail_widths`; y SHALL persistir la fila en `media_files`. El endpoint SHALL estar
protegido por la autenticación de admin y responder `201` con el recurso creado.

#### Scenario: Subida válida de imagen
- **GIVEN** un fichero PNG válido por debajo del límite y con MIME permitido
- **WHEN** se hace `POST /api/admin/media` con el fichero y `alt_text`
- **THEN** responde `201`, se crea la fila en `media_files` con `mime_type=image/png`,
  `width`/`height` rellenos, y existen en disco el original y las miniaturas de cada ancho de
  `media.thumbnail_widths` (las mayores que el ancho original pueden omitirse).

#### Scenario: Fichero demasiado grande
- **GIVEN** `media.max_size_mb = 1`
- **WHEN** se sube un fichero de 2 MB
- **THEN** responde `413` (o `400`) con un código estable y no se escribe nada en `media_dir`
  ni en la BD.

#### Scenario: Tipo no permitido
- **GIVEN** `media.allowed_mime_types` sin `application/zip`
- **WHEN** se sube un fichero cuyo contenido es un ZIP aunque el cliente declare `image/png`
- **THEN** responde `400` con código estable y no se persiste.

#### Scenario: Deduplicación por contenido
- **GIVEN** un fichero ya subido (mismo `sha256`)
- **WHEN** se sube de nuevo el mismo contenido
- **THEN** no se crea una fila nueva ni se duplica el fichero; se devuelve el recurso existente.

#### Scenario: Sin autenticación
- **GIVEN** una petición sin cookie de sesión admin
- **WHEN** se llama a `POST /api/admin/media`
- **THEN** responde `401` y no se escribe nada.

### Requirement: Public Media Serving

La ruta pública `GET /media/{*path}` SHALL servir el fichero desde `media_dir` con
`Content-Type` derivado de la extensión, cabeceras de caché de larga duración (`Cache-Control`
inmutable y `ETag`/`Last-Modified`), y SHALL rechazar rutas con traversal (`..`, rutas
absolutas o segmentos vacíos) y ficheros inexistentes con `404`. La ruta SHALL quedar exenta de
la normalización de barra final (tiene extensión).

#### Scenario: Servir un fichero existente
- **GIVEN** un fichero subido en `media_dir/2026/12/<uuid>.png`
- **WHEN** se solicita `GET /media/2026/12/<uuid>.png`
- **THEN** responde `200` con `Content-Type: image/png` y cabeceras de caché.

#### Scenario: Path traversal
- **GIVEN** un fichero fuera de `media_dir`
- **WHEN** se solicita `GET /media/../../etc/passwd` (o variante codificada)
- **THEN** responde `404` y no se sirve ningún fichero fuera de `media_dir`.

#### Scenario: Fichero inexistente
- **GIVEN** una ruta bajo `/media/` que no existe
- **WHEN** se solicita
- **THEN** responde `404`.

### Requirement: Media Admin CRUD

El panel admin SHALL exponer: `GET /api/admin/media` (paginado con `limit`/`offset` y eco de
los valores efectivos, `limit<=0 → 20`, `offset<0 → 0`), `GET /api/admin/media/{id}`,
`PATCH /api/admin/media/{id}` (solo `alt_text`/`caption`) y `DELETE /api/admin/media/{id}`
(elimina el fichero, sus variantes y la fila). Todas SHALL estar protegidas por la
autenticación de admin y devolver URLs utilizables (`/media/...`) para el original y las
miniaturas.

#### Scenario: Listar media
- **GIVEN** varios ficheros subidos
- **WHEN** se llama `GET /api/admin/media`
- **THEN** devuelve `{items,total,limit,offset}` con `limit`/`offset` efectivos y cada item con
  su URL de original y variantes.

#### Scenario: Editar metadatos
- **GIVEN** un fichero existente
- **WHEN** se hace `PATCH /api/admin/media/{id}` con `alt_text` y `caption`
- **THEN** responde `200` y los metadatos quedan actualizados.

#### Scenario: Borrar media
- **GIVEN** un fichero existente con miniaturas
- **WHEN** se hace `DELETE /api/admin/media/{id}`
- **THEN** responde `204` (o `200`), la fila desaparece y el original y las variantes se
  eliminan del disco; los posts que lo referenciaban como destacada quedan con la referencia a
  `NULL`.

#### Scenario: Id inexistente
- **GIVEN** un id que no existe
- **WHEN** se hace `GET`/`PATCH`/`DELETE` sobre él
- **THEN** responde `404` con código estable.

### Requirement: Featured Image

Los posts SHALL admitir una imagen destacada (`posts.featured_media_id`, FK a `media_files`
con `ON DELETE SET NULL`), aceptada en crear/editar post (validando que el `media_id` existe),
expuesta en `AdminPostResponse` con su URL resuelta, y usada en el público como `og:image` y en
el JSON-LD cuando el post la tenga.

#### Scenario: Asignar destacada al crear
- **GIVEN** un media existente
- **WHEN** se crea un post con `featured_media_id` = ese media
- **THEN** el post persiste con la referencia y `AdminPostResponse` la devuelve con su URL.

#### Scenario: Media inexistente rechazado
- **GIVEN** un `featured_media_id` que no existe
- **WHEN** se crea/edita el post
- **THEN** responde `400`/`404` con código estable y no se persiste.

#### Scenario: Destacada en el público
- **GIVEN** un post publicado con imagen destacada
- **WHEN** se sirve su página pública
- **THEN** el HTML incluye `og:image` con la URL de la destacada (y el JSON-LD incluye `image`).

### Requirement: Admin Media UI

El panel admin SHALL ofrecer una página «Medios» para subir (drag & drop), listar con
miniaturas, editar `alt_text`/`caption`, borrar y copiar la URL de un fichero; SHALL permitir
insertar una imagen de la biblioteca en el editor de posts (añadiendo `![alt](/media/…)` en el
Markdown) y elegir la imagen destacada desde la biblioteca.

#### Scenario: Insertar imagen en el editor
- **GIVEN** el editor de un post abierto y un media en la biblioteca
- **WHEN** el usuario elige «Insertar imagen» y selecciona el media
- **THEN** el Markdown del post incorpora `![<alt>](/media/<ruta>)` en la posición del cursor.

#### Scenario: Elegir imagen destacada
- **GIVEN** el editor de un post abierto
- **WHEN** el usuario abre el selector de destacada y elige un media
- **THEN** el campo de imagen destacada queda con ese media y se envía al guardar.

#### Scenario: Subida desde la página de medios
- **GIVEN** la página «Medios»
- **WHEN** el usuario arrastra un fichero permitido
- **THEN** se sube (mostrando progreso/errores) y aparece en la rejilla al terminar.
