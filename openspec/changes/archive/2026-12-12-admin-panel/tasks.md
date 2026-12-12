# Tasks Checklist (TDD)

## admin-shell
- [x] Investigar y fijar versión de react-router-dom compatible con React 19.
- [x] Implementar enrutamiento con react-router-dom.
- [x] Implementar layout responsivo (Drawer/Sider) con navegación.
- [x] Implementar guard de sesión usando AuthContext (redirigir a Login).
- [x] Implementar cliente API tipado con manejo de 401/403/5xx.
- [x] Ejecutar pruebas unitarias/integración (Vitest) para shell.

## admin-posts
- [x] Implementar listado con filtros (`post_type`, `status`), búsqueda y paginación.
- [x] Implementar editor de post (crear/editar) con campos requeridos.
- [x] Implementar previsualización de `content_md` (opcional).
- [x] Implementar manejo de metadatos 1:1 (podcast_episodes, software_profiles).
- [x] Implementar manejo de errores 409 (slug duplicado), 400, 404.
- [x] Ejecutar pruebas unitarias/integración (Vitest) para posts.

## admin-posts-metadata (backend)
- [x] Añadir struct de respuesta admin (p.ej. `AdminPostResponse`) que expanda `Post` con `podcast: Option<PodcastMeta>`, `software: Option<SoftwareMeta>` y `term_slugs: Vec<String>`, sin cambiar la serialización pública de `Post`.
- [x] Implementar en `src/content/db.rs` la lectura de metadatos 1:1 y de `term_slugs` asociados por `post_id`.
- [x] Cambiar `GET /api/admin/posts/{id}` para devolver `AdminPostResponse`.
- [x] Implementar sincronización de `term_slugs` en `update_post` (borrar asociaciones ausentes + insertar nuevas, ignorando slugs inexistentes).
- [x] Tests Rust: lectura de metadatos podcast/software, post sin metadatos, y sincronización de términos (añadir/quitar).
- [x] `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` en verde.

## admin-settings
- [x] Implementar formulario de settings basado en GET/PUT /api/admin/settings.
- [x] Implementar lógica de enmascaramiento de secretos (no enviar valor en claro si no tocado).
- [x] Implementar botones de prueba de integración (`/settings/test/*`) con feedback.
- [x] Ejecutar pruebas unitarias/integración (Vitest) para settings.

## Global Checks
- [x] Ejecutar `npx tsc --noEmit` (Type Check).
- [x] Ejecutar `npm run lint` (Linting).
- [x] Ejecutar `npx vitest run` (Test Suite).
- [x] Ejecutar `npm run build` (Build).
- [x] Ejecutar `cargo test` (Backend verification).

## admin-search-filters (backend)
- [x] Extender `SearchParams` (`src/api/posts.rs`) con `post_type: Option<String>` y `status: Option<String>`, validando ambos (inválidos → 400).
- [x] Extender `SearchPostsQuery` (`src/content/models.rs`) con `post_type: Option<PostType>` y `status: Option<PostStatus>`.
- [x] Aplicar los filtros en `search_posts` (`src/content/db.rs`) sobre el FTS, sin romper el ranking BM25 ni el `total`.
- [x] Tests de integración: búsqueda filtrada por `post_type`, por `status`, y `post_type` inválido → 400.
- [x] `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` en verde.
