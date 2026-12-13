# Tasks

## 1. RED
- [x] 1.1 Backend: round-trip create→get con template_name; API 400 fuera de allowlist; render usa template_name válido; nombre no resoluble → fallback detail.html + warn; NULL sin cambio.
- [x] 1.2 Frontend: selector lista opciones del endpoint; guardar incluye template_name; draft restaura selección; «Automática» guarda null.

## 2. GREEN
- [x] 2.1 Migración `0007_post_template.sql`; `Post`/`NewPost.template_name`; persistencia create/update.
- [x] 2.2 Validación de allowlist en API de posts (400).
- [x] 2.3 Resolución en `detail_response` con fallback seguro.
- [x] 2.4 `TemplateSection.tsx` + tipo/draft/cliente en el editor.

## 3. REFACTOR / gates
- [x] 3.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; vitest/tsc/lint/build.

## 4. Cierre
- [x] 4.1 Docs (`docs/post-template.md` o sección en template-editor), auditorías rust/react reviewer, marcar tareas, archive change, renombrar `plans/PLAN-023.md` → `PLAN-023-ARCHIVED.md`, PR a `development`.
