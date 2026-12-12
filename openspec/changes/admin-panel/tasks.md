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
