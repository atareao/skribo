# Tasks

## 1. Esquema y modelo
- [ ] 1.1 Migración sqlx: añadir `posts.external_id TEXT` (nullable) e índice único parcial `WHERE external_id IS NOT NULL`; verificar con `cargo test` que las migraciones existentes y la nueva aplican en una BD limpia.
- [ ] 1.2 Añadir `external_id: Option<String>` al struct `Post` y al alta de posts (`src/content/models.rs`); verificar con un test unitario de round-trip de lectura.
- [ ] 1.3 Exponer/aceptar `external_id` en la capa de creación de posts sin romper la API admin existente; verificar que `cargo test` sigue verde.

## 2. Configuración y dependencias del importador
- [ ] 2.1 Añadir dependencias (parseo XML por streaming y conversión HTML→Markdown) a `Cargo.toml`; verificar que `cargo build` compila.
- [ ] 2.2 `src/import/mod.rs`: módulo con estructura, tipos de opciones (`ImportOptions`) y errores; verificar que `cargo build` compila.

## 3. Parseo WXR
- [ ] 3.1 Parser WXR streaming que extrae ítems (post_type, post_id, título, slug, fecha, estado, content, permalink, términos, adjuntos y `_thumbnail_id`); verificar con un test unitario sobre un fixture WXR pequeño.
- [ ] 3.2 Mapeo de `post_type` (post→post, page→page, `--map`, default post) y de estado (`publish`→published, resto→draft, trash/auto-draft/inherit omitidos); verificar con tests de mapeo.
- [ ] 3.3 Test de fixture: parseo de un WXR con 2 posts, 1 página, 1 adjunto y 2 términos; verificar conteos esperados.

## 4. Conversión de contenido
- [ ] 4.1 Conversión HTML→Markdown de `content:encoded` con limpieza de comentarios Gutenberg; verificar con test unitario (HTML de entrada → Markdown esperado).
- [ ] 4.2 Precompilar `content_html` reutilizando el pipeline de `src/markdown.rs`; verificar que un contenido con `<script>` queda saneado en `content_html`.

## 5. Persistencia de posts e idempotencia
- [ ] 5.1 Upsert de posts por `external_id` (`wp:<post_id>`): crear nuevo, detectar existente; verificar que una segunda pasada no duplica (`test` de import doble).
- [ ] 5.2 Colisión de `(post_type, slug)` con otro `external_id`: omitir sin sobrescribir y registrar motivo; verificar con test.
- [ ] 5.3 Escritura transaccional por lotes en `write_pool`; verificar con test de integración que un lote completo se persiste.

## 6. Medios
- [ ] 6.1 Resolver adjuntos en `--media-dir` por basename y almacenar con dedup `sha256` reutilizando la capa de `src/media.rs`; verificar con test (dos referencias al mismo fichero → una fila).
- [ ] 6.2 Resolver `_thumbnail_id` → `posts.featured_media_id`; verificar con test.
- [ ] 6.3 Adjunto ausente en disco: importar el post igualmente y registrar aviso; verificar con test.

## 7. Términos
- [ ] 7.1 Importar `category`→`category` y `post_tag`→`tag` con reutilización por slug; verificar con test (creación y reutilización).
- [ ] 7.2 Crear relaciones en `post_terms`; verificar con test que el post queda asociado a los términos esperados.

## 8. Redirecciones
- [ ] 8.1 Insertar `redirects` (301) cuando la ruta del permalink difiera de la canónica de skribo; verificar con test (crea fila correcta).
- [ ] 8.2 No insertar redirección cuando la ruta coincide y no sobrescribir una existente; verificar con dos tests.

## 9. Comando CLI y reporte
- [ ] 9.1 Subcomando `import wordpress` (clap) con `--input`, `--media-dir`, `--map`, `--dry-run`; verificar con test de parseo de argumentos y que `--input` inexistente sale con código != 0.
- [ ] 9.2 Implementar `--dry-run` (no escribe) y el reporte (contadores y motivos); verificar con test de que dry-run no altera el número de filas.
- [ ] 9.3 Registradores de error por ítem que no abortan la importación global; verificar con test (un ítem roto junto a válidos).

## 10. Integración, documentación y cierre
- [ ] 10.1 Fixture WXR de integración (posts, página, medio, términos) y test end-to-end que importa y comprueba URLs/búsqueda; verificar con `cargo test`.
- [ ] 10.2 `docs/wordpress-migrator.md` (qué es, ficheros implicados, cómo funciona, variables/opciones, cómo invocar, decisiones y follow-ups); verificar que los comandos documentados se ejecutan tal cual.
- [ ] 10.3 Gates finales: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` verdes.
