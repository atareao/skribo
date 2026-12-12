# Tasks Checklist (TDD)

## Backend — almacenamiento + settings + subida + servido
- [ ] Migración `0002_media.sql`: `media_files` (+`sha256`, +`variants`) con índice único parcial por `sha256`; `posts.featured_media_id` (FK, `ON DELETE SET NULL`).
- [ ] `Cargo.toml`: axum `multipart`; crates `image`, `sha2`.
- [ ] `src/config/settings.rs`: `MediaSettings` (`max_size_mb`, `allowed_mime_types`, `thumbnail_widths`) en `RuntimeConfig` + `populate_config` + defaults; `src/api.rs`: meta/validación/extracción de la categoría `media`.
- [ ] `src/media.rs`: almacenamiento en `media_dir` (ruta `<yyyy>/<mm>/<uuid>.<ext>`), sniffing de MIME, `sha256` + dedup, lectura de dimensiones y generación de miniaturas.
- [ ] `POST /api/admin/media` (multipart): validación tamaño/MIME, persistencia, `201`; `413`/`400` con códigos estables; `401` sin sesión.
- [ ] `GET /media/{*path}` público: streaming desde disco, `Content-Type`, caché inmutable, `ETag`/`Last-Modified`, anti-traversal, `404`.
- [ ] Tests deterministas: subida válida (original + miniaturas en disco), demasiado grande, MIME no permitido, dedup, servido + traversal + inexistente, `401`.
- [ ] `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` verdes.

## Backend — CRUD admin + imagen destacada
- [ ] `src/api/media.rs`: `list` (paginado, eco de `limit`/`offset`), `get`, `patch` (alt/caption), `delete` (fichero + variantes + fila); registrar en `admin_routes`.
- [ ] `posts.featured_media_id`: aceptar en `NewPost`/crear/editar (validar existencia), exponer en `AdminPostResponse` con URL resuelta.
- [ ] Público: `og:image` + JSON-LD `image` desde la destacada.
- [ ] Tests: CRUD (incl. `404` id inexistente), borrado limpia disco y deja `NULL` en posts, destacada válida/inexistente, destacada en HTML público.
- [ ] Gates backend verdes.

## Frontend — biblioteca de medios
- [ ] Cliente API (`admin-ui/src/api/client.ts`) + tipos: `listMedia`, `uploadMedia`, `updateMedia`, `deleteMedia`.
- [ ] Página `Media.tsx` (ruta `/admin/media` + entrada de menú): subida drag&drop (con progreso/errores), rejilla con miniaturas, editar alt/caption, borrar, copiar URL.
- [ ] Tests de componente (`Media.test.tsx`).
- [ ] `npm run build` + lint + vitest verdes.

## Frontend — editor
- [ ] Componente `MediaPicker` (modal sobre la biblioteca).
- [ ] `PostEditor`: botón «Insertar imagen» (inserta `![alt](/media/…)` en el cursor) y selector de imagen destacada.
- [ ] Tests de componente (`PostEditor.test.tsx`).
- [ ] `npm run build` + lint + vitest verdes.

## Cierre
- [ ] `docs/media.md` (qué es, almacenamiento, endpoints, settings, build/despliegue).
- [ ] Actualizar `docs/admin-panel.md` y `docs/dynamic-config.md` (categoría `media`).
- [ ] Auditorías `@rust-reviewer` (backend) y `@react-reviewer` (frontend) APROBADAS.
- [ ] Archivar el change y consolidar la spec; PR a `development`.
