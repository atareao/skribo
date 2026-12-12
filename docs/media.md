# Biblioteca de medios

## Qué es

Subida, almacenamiento, servido y gestión de ficheros de media (imágenes, audio, documentos)
del CMS, con generación de **miniaturas**, **deduplicación por contenido** e **imagen
destacada** para posts. Se gestiona desde el panel admin y se sirve públicamente bajo `/media/`.

## Ficheros implicados

- `src/media.rs` — núcleo: almacenamiento en `media_dir`, sniffing de MIME, `sha256` + dedup,
  dimensiones, miniaturas, resolución segura de rutas y borrado.
- `src/api/media.rs` — handlers admin: subida + CRUD.
- `src/api.rs` — registro de rutas (`admin_routes`) y `SettingMeta`/extracción de la categoría `media`.
- `src/public/handlers.rs` — servido público `GET /media/{*path}`.
- `src/config/settings.rs` — `MediaSettings` (categoría `media`).
- `src/content/models.rs`, `src/content/db.rs`, `src/api/posts.rs`, `src/public/{db,handlers,seo}.rs`,
  `templates/base.html` — imagen destacada del post y `og:image`/JSON-LD.
- `migrations/0002_media.sql` (`media_files`: `sha256`, `variants`), `migrations/0003_featured_media.sql`
  (`posts.featured_media_id`).
- `admin-ui/src/pages/Media.tsx` (biblioteca), `admin-ui/src/components/MediaPicker.tsx`
  (selector), `admin-ui/src/pages/PostEditor.tsx` (insertar imagen + destacada).

## Cómo funciona

### Almacenamiento y miniaturas
- Cada fichero se guarda como `<yyyy>/<mm>/<uuid-v7>.<ext>` dentro de `media_dir`
  (`SKRIBO_MEDIA_DIR`, default `./media`). **Nunca** se usa el nombre original en el sistema de
  ficheros.
- El tipo MIME se detecta por **magic bytes** (no por la cabecera del cliente) y se comprueba
  contra `media.allowed_mime_types`; las imágenes se decodifican de verdad (con `ImageReader` +
  `Limits`) antes de aceptarlas.
- **Dedup**: se calcula el `sha256`; si ya existe, se devuelve el recurso existente sin duplicar
  ficheros. La inserción es atómica (`INSERT ... ON CONFLICT(sha256) DO NOTHING RETURNING`) y los
  ficheros se escriben a temporales y se renombran tras confirmar la fila (sin huérfanos).
- **Miniaturas**: para imágenes se generan variantes redimensionadas (WebP, sin agrandar) para
  cada ancho de `media.thumbnail_widths`; la lista se persiste en `media_files.variants` (JSON).

### Endpoints admin (cookie `skribo_session`)
| Método | Ruta | Descripción |
|---|---|---|
| `POST` | `/api/admin/media` | Subida multipart (`file` + `alt_text?` + `caption?`) → `201`; `400`/`413`/`401` |
| `GET` | `/api/admin/media?limit=&offset=` | Listado paginado `{items,total,limit,offset}` |
| `GET` | `/api/admin/media/{id}` | Un recurso (`404` si no existe) |
| `PATCH` | `/api/admin/media/{id}` | Editar `alt_text`/`caption` |
| `DELETE` | `/api/admin/media/{id}` | Borra fichero + variantes + fila (`204`) |

Cada recurso expone la URL pública (`/media/...`) del original y de cada variante.

### Servido público
`GET /media/{*path}` sirve el fichero desde `media_dir` con `Content-Type` por extensión,
`Cache-Control: public, max-age=31536000, immutable`, `ETag`/`Last-Modified` (soporta `304` con
`If-None-Match`/`If-Modified-Since`), `X-Content-Type-Options: nosniff` y
`Content-Disposition: inline`. Rechaza path traversal y **symlinks que escapen** de `media_dir`
(404). La ruta tiene extensión, así que queda exenta de la normalización de barra final.

### Imagen destacada
`posts.featured_media_id` (FK a `media_files`, `ON DELETE SET NULL`) se acepta al crear/editar
post (se valida que el media existe), se expone en `AdminPostResponse` con su URL resuelta
(`featured_image_url`) y se usa como `og:image`/`twitter:image` y en el JSON-LD del detalle del
post.

### Panel admin
- **Medios** (`/admin/media`): subida drag & drop, rejilla con miniaturas, editar alt/caption,
  borrar y copiar URL.
- **Editor de posts**: botón «Insertar imagen» (añade `![alt](/media/…)` en la posición del
  cursor) y selector de imagen destacada.

## Variables / configuración

Settings en la tabla `settings` (recarga en caliente), categoría `media`:

| Clave | Tipo | Default | Notas |
|---|---|---|---|
| `media.max_size_mb` | entero > 0 | `25` | Tamaño máximo por fichero |
| `media.allowed_mime_types` | texto (CSV) | `image/jpeg,image/png,image/webp,image/gif,image/avif,audio/mpeg,audio/ogg,application/pdf` | Tipos permitidos (validados por contenido) |
| `media.thumbnail_widths` | texto (CSV de enteros > 0) | `320,768,1280` | Anchos de miniaturas |

La única env de arranque es `SKRIBO_MEDIA_DIR` (directorio de almacenamiento). No hay env nueva.

## Cómo habilitar / desplegar

- El directorio `media_dir` debe ser **persistente** (volumen en el contenedor inmutable).
- No requiere feature de compilación ni configuración adicional; funciona en el build por defecto.
- Los ficheros se sirven desde el propio binario (mismo listener), sin servidor estático externo.

## Decisiones

- **Dedup por `sha256`** con índice único parcial e inserción atómica: subir dos veces el mismo
  contenido no duplica ni ficheros ni filas.
- **Temp + rename** para evitar ficheros huérfanos ante fallos a mitad de subida.
- **Sniffing de contenido** (no confiar en el cliente) + decodificación real de imágenes con
  límites explícitos (anti "decompression bomb").
- **Servido en streaming** con `tokio::fs`/`ReaderStream`; I/O de disco fuera del runtime async
  donde aplica (`spawn_blocking` para decodificación/miniaturas).
- **Deps añadidas**: `image` (jpeg/png/webp/gif/avif), `sha2`, `httpdate`, `tokio-util` (io);
  `axum` con feature `multipart`. `image` con `avif` encarece el build por el codec.

## Follow-ups (no bloqueantes)

- Edición de imágenes (recorte/rotación) y transcodificación de vídeo.
- CDN/almacenamiento externo (S3).
- Tools MCP de media (fuera del alcance de la iteración de MCP).
- Test de integración dedicado para los límites de longitud de metadatos (`original_name`/`alt_text`/`caption`).
