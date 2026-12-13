# Tasks

## 1. RED — tests que fijan el comportamiento
- [ ] 1.1 Rust (`src/content/db.rs` o `tests/`): tests de mapeo fila↔struct y de persistencia de campos SEO (defaults nulos; ida y vuelta).
- [ ] 1.2 Rust (`src/public/`): tests de **precedencia** en el render (override → derivado) para title, description, canonical, og:* y `og:image`; y de `<meta name="robots">` solo con `noindex`. Verificar retrocompatibilidad (sin overrides = salida actual).
- [ ] 1.3 Frontend (`admin-ui/src/pages/PostEditor.test.tsx`): sección SEO — render, precarga, envío en payload, contador, selección OG. `npx vitest run` → RED.

## 2. GREEN — implementación mínima
- [ ] 2.1 Migración `migrations/0005_post_seo.sql` (columnas opcionales + FK `og_image_id`).
- [ ] 2.2 `src/content/models.rs`: campos en `Post`/`NewPost` (+ helpers de precedencia).
- [ ] 2.3 `src/content/db.rs`: `POST_COLUMNS`, `row_to_post`, `create_post`, `update_post`.
- [ ] 2.4 `src/api/posts.rs`: aceptar/devolver campos SEO.
- [ ] 2.5 `src/public/handlers.rs` + `templates/base.html`: precedencia y `robots` meta; `og:image` desde `og_image_id`.
- [ ] 2.6 `admin-ui`: sección SEO en `PostEditor.tsx` + tipos en `types/content.ts`.
- [ ] 2.7 Gates: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx vitest run`, `npx tsc --noEmit`, `npm run lint`.

## 3. REFACTOR — limpieza
- [ ] 3.1 Extraer la lógica de precedencia SEO a un módulo/helper único; sin duplicar ramas.

## 4. Cierre
- [ ] 4.1 Auditoría `@rust-reviewer` (backend) y `@react-reviewer` (frontend); resolver hallazgos.
- [ ] 4.2 `docs/seo.md`.
- [ ] 4.3 `openspec validate post-seo-fields` y `openspec archive post-seo-fields`.
