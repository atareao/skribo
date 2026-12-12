# Proposal: Biblioteca de medios (subida, miniaturas, imagen destacada)

## Why
Skribo declara `media_dir` (`SKRIBO_MEDIA_DIR`, default `./media`) en `src/config.rs` y la
migración inicial ya define la tabla `media_files`, pero **ningún código las usa**: no hay
forma de subir un fichero, servirlo ni asociarlo a un post. Sin subida de media, el CMS no
puede sustituir a WordPress (imágenes de artículos, portadas de podcast, imagen destacada
para SEO). Esta capability cierra ese hueco.

## What Changes
- **Almacenamiento** de ficheros en `media_dir` con nombres generados seguros
  (`<yyyy>/<mm>/<uuid-v7>.<ext>`), deduplicación por `sha256` (mismo contenido → misma fila).
- **Miniaturas**: al subir una imagen se generan variantes redimensionadas
  (`media.thumbnail_widths`, default `320,768,1280`), guardadas junto al original; la lista de
  variantes se persiste en la fila.
- **Subida admin** `POST /api/admin/media` (multipart): valida tamaño (`media.max_size_mb`) y
  tipo MIME por **sniffing del contenido** (no de la cabecera del cliente), lee dimensiones y
  persiste en `media_files`.
- **Servido público** `GET /media/{*path}` desde disco: `Content-Type` por extensión,
  `Cache-Control` inmutable (nombres con UUID), `ETag`/`Last-Modified`, rechazo de path
  traversal (404), 404 si no existe.
- **CRUD admin**: `GET /api/admin/media` (paginado), `GET/PATCH/DELETE /api/admin/media/{id}`
  (editar `alt_text`/`caption`; borrar fichero + variantes + fila).
- **Imagen destacada**: columna `posts.featured_media_id` (FK a `media_files`,
  `ON DELETE SET NULL`), aceptada en crear/editar post, expuesta en `AdminPostResponse` y usada
  como `og:image`/JSON-LD en el público.
- **Settings `media.*`** (categoría nueva, config en BD, hot-reload): `media.max_size_mb`,
  `media.allowed_mime_types`, `media.thumbnail_widths`.
- **Panel admin**: página «Medios» (subir/listar/editar/borrar/copiar URL), inserción de
  imágenes en el editor Markdown y selector de imagen destacada.

## Impact
- `Cargo.toml` (axum `multipart`; crates `image`/`sha2`), `migrations/` (nueva migración),
  `src/media.rs` (nuevo), `src/api/media.rs` (nuevo), `src/api.rs` (`admin_routes`),
  `src/public/handlers.rs` (`/media/*`), `src/config/settings.rs` (`MediaSettings`),
  `src/content/models.rs` (`featured_media_id`), `src/api/posts.rs`, plantillas públicas.
- `admin-ui/`: página `Media.tsx`, componente `MediaPicker`, cliente API, `PostEditor`.
- Sin cambios de contrato de URLs públicas existentes; `/media/*` es aditivo y con extensión
  (exento de la normalización 301).
- No-goals: edición de imágenes, transcodificación de vídeo, CDN; tools MCP de media.
