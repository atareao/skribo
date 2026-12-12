# Tasks Checklist (TDD)

## admin-shell
- [x] Investigar y fijar versión de react-router-dom compatible con React 19.
- [x] Implementar enrutamiento con react-router-dom.
- [x] Implementar layout responsivo (Drawer/Sider) con navegación.
- [x] Implementar guard de sesión usando AuthContext (redirigir a Login).
- [x] Implementar cliente API tipado con manejo de 401/403/5xx.
- [x] Ejecutar pruebas unitarias/integración (Vitest) para shell.

## admin-posts
- [ ] Implementar listado con filtros (`post_type`, `status`), búsqueda y paginación.
- [ ] Implementar editor de post (crear/editar) con campos requeridos.
- [ ] Implementar previsualización de `content_md` (opcional).
- [ ] Implementar manejo de metadatos 1:1 (podcast_episodes, software_profiles).
- [ ] Implementar manejo de errores 409 (slug duplicado), 400, 404.
- [ ] Ejecutar pruebas unitarias/integración (Vitest) para posts.

## admin-posts-metadata (backend)
- [ ] Añadir struct de respuesta admin (p.ej. `AdminPostResponse`) que expanda `Post` con `podcast: Option<PodcastMeta>`, `software: Option<SoftwareMeta>` y `term_slugs: Vec<String>`, sin cambiar la serialización pública de `Post`.
- [ ] Implementar en `src/content/db.rs` la lectura de metadatos 1:1 y de `term_slugs` asociados por `post_id`.
- [ ] Cambiar `GET /api/admin/posts/{id}` para devolver `AdminPostResponse`.
- [ ] Implementar sincronización de `term_slugs` en `update_post` (borrar asociaciones ausentes + insertar nuevas, ignorando slugs inexistentes).
- [ ] Tests Rust: lectura de metadatos podcast/software, post sin metadatos, y sincronización de términos (añadir/quitar).
- [ ] `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` en verde.

## admin-settings
- [ ] Implementar formulario de settings basado en GET/PUT /api/admin/settings.
- [ ] Implementar lógica de enmascaramiento de secretos (no enviar valor en claro si no tocado).
- [ ] Implementar botones de prueba de integración (`/settings/test/*`) con feedback.
- [ ] Ejecutar pruebas unitarias/integración (Vitest) para settings.

## Global Checks
- [ ] Ejecutar `npx tsc --noEmit` (Type Check).
- [ ] Ejecutar `npm run lint` (Linting).
- [ ] Ejecutar `npx vitest run` (Test Suite).
- [ ] Ejecutar `npm run build` (Build).
- [ ] Ejecutar `cargo test` (Backend verification).

## admin-search-filters (backend)
- [ ] Extender `SearchParams` (`src/api/posts.rs`) con `post_type: Option<String>` y `status: Option<String>`, validando ambos (inválidos → 400).
- [ ] Extender `SearchPostsQuery` (`src/content/models.rs`) con `post_type: Option<PostType>` y `status: Option<PostStatus>`.
- [ ] Aplicar los filtros en `search_posts` (`src/content/db.rs`) sobre el FTS, sin romper el ranking BM25 ni el `total`.
- [ ] Tests de integración: búsqueda filtrada por `post_type`, por `status`, y `post_type` inválido → 400.
- [ ] `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` en verde.
