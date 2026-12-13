# Edición de plantillas públicas (`/admin/templates`)

Edición desde el panel admin de las 10 plantillas públicas de Skribo, persistidas en BD con las embebidas `rust-embed` como original/fallback. Issue #69 · Plan `plans/PLAN-022.md` · Change OpenSpec `template-editor`. Vistas propias por ruta (issue #75 · `plans/PLAN-025.md`).

## Qué es

Edición de las plantillas MiniJinja del sitio público sin recompilar el binario: listado, creación de plantillas ad-hoc y edición a página completa con preview en vivo, historial de versiones, validación de sintaxis/entorno y reset al original embebido. Un override corrupto nunca rompe el sitio: al arrancar/recargar se descarta con `warn!` y se sirve el embebido.

## Ficheros implicados

- `migrations/0006_templates.sql` — `templates` (vigente) + `template_versions` (historial por plantilla).
- `src/public/templates.rs` — `TemplateStore` (`ArcSwap<Environment>`, lock de mutación, validación de entorno candidato, fallback incremental); `build_environment()` sigue siendo la base embebida.
- `src/content/templates.rs` — repo (allowlist cerrada de las 10 embebidas; lecturas `read_pool`, escrituras `write_pool`).
- `src/api/templates.rs` — handlers admin; rutas en `admin_routes` bajo `/api/admin/templates`.
- `src/web.rs` / `src/main.rs` — `AppState.templates: Arc<TemplateStore>` (sustituye al `Arc<Environment>` fijo); `AppState::new` async carga overrides con fallback.
- `src/public/handlers.rs` — renderiza con `state.templates.get()` en cada request.
- `admin-ui/src/pages/Templates.tsx` (+ `.test.tsx`), `admin-ui/src/api/templates.ts`, `admin-ui/src/types/templates.ts`; ruta en `admin-ui/src/router.tsx` y entrada «Plantillas» en `AdminLayout`.

## Cómo funciona

1. Sin filas en BD, se sirve el embebido (comportamiento idéntico al anterior). Al publicar, se inserta una nueva versión (secuencia por plantilla) y el store recarga con swap atómico, sin reinicio.
2. **Validación:** antes de persistir (PUT, restore, reset) se construye el entorno candidato completo — embebidos + overrides vigentes + source propuesto — y solo se publica si compila (incluye resolución de `extends`/`include`). Si no compila: 400 con el detalle MiniJinja, sin persistir. Las mutaciones se serializan con un lock en el store y tras el reload se verifica que lo publicado quedó activo (409 si no).
3. **Preview:** `POST /{name}/preview` renderiza el source propuesto en el entorno candidato sin persistir. Con `slug` hidrata datos reales del contenido (metadatos podcast/software por `post_id`); capítulo→tutorial padre y taxonomía→término quedan como fixture en v1 (limitación conocida).
4. **Reset:** publica el source embebido *del binario actual* como nueva versión (nota «reset al original»); al actualizar el binario, el «original» es el nuevo embebido.
5. **Allowlist cerrada:** solo las 10 embebidas (`404, base, chapter, detail, home, podcast, search, software, taxonomy, tutorial`); cualquier otro nombre → 404. Crear/borrar plantillas nuevas no está soportado en v1.

## API

| Endpoint | Descripción |
|---|---|
| `GET /api/admin/templates` | Lista allowlist con `has_override`, `current_version`, `updated_at`, `is_modified` |
| `GET /api/admin/templates/{name}` | Detalle: `source` vigente, `original_source`, metadatos |
| `PUT /api/admin/templates/{name}` `{source, note?}` | Valida entorno candidato; publica nueva versión (400 si no compila) |
| `POST /api/admin/templates/{name}/preview` `{source, slug?}` | `{html}` sin persistir (400 tipado si no compila/renderiza) |
| `GET /api/admin/templates/{name}/versions` | Historial descendente (incluye `source`) |
| `POST /api/admin/templates/{name}/versions/{version}/restore` | Publica una versión anterior como nueva vigente, validando antes (400 si ya no compila) |
| `POST /api/admin/templates/{name}/reset` | Publica el embebido actual como nueva versión |

Todas bajo `auth_middleware` (OIDC). El cliente admin normaliza alias (`is_modified`, `current_version`, `original_source`) en `admin-ui/src/api/templates.ts`.

## UI

La edición usa vistas propias por ruta (issue #75, PLAN-025):

- **`/admin/templates` (lista):** muestra las 10 plantillas con badge original/modificada y acceso a crear/editar.
- **`/admin/templates/new` (creación):** formulario con nombre + source + guardar para crear una plantilla ad-hoc. No ofrece preview real hasta que la plantilla exista (aún no hay nombre persistido sobre el que renderizar).
- **`/admin/templates/:name` (edición, página completa):** editor de source, preview en iframe `sandbox=""` (`srcDoc`), errores 400 inline, historial con restaurar (confirmando descarte de cambios locales). Reset solo visible/operativo en plantillas default (embebidas); borrar solo en plantillas ad-hoc. Guarda cambios sin guardar con confirmación y bloqueo de navegación SPA (`useBlocker`, mismo patrón que el editor de posts).

## Decisiones

- **BD, no ficheros:** coherente con «cero ficheros de configuración» y el despliegue en contenedor inmutable; el embebido es el original/fallback inmutable.
- **Publicar = validar + persistir:** no hay estado borrador separado en v1; un source que no compila nunca llega a BD como vigente (incluye restore de históricos).
- **Serialización de mutaciones:** lock async en `TemplateStore` para validate+publish+reload atómicos a nivel lógico.
- **Rutas propias por vista (PLAN-025):** la lista, la creación y la edición dejan de compartir un único panel/modal y pasan a rutas dedicadas, lo que permite enlaces directos y un guard de navegación coherente por pantalla.

## Follow-ups

- **v2 (siguiente feature): campo `template` en el post + selector en el editor.** Hoy `post`/`page`/`note` comparten `detail.html` (p. ej. Contacto y Sobre mí no se pueden diferenciar). v2: migración en `posts`, validación API contra la allowlist/resolución por plantilla, y selector en `PostEditor`. Planificar como feature propia con su issue.
- Preview con contexto real completo para `chapter.html`/`taxonomy.html`.

## Plantillas ad-hoc (crear/borrar)

Las plantillas que no vienen embebidas en el binario se llaman ad-hoc. Se crean desde `/admin/templates/new` (botón «Nueva» en el listado) indicando nombre kebab `*.html` + source inicial, y se guardan sin preview real hasta que existen. Se borran desde la vista de edición `/admin/templates/:name` con la acción Borrar, deshabilitada en las embebidas (default). La API es `POST /api/admin/templates` (valida nombre, 409 si duplica embebida/existente, valida el entorno candidato completo antes de persistir la v1) y `DELETE /api/admin/templates/{name}` (403 en embebidas; en ad-hoc borra fila y versiones y recarga el store). El listado/detalle exponen `is_default`, `is_custom` y `selectable`; una ad-hoc existente es seleccionable en el selector «Plantilla» de un post (`docs/post-template.md`), y al borrarla los contenidos que la usaban vuelven a `detail.html` con `warn!`. `reset` en ad-hoc responde 400 (no hay original embebido). El store carga las ad-hoc junto a embebidas+overrides resolviendo dependencias entre ellas (una ad-hoc corrupta se descarta con warn, nunca rompe el arranque).