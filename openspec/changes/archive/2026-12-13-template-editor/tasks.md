# Tasks

## 1. RED (backend)
- [x] 1.1 Tests `TemplateStore`: sin overrides = embebidos; override válido aplicado tras reload; override inválido en BD → fallback + warn sin error de arranque.
- [x] 1.2 Tests API: PUT inválido → 400 sin persistir; name ∉ allowlist → 404 (GET/PUT/preview/versions); preview no persiste; preview con slug real; versions/restore/reset con secuencia correcta.

## 2. RED (frontend)
- [x] 2.1 `Templates.test.tsx`: lista de 10 con badge; preview muestra HTML; 400 se muestra inline; restore/reset llaman a la API; guard dirty.

## 3. GREEN (backend)
- [x] 3.1 Migración `0006_templates.sql` (templates + template_versions).
- [x] 3.2 Repo en `src/content/` (read_pool lectura, write_pool escritura, validaciones allowlist/secuencia).
- [x] 3.3 `TemplateStore` (`ArcSwap<Environment>`), construcción con fallback; `AppState.ui` → `Arc<TemplateStore>`; adaptar handlers en `src/public/handlers.rs`.
- [x] 3.4 Endpoints en `src/api/templates.rs` + registro en `admin_routes`.

## 4. GREEN (frontend)
- [x] 4.1 `Templates.tsx`: lista, editor, preview (iframe sandboxeado), historial/restore, reset, errores inline, guard `useBlocker`; ruta y entrada en sidebar.

## 5. REFACTOR / gates
- [x] 5.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; `npx vitest run`, `npx tsc --noEmit`, `npm run lint`, `npm run build` (admin-ui).

## 6. Cierre
- [x] 6.1 `docs/template-editor.md`; auditoría `@rust-reviewer` + `@react-reviewer`; marcar tareas, archivar change, renombrar `plans/PLAN-022.md` → `PLAN-022-ARCHIVED.md`; PR a `development`.
