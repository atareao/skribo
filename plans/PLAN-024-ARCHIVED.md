# PLAN-024 — Plantillas ad-hoc: crear y borrar desde /admin/templates

- **Issue:** #73. Sigue a #69 (editor de plantillas) y #71 (template por post).
- **Rama:** `feature/custom-templates` desde `development`.
- **Motivación:** hoy la allowlist es cerrada (10 embebidas). El usuario quiere crear plantillas ad-hoc para un artículo/landing concreto y poder borrarlas; el botón Borrar solo para no-default.

## Estado actual verificado

- `TemplateStore` (src/public/templates.rs): embebidas rust-embed + overrides de BD; allowlist = nombres embebidos; rechazo 404 fuera de ella.
- BD: `templates(name PK, current_version_id, updated_at)` + `template_versions`. Sin fila para una embebida = se sirve la embebida.
- API `/api/admin/templates`: GET /, GET/PUT/preview/versions/restore/reset por nombre. Sin POST crear ni DELETE.
- `is_selectable_template` (posts): subconjunto fijo detail/podcast/software/tutorial/chapter.html.
- UI `Templates.tsx`: lista de 10 con badge modificada, editor por nombre, historial, reset. Botón «Nuevo» en Posts va a ruta de creación (`/posts/new`).

## Diseño

### Modelo/API

- Una plantilla ad-hoc es, simplemente, un `name` presente en BD **que no es embebido** (sin cambio de esquema; la primera versión nace en la creación). `is_default(name)` = nombre embebido (en TemplateAssets).
- **Nombre válido:** regex `^[a-z0-9]+(?:[-_][a-z0-9]+)*\.html$`, máx 80 chars, sin path separators ni `..`. Nombre embebido → 409 al crear (ya existe como default).
- `POST /api/admin/templates {name, source, note?}`: valida nombre, valida entorno candidato **incluyendo la nueva plantilla**, persiste v1 en transacción y reload. Duplicado (embebido o ya creado) → 409. Source inválido → 400 sin persistir.
- `DELETE /api/admin/templates/{name}`: si es embebido (default) → 403 (la UI además lo deshabilita). Si es ad-hoc: borra fila en `templates` y sus `template_versions` (vía FK cascade o delete explícito en tx) y reload; el nombre desaparece del entorno. Si un post la referenciaba, el render ya cae a `detail.html` con warn (comportamiento #71).
- PUT/preview/versions/restore funcionan igual para ad-hoc (PUT deja de exigir allowlist embebida: pasa a exigir "embebida O existente en BD"). `reset` en ad-hoc → 400 (no hay original embebido).
- Listado/detalle: añadir `is_default` (embebida) e `is_custom` (= !is_default) y `selectable` (ver abajo) para guiar la UI sin recalcular en cliente.

### TemplateStore + posts

- `load()`/`effective_sources` deben incluir las ad-hoc vigentes además de embebidas+overrides; una ad-hoc corrupta en BD se descarta igual que un override malo (warn + fuera del entorno; nunca error de arranque).
- Seleccionable en posts: subconjunto de detalle **o** plantilla ad-hoc existente. `is_selectable_template` pasa a necesitar el conjunto de nombres del store (o el repo expone `exists_custom(name)`); la validación REST/MCP de posts usa el mismo criterio. El campo `selectable` del listado refleja esto para que el selector del editor no hardcodee nombres.
- Frontend selector (PostEditor/TemplateSection): filtrar por `selectable == true` devuelto por la API (mantener conservación de selección guardada fuera del subconjunto, marcada «(guardada)»).

### UI (/admin/templates)

- Botón «Nueva» en cabecera (mismo patrón visual que Posts → `PlusOutlined`, texto «Nueva»): abre modal con campo Nombre (validación cliente del patrón + mensaje) → crea vía POST y carga esa plantilla en el editor con su source inicial.
- Acción Borrar por fila (y/o en cabecera del editor): `Popconfirm` «se eliminará…; los contenidos que la usen volverán a la plantilla por defecto». **Deshabilitado con tooltip «Plantilla por defecto» cuando `is_default`**. Tras borrar: recargar lista, quedarse sin selección si era la borrada.
- Reset al original: deshabilitado/oculto en ad-hoc.
- Badge en lista: distinguir «default» (embebida) vs «ad-hoc/custom» además de modificada.

### Tests (TDD)

Backend: crear ad-hoc OK (v1, aparece en lista con is_custom/selectable, renderiza vía preview y vía post que la usa); crear nombre inválido → 400; crear duplicado embebido → 409; crear duplicado ad-hoc → 409; DELETE ad-hoc → 404 después y preview/post caen a fallback; DELETE embebida → 403; reset ad-hoc → 400; PUT ad-hoc enexiste → 404 si no existe ni embebida ni creada. Frontend: botón Nueva abre modal y crea→carga editor; Borrar deshabilitado en default y operativo (con confirm) en ad-hoc; selector del editor ofrece la ad-hoc creada; badge custom visible.

## Tareas

1. [ ] OpenSpec `custom-templates` aprobado.
2. [ ] RED backend (crear/borrar/validaciones/selectable) + RED frontend (Nueva/Borrar/badge/selector).
3. [ ] GREEN: repo/API (POST/DELETE, campos), TemplateStore (carga ad-hoc, selectable), validación posts REST/MCP, UI Templates + selector.
4. [ ] Gates: cargo test/clippy/fmt (+mcp), vitest/tsc/lint/build.
5. [ ] Docs: actualizar docs/template-editor.md (crear/borrar ad-hoc) ; auditorías; archive; renombrar plan; PR.

## Fuera de alcance

- Renombrar plantillas, importar/exportar, versionado del schema de nombres ya creados, usar ad-hoc como home/search/taxonomy (solo detalle vía selector de post).
