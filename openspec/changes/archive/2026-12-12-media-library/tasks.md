# Tasks Checklist (TDD)

## Backend — almacenamiento + settings + subida + servido
- [x] Migración `0002_media.sql`: `media_files` (+`sha256`, +`variants`) con índice único parcial por `sha256`; `posts.featured_media_id` (FK, `ON DELETE SET NULL`).
- [x] `Cargo.toml`: axum `multipart`; crates `image`, `sha2`.
- [x] `src/config/settings.rs`: `MediaSettings` (`max_size_mb`, `allowed_mime_types`, `thumbnail_widths`) en `RuntimeConfig` + `populate_config` + defaults; `src/api.rs`: meta/validación/extracción de la categoría `media`.
- [x] `src/media.rs`: almacenamiento en `media_dir` (ruta `<yyyy>/<mm>/<uuid>.<ext>`), sniffing de MIME, `sha256` + dedup, lectura de dimensiones y generación de miniaturas.
- [x] `POST /api/admin/media` (multipart): validación tamaño/MIME, persistencia, `201`; `413`/`400` con códigos estables; `401` sin sesión.
- [x] `GET /media/{*path}` público: streaming desde disco, `Content-Type`, caché inmutable, `ETag`/`Last-Modified`, anti-traversal, `404`.
- [x] Tests deterministas: subida válida (original + miniaturas en disco), demasiado grande, MIME no permitido, dedup, servido + traversal + inexistente, `401`.
- [x] `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` verdes.

## Backend — CRUD admin + imagen destacada
- [x] `src/api/media.rs`: `list` (paginado, eco de `limit`/`offset`), `get`, `patch` (alt/caption), `delete` (fichero + variantes + fila); registrar en `admin_routes`.
- [x] `posts.featured_media_id`: aceptar en `NewPost`/crear/editar (validar existencia), exponer en `AdminPostResponse` con URL resuelta.
- [x] Público: `og:image` + JSON-LD `image` desde la destacada.
- [x] Tests: CRUD (incl. `404` id inexistente), borrado limpia disco y deja `NULL` en posts, destacada válida/inexistente, destacada en HTML público.
- [x] Gates backend verdes.

## Frontend — biblioteca de medios
- [x] Cliente API (`admin-ui/src/api/client.ts`) + tipos: `listMedia`, `uploadMedia`, `updateMedia`, `deleteMedia`.
- [x] Página `Media.tsx` (ruta `/admin/media` + entrada de menú): subida drag&drop (con progreso/errores), rejilla con miniaturas, editar alt/caption, borrar, copiar URL.
- [x] Tests de componente (`Media.test.tsx`).
- [x] `npm run build` + lint + vitest verdes.

## Frontend — editor
- [x] Componente `MediaPicker` (modal sobre la biblioteca).
- [x] `PostEditor`: botón «Insertar imagen» (inserta `![alt](/media/…)` en el cursor) y selector de imagen destacada.
- [x] Tests de componente (`PostEditor.test.tsx`).
- [x] `npm run build` + lint + vitest verdes.

## Cierre
- [x] `docs/media.md` (qué es, almacenamiento, endpoints, settings, build/despliegue).
- [x] Actualizar `docs/admin-panel.md` y `docs/dynamic-config.md` (categoría `media`).
- [x] Auditorías `@rust-reviewer` (backend) y `@react-reviewer` (frontend) APROBADAS.
- [x] Archivar el change y consolidar la spec; PR a `development`.
