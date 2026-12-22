# Proposal

## Why

Las 10 plantillas públicas de Skribo están embebidas en el binario (`rust-embed`, contenedor inmutable): para retocar el HTML público hay que recompilar y redesplegar. El usuario quiere editarlas desde el panel `/admin`, con preview, historial y red de seguridad. Issue #69, plan `plans/PLAN-022.md`.

## What Changes

- **Almacén en BD**: migración `0006_templates.sql` con `templates(name PK allowlist, current_version_id, updated_at)` y `template_versions(id, template_name, version UNIQUE por plantilla, source, note, created_by, created_at)`. Sin fila = embebido vigente (no hay seed).
- **Motor recargable**: nuevo `TemplateStore` con `ArcSwap<Environment<'static>>` (patrón `SettingsStore`): carga embebidos + overrides de BD; un override inválido se descarta con warn y se usa el embebido (nunca impide arranque). `AppState.ui: Arc<Environment>` pasa a `Arc<TemplateStore>`; handlers renderizan con el entorno vigente. `build_environment()` se conserva como base embebida.
- **API admin** `/api/admin/templates` (tras `auth_middleware` OIDC): `GET /` (lista allowlist con estado), `GET /{name}`, `PUT /{name}` (valida entorno candidato completo antes de persistir; 400 con detalle MiniJinja si no compila), `POST /{name}/preview` (`{source, slug?}` → `{html}`, sin persistir), `GET /{name}/versions`, `POST /{name}/versions/{version}/restore`, `POST /{name}/reset` (publica el embebido como nueva versión, nota «reset al original»).
- **UI**: página `/admin/templates` (`Templates.tsx`) — lista de las 10 con badge modificada/original, editor, preview en vivo (iframe sandboxeado), errores inline, historial con restaurar, reset con confirmación, guard de cambios sin guardar (patrón `useBlocker` del editor de posts).
- **Allowlist cerrada**: solo las 10 embebidas (`404, base, chapter, detail, home, podcast, search, software, taxonomy, tutorial`); crear/borrar plantillas nuevas fuera de alcance.

## Impact

- Affected specs: nueva `templates`; modificadas: `public-ssr` (render usa TemplateStore), `database` (migración 0006), `admin-shell` (nueva ruta/página).
- Affected code: `src/public/templates.rs`, `src/web.rs` (`AppState`), `src/public/handlers.rs`, nuevo repo en `src/content/`, `src/api/templates.rs` + `admin_routes`, `admin-ui/src/pages/Templates.tsx` (+ test), `migrations/0006_templates.sql`.
- Fuera de alcance: edición de ficheros en disco, nuevas env `SKRIBO_*`, crear/borrar plantillas, publicación programada, diff visual.
