# PLAN-022 — Edición de templates públicos desde /admin (BD)

- **Issue:** #69 (https://github.com/atareao/skribo/issues/69) — "feat(templates): edición de plantillas públicas desde /admin (BD)", asignado al usuario.
- **Rama:** `feature/template-editor` desde `development` (PR a `development`).
- **Metodología:** SDD OpenSpec (change `template-editor` aprobado antes de código) + TDD Red→Green→Refactor. Al cerrar: `docs/template-editor.md`, marcar tareas, renombrar a `plans/PLAN-022-ARCHIVED.md`, archivar change en `openspec/specs/`.

## Objetivo

Permitir editar las 10 plantillas públicas de Skribo desde el panel `/admin`, persistidas en BD, con las plantillas embebidas `rust-embed` como **original/fallback inmutable**. Incluye preview en vivo, historial de versiones, validación de sintaxis y reset al original.

## Decisión de arquitectura (cerrada con el usuario)

**BD, no ficheros.** Coherente con el invariante del proyecto (cero ficheros de config; config en tabla `settings` recargable en caliente vía `ArcSwap`) y con el despliegue en contenedor inmutable (los `templates/` embebidos no son editables en runtime sin volumen). El embebido actúa de original y de red de seguridad: nunca se pierde.

## Estado actual verificado

- 10 plantillas en `templates/`: `404.html`, `base.html`, `chapter.html`, `detail.html`, `home.html`, `podcast.html`, `search.html`, `software.html`, `taxonomy.html`, `tutorial.html`.
- Carga: `src/public/templates.rs::build_environment()` — `Environment::new()` + `add_template_owned` por cada fichero `TemplateAssets` (rust-embed), autoescape HTML siempre. `render_template(env, name, ctx)` obtiene la plantilla y renderiza.
- Estado: `AppState.ui: Arc<Environment<'static>>` en `src/web.rs`, construido **una sola vez** en `AppState::new()`. Los handlers públicos (`src/public/handlers.rs`: home, detail ×3 post_types, software, tutorial, chapter, taxonomy, search ×2, 404) renderizan con `&state.ui`.
- Patrón a reutilizar: `SettingsStore` (`src/config/settings.rs`) — `ArcSwap<RuntimeConfig>`, `reload()` desde BD, escrituras por `write_pool` (máx. 1 conexión), lecturas por `read_pool` (16, read-only).
- Migraciones embebidas sqlx: últimas son `0001_init.sql` … `0005_post_seo.sql` → esta feature es `0006_*.sql`.
- API admin: `crate::api::admin_routes()` montado en `/api/admin` dentro del router admin protegido por `auth_middleware` (OIDC, cookie `skribo_session`, fail-closed) + `setup_wizard_middleware` (`src/web.rs`). Patrón CRUD a seguir: `src/api/redirects.rs` + `src/content/` (repo).
- UI admin: SPA React 19 en `admin-ui/src/pages/` (patrón: `Redirects.tsx` + `Redirects.test.tsx`), rutas en el router de la SPA, cliente API tipado existente.

## Diseño

### Modelo de datos (migración `0006_templates.sql`)

- `templates`: `name TEXT PRIMARY KEY` (solo allowlist = nombres embebidos), `current_version_id INTEGER NOT NULL REFERENCES template_versions(id)`, `updated_at TEXT/INTEGER NOT NULL` (mismo formato que el resto del esquema).
- `template_versions`: `id INTEGER PRIMARY KEY`, `template_name TEXT NOT NULL` (+ índice), `version INTEGER NOT NULL` (secuencia por plantilla, `UNIQUE(template_name, version)`), `source TEXT NOT NULL`, `note TEXT` (opcional), `created_by TEXT` (email de sesión, si resoluble), `created_at` NOT NULL.
- **Sin filas = plantilla embebida vigente.** Las 10 plantillas solo aparecen en BD cuando el usuario las edita/publica por primera vez. No hay seed: el "original" es siempre el embebido del binario.
- **Reset al original:** inserta una nueva versión cuyo `source` es el contenido embebido actual (trazable en historial) y la marca vigente. Alternativa aceptable en implementación: borrar override y volver a embebido — pero preferir nueva versión con nota "reset al original" para conservar historial completo. Decidir en el spec y testear lo decidido.

### Motor recargable (backend)

- Nuevo `TemplateStore` (análogo a `SettingsStore`) en `src/public/templates.rs` o módulo propio: `ArcSwap<Environment<'static>>` + pools.
  - `load()`: construye entorno = embebidos `TemplateAssets`; para cada template con override en BD, sustituye su source validándola en un entorno candidato. Si un override **no compila** (sintaxis o referencia rota detectable al parsear), se descarta, se loguea `warn!` y se usa el embebido. **Un template corrupto nunca impide el arranque ni rompe el sitio.**
  - `reload()`: recarga desde BD y swap atómico (llamado tras cada mutación desde `write_pool`).
  - `get()`: `Arc<Environment<'static>>` vigente para renderizar.
- `AppState.ui: Arc<Environment>` → `Arc<TemplateStore>`; `AppState::new` lo construye cargando BD (best-effort con fallback, sin `?` que tumbe el arranque por un override malo). Adaptar las ±10 llamadas `render_template(&state.ui, …)` en `src/public/handlers.rs` a `state.templates.get()` / firma equivalente.
- `build_environment()` se conserva como constructor base embebido y fuente del "original" (tests existentes de `base/home/detail` deben seguir verdes).

### API admin (`/api/admin/templates`, tras `auth_middleware`)

| Endpoint | Descripción |
|---|---|
| `GET /` | Lista de plantillas (allowlist): name, ¿override activo?, versión vigente, updated_at, ¿≠ original? |
| `GET /{name}` | Detalle: source vigente (BD o embebido), source original embebido, metadatos de versión. 404 si name ∉ allowlist. |
| `PUT /{name}` | Guarda nueva versión (borrador/publica según campo `publish` o basta "guardar = publicar tras validar" — decidir en spec; recomendado: guardar valida sintaxis y solo publica si valida). Valida antes de persistir: entorno candidato completo compila. 400 con detalle del error MiniJinja (línea/mensaje) si no. |
| `POST /{name}/preview` | Body `{source, slug?}` → renderiza el source dado (sin persistir) en entorno candidato (embebidos + ese source + overrides vigentes del resto). Contexto: fixture de ejemplo por plantilla **o** contexto real de un contenido si se pasa slug/id (para `detail.html` y afines). Devuelve `{html}` o error tipado con mensaje. |
| `GET /{name}/versions` | Historial (versión, autor, fecha, nota), sin source completo paginado o con él — decidir en spec. |
| `POST /{name}/versions/{version}/restore` | Publica una versión anterior como nueva versión vigente. |
| `POST /{name}/reset` | Publica el original embebido como versión vigente (nota "reset al original"). |

- Repo en `src/content/` (o módulo templates) siguiendo `redirects`: lecturas `read_pool`, escrituras `write_pool`, validaciones en repo (allowlist, secuencia de versión).
- Errores: reutilizar `AppError`/`AppResult` existentes; errores de validación → 400 con mensaje accionable para la UI.

### Validación (defensa en profundidad)

1. **Sintaxis:** construir entorno candidato con el source propuesto (`add_template_owned`); si falla el parse → 400, no se persiste nada.
2. **Referencias (`extends`/`include` a `base.html` roto, etc.):** el preview renderiza de verdad; publicar exige preview OK cuando hay contexto disponible. En `load()` de arranque, mismo criterio: entorno no compilable → fallback embebido + warn.
3. **Allowlist cerrada:** ningún name fuera de las 10 embebidas es editable/creable (no se pueden inventar plantillas nuevas en v1).

### UI admin (`admin-ui/src/pages/Templates.tsx` + test)

- Ruta `/admin/templates` (página completa, no modal: editor de código) en el menú/sidebar de `AdminLayout`, siguiendo el patrón de `Redirects.tsx`.
- Lista de las 10 plantillas con badge "modificada / original", versión y fecha.
- Editor: textarea/code editor simple (sin dependencia nueva salvo que el spec la justifique), con:
  - **Preview en vivo:** botón (y debounce opcional) → `POST preview`, iframe `srcDoc` sandboxeado.
  - **Validación:** errores 400 mostrados inline con el mensaje MiniJinja.
  - **Historial:** lista de versiones, ver source, **restaurar**.
  - **Reset al original** con confirmación.
  - Guard de navegación sin guardar (reutilizar `useBlocker`/patrón del editor de posts #63/#62).
- Mobile-first como el resto del panel (Drawer < 768px si aplica layout).

### Tests (TDD, escenarios Given/When/Then en el spec OpenSpec)

Backend (RED primero):
- `TemplateStore::load` sin overrides → entorno = embebidos (las 10 renderizan).
- Override válido en BD → se sirve el override tras `reload()` sin reiniciar.
- Override con sintaxis inválida en BD → arranque OK, fallback embebido, warn.
- `PUT` con source inválido → 400 y BD/entorno intactos.
- `PUT`/`restore`/`reset` correctos → nueva versión secuencial, entorno actualizado.
- name ∉ allowlist → 404 en GET/PUT/preview/versions.
- Preview no persiste nada; preview con source roto → error tipado, no 500.
- Tests de integración API siguiendo `tests/api_settings_test.rs` / redirects existentes.

Frontend:
- `Templates.test.tsx`: lista renderiza las 10; preview muestra HTML devuelto; error 400 se muestra; restaurar/reset llaman a la API; guard de dirty.

## Tareas (orden TDD)

1. [ ] OpenSpec change `template-editor`: proposal + specs (`templates` módulo) con contratos (tipos Rust/TS, endpoints) y escenarios BDD; aprobación explícita del usuario antes de código.
2. [ ] RED: tests backend del `TemplateStore` y de la API (allowlist, validación, fallback, versiones, reset, preview sin persistir).
3. [ ] RED: `Templates.test.tsx`.
4. [ ] GREEN backend: migración `0006`, repo, `TemplateStore` + `ArcSwap`, refactor `AppState.ui` y handlers, endpoints en `admin_routes`.
5. [ ] GREEN frontend: página, rutas, cliente API, preview/versiones/reset, guard dirty.
6. [ ] REFACTOR: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `tsc --noEmit`, lint admin-ui; suites completas verdes.
7. [ ] Docs: `docs/template-editor.md` (qué es, ficheros, cómo funciona, endpoints, validación/fallback, decisiones, follow-ups).
8. [ ] Cierre: marcar tareas, `openspec archive template-editor`, renombrar plan a `PLAN-022-ARCHIVED.md`, PR `feature/template-editor` → `development`.

## Riesgos / notas

- MiniJinja valida sintaxis al añadir al entorno, pero errores de render (variables ausentes en edge cases) solo aparecen al renderizar: por eso preview real + fallback en arranque son obligatorios, no opcionales.
- Editar `base.html` afecta a todas las plantillas que extienden de ella: el preview debe usar el entorno candidato completo, no la plantilla aislada.
- El "original embebido" cambia con cada release del binario: un reset tras actualizar el binario restaura la versión *nueva* del embebido (comportamiento correcto y a documentar).
- `content_html` se sigue insertando con `|safe` como hoy; el editor de templates es admin-only (tras `auth_middleware`), mismo nivel de confianza que el editor de posts.
- Fuera de alcance v1: crear/borrar plantillas nuevas, publicación programada, diff visual entre versiones, editor WYSIWYG.
- Dependabot (#32/#34/#35/#36) queda aparcado al final, como acordado en HANDOFF.
