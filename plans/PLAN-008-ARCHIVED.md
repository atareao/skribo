# PLAN-008 — Subida de media (Fase 5)

**Issue:** #25 · **OpenSpec change:** `media-library` · **Rama:** `feature/media-library`

## Objetivo
Dotar a Skribo de subida y gestión de media: almacenamiento en `media_dir` con miniaturas,
endpoint de subida admin, servido público `/media/*`, CRUD admin, imagen destacada en posts y
una biblioteca de medios en el panel con inserción en el editor.

## Alcance
- **Backend**: `src/media.rs` (almacenamiento + miniaturas + dedup), `src/api/media.rs` (CRUD +
  upload), `GET /media/{*path}` público, `MediaSettings` (`media.*`), `posts.featured_media_id`,
  nueva migración.
- **Frontend**: página «Medios», `MediaPicker`, integración en `PostEditor` (insertar imagen +
  destacada).

## Fuera de alcance
- Edición de imágenes (recorte/rotación), transcodificación de vídeo, CDN externo.
- Tools MCP de media.

## Tareas
Ver `openspec/changes/media-library/tasks.md`.

## Criterios de aceptación
- Subida validada (tamaño/MIME por sniffing), con miniaturas y dedup por `sha256`.
- `/media/*` sirve desde disco con caché y rechaza traversal; 404 si no existe.
- CRUD admin completo; borrado limpia disco y deja `NULL` las destacadas huérfanas.
- Imagen destacada en crear/editar, en `AdminPostResponse` y en el HTML público (`og:image`).
- Settings `media.*` con defaults y validación.
- Biblioteca + inserción en editor + selector de destacada funcionando.
- `cargo test` / clippy `-D warnings` / fmt verdes; frontend build/lint/vitest verdes.
- Auditorías `@rust-reviewer` y `@react-reviewer` APROBADAS.
