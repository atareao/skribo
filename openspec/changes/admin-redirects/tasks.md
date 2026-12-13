# Tasks

## 1. RED — tests que fijan el comportamiento
- [ ] 1.1 Rust (`tests/redirects_test.rs`): tests de validación `is_safe_redirect_target` (paths externos, protocol-relative, self-loop, CR/LF, percent-encoded), `is_self_loop`, `status_from_code`; y tests de integración API (crear/listar/actualizar/borrar + validaciones 400). `cargo test` → RED.
- [ ] 1.2 Frontend (`admin-ui/src/pages/Redirects.test.tsx`): render tabla, form crear/editar, validación cliente, envío payload, error 400 mostrado, eliminar con confirmación. `npx vitest run` → RED.

## 2. GREEN — implementación mínima
- [ ] 2.1 `src/content/models.rs`: structs `Redirect`, `NewRedirect` (+ serde).
- [ ] 2.2 `src/content/db.rs`: CRUD redirects (queries parametrizadas, `read_pool`/`write_pool`).
- [ ] 2.3 `src/api/redirects.rs`: handlers `list_redirects`, `create_redirect`, `get_redirect`, `update_redirect`, `delete_redirect` (validaciones con `is_safe_redirect_target`, `is_self_loop` reutilizadas o duplicadas mínimamente).
- [ ] 2.4 `src/api.rs` + `src/web.rs`: registro `admin_routes` → `/api/admin/redirects`.
- [ ] 2.5 `admin-ui/src/pages/Redirects.tsx`: tabla (antd `Table` + `Pagination`), `FormField` para inputs, `Select` status_code, `Button` crear/editar/eliminar, `Modal` confirmación, `Message`/`notification` feedback.
- [ ] 2.6 `admin-ui/src/App.tsx`: ruta `/admin/redirects` (lazy).
- [ ] 2.7 `admin-ui/src/components/AdminLayout.tsx`: item menú "Redirecciones" (icono `SwapOutlined` o similar).
- [ ] 2.8 Gates: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run`, `npx tsc --noEmit`, `npm run lint`, `npm run build` → verdes.

## 3. REFACTOR — limpieza
- [ ] 3.1 Extraer validaciones de path a módulo compartido (`src/public/redirects.rs` ya las tiene; reutilizar vía `pub` o mover a `src/validation.rs`).
- [ ] 3.2 UI: consistencia con `Posts.tsx`/`Media.tsx` (patrón tabla + modal form).

## 4. Cierre
- [ ] 4.1 Auditoría `@rust-reviewer` + `@react-reviewer`; resolver hallazgos.
- [ ] 4.2 `docs/redirects.md`.
- [ ] 4.3 `openspec validate admin-redirects` y `openspec archive admin-redirects`.
