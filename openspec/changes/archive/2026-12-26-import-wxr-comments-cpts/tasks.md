# TDD Task Checklist: Import WXR Comments y CPTs con Nombres Reales

> Issue: #114 · Fecha: 2026-12-25  
> Contexto: El importador actual espera CPTs "chapter"/"aplicaciones" mas la BD usa "capitulo"/"aplicacion". Los `<wp:comment>` se omiten del WXR. La idempotencia no cubren comments.

## Phase 1 — Structs y Parsing (RED)

- [x] T1.1 Crear test en `tests/import_comments_test.rs` que verifica el parser reconoce `<wp:comment>` entries del WXR y populates `WxrItem.comments`.
- [x] T1.2 Ejecutar el test (RED): verificar que compile error `WxrItem.comments` campo no existe.
- [x] T1.3 Añadir el struct `WxrComment` en `src/import/mod.rs` o `src/import/wxr.rs` con campos:
  - `comment_id: String`
  - `post_id: String`
  - `author_name: String`
  - `author_email: Option<String>`
  - `author_url: Option<String>`
  - `content: String`
  - `parent_id: Option<String>`
  - `status: String`
  - `created_at: String`
- [x] T1.4 Extender el struct `WxrItem` (en `src/import/mod.rs`) con el campo `comments: Vec<WxrComment>`.
- [x] T1.5 Extender el struct `WxrItemBuilder` (en `src/import/wxr.rs`) con el campo `comments: Vec<WxrComment>`.
- [x] T1.6 Ejecutar el test (GREEN parcial): verificar que compile.

## Phase 2 — Parser de `<wp:comment>` (RED → GREEN)

- [x] T2.1 Crear test en `tests/import_comments_test.rs` que parsea un WXR sample con comments y verifica el fields del `WxrComment` structs.
- [x] T2.2 Ejecutar el test (RED): verificar que el parser omite los comments (no populate el campo).
- [x] T2.3 Modificar el parser `parse_wxr_reader()` en `src/import/wxr.rs` para reconocer `<wp:comment>` entries del XML:
  - Detectar el tag `<wp:comment>` (o `<comment>` si el namespace se omite).
  - Parsear los campos: `<wp:comment_id>`, `<wp:comment_post_id>`, `<wp:comment_author>`, `<wp:comment_author_email>`, `<wp:comment_author_url>`, `<wp:comment_content>`, `<wp:comment_parent_id>`, `<wp:comment_status>`, `<wp:comment_date>`.
  - Crear un `WxrComment` struct y append al `WxrItemBuilder.comments`.
- [x] T2.4 Ejecutar el test (GREEN): verificar que el parser populate los comments.
- [x] T2.5 Run `cargo clippy -- -D warnings` y `cargo fmt --check`.

## Phase 3 — Mapeo de CPTs con nombres reales (RED → GREEN)

- [x] T3.1 Crear test en `tests/import_cpts_test.rs` que verifica `series_for_item()` mapea `aplicacion` → serie `aplicaciones` (type `show`).
- [x] T3.2 Ejecutar el test (RED): verificar que `aplicacion` devuelve None o se cae al default.
- [x] T3.3 Modificar `series_for_item()` en `src/import/wxr.rs` para mapea `"aplicacion"` (singular) → `("aplicaciones", SeriesType::Show, "Aplicaciones")`.
- [x] T3.4 Ejecutar el test (GREEN).
- [x] T3.5 Crear test en `tests/import_cpts_test.rs` que verifica `capitulo` con `post_parent>0` devuelve None (el resolver posterior del lote).
- [x] T3.6 Ejecutar el test (RED).
- [x] T3.7 Modificar `series_for_item()` en `src/import/wxr.rs` para mapea `"capitulo"` (singular) → None (con comentario que el contexto del lote resolver el tutorial slug por parent_id).
- [x] T3.8 Ejecutar el test (GREEN).
- [x] T3.9 Run `cargo clippy -- -D warnings` y `cargo fmt --check`.

## Phase 4 — Resolver jerarquía capitulo → tutorial por slug (RED → GREEN)

- [x] T4.1 Crear test en `tests/import_cpts_test.rs` que verifica el resolver de `capitulo` con `post_parent=0` busca el tutorial por slug:
  - GIVEN: ítem WXR con `post_type=capitulo`, `post_name="cap-xyz-tutorial-abc"`, `post_parent=0`
  - WHEN: se importa
  - THEN: se busca el tutorial con slug que coincide el prefijo "cap-xyz-tutorial-abc" o "tutorial-abc"
- [x] T4.2 Ejecutar el test (RED): verificar que el resolver no existe.
- [x] T4.3 Añadir la function `resolve_capitulo_parent()` en `src/import/wxr.rs` o `src/import/mod.rs`:
  - Recibe el ítem `WxrItem` con `post_type=capitulo`, `post_parent=0`.
  - Extrae el slug del ítem (por `wp:post_name`).
  - Busca el tutorial cuyo slug coincide el prefijo del capitulo slug (o variantes).
  - Devolven el `post_id` del tutorial si se encuentra, None si no.
- [x] T4.4 Modificar `map_wxr_item_for_model_b()` en `src/import/mod.rs` para usar el resolver para los `capitulo` con `post_parent=0`:
  - Antes de mapear al episodio, verifica si `post_parent=0` y `post_type=capitulo`.
  - Si el resolver devuelve el tutorial `post_id`, se asigna el campo `parent_id` del ítem.
  - Posterior, se llama `series_for_item()` con el nuevo `parent_id` para derivar la serie.
- [x] T4.5 Ejecutar el test (GREEN).
- [x] T4.6 Run `cargo clippy -- -D warnings` y `cargo fmt --check`.

## Phase 5 — Persist comments (RED → GREEN)

- [x] T5.1 Crear test en `tests/import_comments_test.rs` que verifica la function `persist_comments()` insert comments en la tabla `comments`:
  - GIVEN: 3 WxrComments con post_ids指向 a episodios ya importados
  - WHEN: se llama `persist_comments()`
  - THEN: se crean 3 filas en `comments` con `episode_id` derivado, `status='approved'` para el que `wp:comment_status=approve`.
- [x] T5.2 Ejecutar el test (RED): verificar que `persist_comments()` no existe.
- [x] T5.3 Añadir la function `persist_comments()` en `src/import/persist.rs`:
  - Recibe `pool: &SqlitePool`, `comments: &[WxrComment]`, `episode_map: &HashMap<String, i64>` (wp:post_id → episode.id).
  - Por cada comment:
    - Resolven el `episode_id` por `episode_map[comment.post_id]`.
    - Si no existe, se omite el comment con error.
    - Verifica si existe el comment por `external_id` o por `(episode_id, author_name, created_at)`.
    - Si existe, se omite (idempotencia).
    - Se inserta en `comments` con todos los campos (sanitize el content si se necesita para `content_html`).
  - Devolven un reporte con `created` y `skipped` counters.
- [x] T5.4 Ejecutar el test (GREEN).
- [x] T5.5 Run `cargo clippy -- -D warnings` y `cargo fmt --check`.

## Phase 6 — Integrar en la import flow (run.rs)

- [x] T6.1 Modificar `src/import/run.rs` para invocar `persist_comments()` tras del persistencia del episodios:
  - Recolección el `episode_map` (wp:post_id → episode.id) del `persist_item()` returns.
  - Collect todos los comments del WXR items.
  - Llama `persist_comments()` con el map y los comments.
- [x] T6.2 Extender el `BatchReport` en `src/import/persist.rs` con:
  - `comments_created: usize`
  - `comments_skipped: usize`
  - `comments_errors: Vec<ItemError>`
- [x] T6.3 Modificar el reporte output en `src/import/run.rs` para mostrar los números de comments.
- [x] T6.4 Run `cargo test import` y verificar que pasa todos los tests.

## Phase 7 — Idempotencia verification (RED → GREEN)

- [x] T7.1 Crear test en `tests/import_idempotency_test.rs` que verifica la re-importación del mismo WXR:
  - GIVEN: un WXR se importa la primera vez.
  - WHEN: se reejecuta la importación.
  - THEN: no duplica episodios (se devolven `AlreadyImported` o similar).
  - AND: no duplica comments (se omite los comments ya existentes).
- [x] T7.2 Ejecutar el test (RED): verificar que la idempotencia no funciona para comments.
- [x] T7.3 Verificar que la function `persist_comments()` implement la idempotencia por `external_id` o por `(episode_id, author_name, created_at)`.
- [x] T7.4 Si la idempotencia no funciona, se corrige la function `persist_comments()` para buscar antes de insertar.
- [x] T7.5 Ejecutar el test (GREEN).

## Phase 8 — Real BD verification

- [x] T8.1 Ejecutar la importación del WXR real de atareao.es (con el BD sembrada con `SKRIBO_DB_PATH`).
- [x] T8.2 Verificar que los CPTs `aplicacion` y `capitulo` se mappen correctly (no cae al default `post`).
- [x] T8.3 Verificar que los `<wp:comment>` se parsean y persist:
  - Contar los comments en la tabla `comments` (espera los ~10098 approved del BD real).
  - Verificar que los trash comments (11 del BD real) se omitan.
- [x] T8.4 Ejecutar la segunda importación del mismo WXR:
  - Verificar que no duplica episodios (los 859 podcast ya importados no se dobles).
  - Verificar que no duplica comments.
- [x] T8.5 Run `cargo test` completa y verificar que no regresión.

## Phase 9 — Spec y doc

- [x] T9.1 Actualizar `openspec/specs/wordpress-migrator/spec.md` (si se necesita) con los nuevos requirements.
- [x] T9.2 Ejecutar `openspec validate --change import-wxr-comments-cpts` para verificar la estructura del change.
- [x] T9.3 Archivar el change con `openspec archive import-wxr-comments-cpts` al completar.
- [x] T9.4 Crear el issue #114 referencia en `docs/import-wxr-comments-cpts.md` (si se necesita un doc).