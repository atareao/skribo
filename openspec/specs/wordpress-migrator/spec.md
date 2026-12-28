# wordpress-migrator Specification

## Purpose
Importar el contenido de una instalación WordPress (export WXR + carpeta de medios) hacia skribo preservando slugs, URLs y taxonomías, de forma idempotente y reutilizando el pipeline de contenido existente.

## Requirements

### Requirement: Comando de importación
El sistema SHALL exponer un subcomando `skribo import wordpress` con las opciones `--input <ruta>` (fichero WXR o directorio), `--media-dir <ruta>` (opcional), `--map <ruta>` (opcional, JSON de mapeo de tipos) y `--dry-run` (opcional). SHALL ser independiente del subcomando `migrate` (que evoluciona el esquema).

#### Scenario: Importación en modo dry-run
- **GIVEN** una base de datos con contenido existente
- **WHEN** se ejecuta `skribo import wordpress --input export.xml --dry-run`
- **THEN** se imprime el reporte con los conteos y el número de filas de `posts` en la base de datos no cambia

#### Scenario: Fichero de entrada inexistente
- **GIVEN** una ruta de `--input` que no existe
- **WHEN** se ejecuta el comando
- **THEN** termina con código de salida distinto de cero y un mensaje de error, sin modificar la base de datos

### Requirement: Parseo de WXR y mapeo de ítems
El sistema SHALL parsear un export WXR y mapear cada `<item>` al `post_type` de skribo correspondiente (`post`→`post`, `page`→`page`, otros según `--map` y por defecto `post`). SHALL preservar el título, el slug (`wp:post_name`), la fecha de publicación (`wp:post_date`) y el estado. El estado de WordPress SHALL mapearse así: `publish`→`published`, `draft`/`pending`/`future`/`private`→`draft`; los ítems con estado `trash`, `auto-draft` o `inherit` SHALL omitirse.

#### Scenario: Post mapeado con su estado y fecha
- **GIVEN** un `<item>` WXR con `wp:post_type=post`, `wp:status=publish` y `wp:post_date` de 2019
- **WHEN** se importa
- **THEN** se crea una fila en `posts` con `post_type='post'`, `status='published'` y `published_at` correspondiente a esa fecha

#### Scenario: Custom post type con mapa explícito
- **GIVEN** un `<item>` con `wp:post_type=portfolio` y un `--map` que asigna `portfolio`→`page`
- **WHEN** se importa
- **THEN** se crea una fila con `post_type='page'`

#### Scenario: Ítems en papelera omitidos
- **GIVEN** un `<item>` con `wp:status=trash`
- **WHEN** se importa
- **THEN** no se crea ninguna fila para ese ítem y se cuenta como omitido en el reporte

### Requirement: Conversión de contenido y precompilación HTML
El sistema SHALL convertir el HTML de `content:encoded` a Markdown y almacenarlo en `content_md`, y SHALL precompilar `content_html` mediante el pipeline de Markdown de skribo. Los comentarios de bloque de Gutenberg SHALL eliminarse. El HTML activo o peligroso SHALL sanearse.

#### Scenario: Contenido convertido y precompilado
- **GIVEN** un `<item>` cuyo `content:encoded` es HTML con párrafos y un encabezado
- **WHEN** se importa
- **THEN** `content_md` contiene Markdown equivalente y `content_html` contiene HTML ya renderizado y saneado (no vacío, sin etiquetas `script`)

#### Scenario: HTML peligroso saneado
- **GIVEN** un `<item>` cuyo contenido incluye un `<script>` y un `onerror`
- **WHEN** se importa
- **THEN** `content_html` no contiene `<script>` ni atributos de evento

### Requirement: Preservación de slugs y redirecciones
El sistema SHALL importar cada ítem con su slug de origen (`wp:post_name`). Cuando la ruta pública canónica de skribo difiera del permalink de WordPress (`<link>`), SHALL insertar una fila en `redirects` con `from_path` igual a la ruta del permalink sin host, `to_path` igual a la ruta canónica de skribo y `status_code` 301. SHALL NOT sobrescribir una redirección existente para el mismo `from_path`.

#### Scenario: Ruta coincidente no genera redirección
- **GIVEN** un ítem cuyo permalink de WordPress coincide con su ruta canónica en skribo
- **WHEN** se importa
- **THEN** no se inserta ninguna fila en `redirects` para ese ítem

#### Scenario: Ruta distinta genera un 301
- **GIVEN** un ítem cuyo permalink es `/2020/03/mi-post/` y cuya ruta canónica en skribo es `/blog/mi-post/`
- **WHEN** se importa
- **THEN** existe una fila en `redirects` con `from_path='/2020/03/mi-post/'`, `to_path='/blog/mi-post/'` y `status_code=301`

#### Scenario: Redirección preexistente no se sobrescribe
- **GIVEN** una fila existente en `redirects` para `from_path='/2020/03/mi-post/'`
- **WHEN** se importa un ítem cuya ruta antigua es esa
- **THEN** la fila existente conserva su `to_path` y `status_code`

#### Scenario: Colisión de slug no sobrescribe
- **GIVEN** un ítem cuyo `(post_type, slug)` ya existe en `posts` con otro `external_id`
- **WHEN** se importa
- **THEN** no se modifica la fila existente y el ítem se cuenta como omitido con motivo

### Requirement: Importación de medios
El sistema SHALL importar los adjuntos referenciados desde `--media-dir` hacia el almacenamiento de medios de skribo, deduplicando por `sha256` (mismo contenido → una única fila en `media_files`). SHALL resolver la imagen destacada de un post a partir de `_thumbnail_id` cuando el adjunto esté disponible.

#### Scenario: Adjunto importado y deduplicado
- **GIVEN** un adjunto presente en `--media-dir` y dos ítems WXR que lo referencian
- **WHEN** se importa
- **THEN** existe una única fila en `media_files` para su `sha256` y el fichero está almacenado en el directorio de medios

#### Scenario: Imagen destacada resuelta
- **GIVEN** un post con `_thumbnail_id` que apunta a un adjunto importado
- **WHEN** se importa
- **THEN** `posts.featured_media_id` del post apunta al `media_files` correspondiente

#### Scenario: Adjunto ausente en disco
- **GIVEN** un adjunto referenciado por el WXR que no existe en `--media-dir`
- **WHEN** se importa
- **THEN** el post se importa igualmente y el reporte lista el adjunto ausente

### Requirement: Importación de términos y relaciones
El sistema SHALL importar los términos de WordPress aplicando el mapeo de taxonomías (`category`→`category`, `post_tag`→`tag`) y SHALL crear las relaciones correspondientes en `post_terms`. Los términos ya existentes SHALL reutilizarse por slug en lugar de duplicarse.

#### Scenario: Categoría y etiqueta creadas y asociadas
- **GIVEN** un post con una categoría y una etiqueta nuevas
- **WHEN** se importa
- **THEN** existe un término de taxonomía `category` y otro `tag` en `terms`, y las filas correspondientes en `post_terms` relacionan el post con ambos

#### Scenario: Término reutilizado
- **GIVEN** la taxonomía `category` ya contiene un término con el slug objetivo
- **WHEN** se importa un post asociado a ese slug
- **THEN** no se crea un término duplicado y se reutiliza el existente

### Requirement: Idempotencia
El sistema SHALL asignar a cada post importado un `posts.external_id` con el formato `wp:<post_id>` e imponer unicidad sobre él. Una segunda ejecución sobre el mismo export SHALL NOT crear duplicados.

#### Scenario: Reejecución sin duplicados
- **GIVEN** un export ya importado por completo
- **WHEN** se ejecuta la importación de nuevo
- **THEN** el número de filas de `posts` y de `media_files` no aumenta por los ítems ya importados

#### Scenario: Ítem previamente importado identificado
- **GIVEN** un ítem cuyo `external_id` `wp:<post_id>` ya existe
- **WHEN** se importa
- **THEN** se detecta como ya importado y no se duplica

### Requirement: Indexación de búsqueda
El sistema SHALL dejar disponible en FTS5 (`posts_fts`) el contenido de los posts importados, de modo que sean localizables por búsqueda de texto.

#### Scenario: Post importado localizable por búsqueda
- **GIVEN** un post importado cuyo título contiene un término único
- **WHEN** se ejecuta una búsqueda por ese término
- **THEN** el post aparece entre los resultados

### Requirement: Reporte de importación
El sistema SHALL emitir al finalizar un reporte con el número de posts importados, medios importados, términos creados, redirecciones creadas, ítems omitidos (con motivo) y errores. El fallo de un ítem aislado SHALL registrarse en el reporte y NOT SHALL abortar la importación del resto.

#### Scenario: Conteos en el reporte
- **GIVEN** un export con varios ítems, algunos omitidos
- **WHEN** se importa
- **THEN** el reporte muestra los conteos por categoría y el motivo de cada omisión

#### Scenario: Error de un ítem no aborta el resto
- **GIVEN** un export donde un ítem provoca un error aislado y el resto son válidos
- **WHEN** se importa
- **THEN** los ítems válidos se importan y el error aparece en el reporte

### Requirement: Mapeo de WXR al Modelo B
El importador SHALL mapear cada `wp:post_type` a una serie (contenedor) y/o a episodios, y NO SHALL escribir en la tabla `posts` ni en `podcast_episodes`/`software_profiles`. Reglas:

- `post` → episodios de la serie `blog` (type `post`).
- `page` → tabla `pages`.
- `podcast` (CPT) → serie `podcast` (type `podcast`); cada ítem → episodio con `meta.audio`.
- `tutorial` (CPT) → **una serie por tutorial** (type `show`); cada `capitulo` hijo → episodio de esa serie.
- `software` (CPT) → serie `software` (type `show`); cada ítem → episodio.
- `aplicacion` (CPT) → serie `aplicaciones` (type `show`); cada ítem → episodio.
- CPT desconocido → serie con `slug = wp:post_type` (type `post`); cada ítem → episodio.
- `attachment` → `media_files`; `trash`/`auto-draft`/`inherit` → omitidos.

El estado de WordPress SHALL mapearse (`publish`→`published`; `draft`/`pending`→`draft`; `future`/`private`→`scheduled`).

#### Scenario: Mapeo de CPT `aplicacion` a serie aplicaciones
- **GIVEN** un ítem WXR con `wp:post_type=aplicacion`
- **WHEN** se importa
- **THEN** se crea/usa la serie `aplicaciones` (type `show`)
- **AND** se crea un episodio en esa serie

#### Scenario: Mapeo de CPT `capitulo` al episodio del tutorial padre
- **GIVEN** un ítem WXR con `wp:post_type=capitulo` y `wp:post_parent` apuntando a un tutorial
- **WHEN** se importa
- **THEN** se crea un episodio en la serie del tutorial padre
- **AND** `episode_id` referencia el episodio del tutorial

#### Scenario: Resolver jerarquía `capitulo` con `post_parent=0` por slug
- **GIVEN** un ítem WXR con `wp:post_type=capitulo` y `wp:post_parent=0`
- **WHEN** se importa
- **THEN** el sistema busca el tutorial padre por slug (del campo `wp:post_name` o derivado)
- **AND** si se encuentra, se crea el episodio en la serie del tutorial
- **AND** si no se encuentra, se omite el ítem con motivo "capitulo sin tutorial padre resuelto"

### Requirement: Parsear `<wp:comment>` del WXR
El importador SHALL parsear los `<wp:comment>` entries del WXR y persist them en la tabla `comments`. Cada comment tiene:
- `wp:comment_id` (external_id original)
- `wp:comment_post_id` (FK al ítem, para derivar el episodio)
- `wp:comment_author`, `wp:comment_author_email`, `wp:comment_author_url`
- `wp:comment_content` (Markdown o HTML)
- `wp:comment_parent_id` (para hilos, FK al otro comment)
- `wp:comment_status` (`approve`/`pending`/`spam`/`trash`)
- `wp:comment_date` (timestamp)

Reglas:
- `wp:comment_status=approve` → `comments.status = 'approved'`, se persiste.
- `wp:comment_status=pending` → `comments.status = 'pending'`, se persiste.
- `wp:comment_status=spam` → `comments.status = 'spam'`, se persiste.
- `wp:comment_status=trash` → se omite, no persiste.
- `wp:comment_parent_id` → si > 0, se usa como `comments.parent_id` (hilos).
- El `episode_id` se deriva del `wp:comment_post_id`: busca el episodio con `external_id = wp:<wp:comment_post_id>`.
- Idempotencia por `external_id = wp:<wp:comment_id>` (si se expone) o por `(episode_id, author_name, created_at)` si no.

#### Scenario: Parsear e persist un comment approved
- **GIVEN** un WXR con un `<wp:comment>` con `status=approve`
- **WHEN** se importa
- **THEN** se crea una fila en `comments` con `status='approved'`, `episode_id` derivado del post_id del ítem commentado
- **AND** el `external_id` se almacena por `wp:<comment_id>` (si se expone un campo para eso)

#### Scenario: Omiter un comment trash
- **GIVEN** un WXR con un `<wp:comment>` con `status=trash`
- **WHEN** se importa
- **THEN** se omite el comment, no crea fila en `comments`

#### Scenario: Hilos con `comment_parent_id`
- **GIVEN** un WXR con un `<wp:comment>` con `comment_parent_id=42`
- **WHEN** se importa
- **AND** el comment con id 42 ya persistido
- **THEN** se crea una fila en `comments` con `parent_id=42` (hilo)

### Requirement: Idempotencia al reimportar
El importador SHALL no duplicar episodios ni comentarios al reejecutar la importación del mismo WXR.

**Episodios:** por `(series_id, slug)` ya resuelve por `AlreadyImported` en `persist.rs::persist_item()`; se omite la inserción si la combinación existe.

**Comentarios:** por `external_id = wp:<comment_id>` si se expone, o por `(episode_id, author_name, created_at)` si no. Antes de insertar un comment, se busca si existe con el mismo `episode_id`, `author_name`, `created_at` (o `external_id` si se tiene); si existe, se omite (no duplicar).

#### Scenario: Reimportar un WXR con episodios ya importados
- **GIVEN** un WXR con ítems con slugs ya existentes en `episodes`
- **WHEN** se reejecuta la importación
- **THEN** se omite los episodios (se devolven `AlreadyImported`)
- **AND** no crea dobles

#### Scenario: Reimportar un WXR con comentarios ya importados
- **GIVEN** un WXR con comments con `comment_id` ya existentes en `comments` (por `external_id` o por match `episode_id`+`author_name`+`created_at`)
- **WHEN** se reejecuta la importación
- **THEN** se omite los comentarios
- **AND** no crea dobles

### Requirement: Reporte extens con comments
El `BatchReport` del `src/import/persist.rs` SHALL extender con:
- `comments_created: usize` (número de comments nuevos insertados)
- `comments_skipped: usize` (número de comments omitidos, trash o ya existentes)
- `comments_errors: Vec<ItemError>` (errores por comment, si conversion o insert falla)

El reporte se muestra al final del import (en `run.rs`) el números:
```
Importación completa:
- Episodios creados: N
- Episodios ya importados: M
- Episodios omitidos: K
- Comentarios creados: C
- Comentarios omitidos: D
- Comentarios con error: E
```

#### Scenario: Reporte con comentarios
- **WHEN** termina una importación con 50 episodios nuevos y 100 comments
- **THEN** el `BatchReport` devolven:
  - `created = 50`
  - `comments_created = 100`
  - `comments_skipped = 0` (si no hay trash ni dobles)

### Requirement: Struct WxrComment para parsear comments
El sistema SHALL definir el struct `WxrComment` en `src/import/mod.rs` o `src/import/wxr.rs`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrComment {
    pub comment_id: String,           // wp:comment_id
    pub post_id: String,              // wp:comment_post_id (FK al ítem)
    pub author_name: String,          // wp:comment_author
    pub author_email: Option<String>, // wp:comment_author_email
    pub author_url: Option<String>,   // wp:comment_author_url
    pub content: String,              // wp:comment_content
    pub parent_id: Option<String>,    // wp:comment_parent_id
    pub status: String,               // wp:comment_status (approve/pending/spam/trash)
    pub created_at: String,           // wp:comment_date (timestamp)
}
```

Extender `WxrItem` con el campo `comments: Vec<WxrComment>`.

El parser en `WxrItemBuilder` debe reconocer `<wp:comment>` entries del WXR y parsear los campos.

#### Scenario: Parser materializa WxrComment en el ítem
- **GIVEN** un WXR con un `<wp:comment>` dentro de un `<item>`
- **WHEN** se parsea el WXR
- **THEN** el `WxrItem` resultante contiene un `WxrComment` con `author_name`, `content`, `status` y `created_at`
- **AND** el `post_id` del comentario es el `wp:post_id` del ítem si el comentario no trae `wp:comment_post_id`

### Requirement: Function persist_comments para insertar comments
El sistema SHALL disponer de la function `persist_comments()` en `src/import/persist.rs`:

```rust
/// Persiste comments al episodio correspondiente (por external_id del post).
/// Idempotencia por (episode_id, author_name, created_at) o por external_id WP comment ID.
pub fn persist_comments(
    pool: &SqlitePool,
    comments: &[WxrComment],
    episode_map: &HashMap<String, i64>, // wp:post_id → episode.id
) -> Result<CommentPersistReport, ImportError>
```

Reglas:
- Resolven el `episode_id` del comment por `episode_map[comment.post_id]`.
- Si no existe el episode_id, se omite el comment con error.
- Antes de insertar, se busca si existe por `external_id` o por `(episode_id, author_name, created_at)`.
- Si existe, se omite (idempotencia).
- Se inserta en la tabla `comments` con todos los campos.
- Devolven un reporte con `created` y `skipped` counters.

#### Scenario: persist_comments inserta y es idempotente
- **GIVEN** un comentario cuyo `post_id` existe en `episode_map`
- **WHEN** se llama a `persist_comments()`
- **THEN** el sistema SHALL insertar el comentario en `comments` asociado al `episode_id` resuelto
- **AND** una segunda llamada con el mismo comentario SHALL omitirlo (idempotencia) y contarlo en `skipped`
- **AND** si `post_id` no está en `episode_map`, el comentario se omite y se reporta como error

### Requirement: Parsear `<wp:comment>` en el WXR parser
El parser del WXR (`parse_wxr_reader()` en `src/import/wxr.rs`) SHALL reconocer los `<wp:comment>` entries del XML y parseal a structs `WxrComment`. Cada comment se append al `WxrItemBuilder.comments: Vec<WxrComment>`.

El namespace del WXR es `wp:` (`xmlns:wp="http://wordpress.example/..."`), los tags son:
- `<wp:comment_id>`
- `<wp:comment_post_id>`
- `<wp:comment_author>`
- `<wp:comment_author_email>`
- `<wp:comment_author_url>`
- `<wp:comment_content>`
- `<wp:comment_parent_id>`
- `<wp:comment_status>`
- `<wp:comment_date>`

El parser debe tolerar namespaces ausentes y campos vazios.

#### Scenario: Parser reconoce los tags wp:comment
- **GIVEN** un WXR con `<wp:comment>` y sus tags `wp:comment_id`, `wp:comment_author`, `wp:comment_content`, `wp:comment_status` y `wp:comment_date`
- **WHEN** se parsea el WXR con `parse_wxr_reader()`
- **THEN** el comentario SHALL convertirse en un `WxrComment` añadido a `WxrItemBuilder.comments`
- **AND** los namespaces ausentes y campos vacíos SHALL tolerarse sin error

### Requirement: Mapear CPT `capitulo` y `aplicacion` (nombres reales)
La function `series_for_item()` en `src/import/wxr.rs` SHALL mapear los CPTs con los nombres reales del BD WordPress:

- `post_type=aplicacion` → serie `aplicaciones` (type `show`), title "Aplicaciones".
- `post_type=capitulo` → episodio del tutorial padre (no a serie propia); resuelve por `wp:post_parent` (si > 0), o por slug del tutorial si `post_parent=0`.

El código actual espera "chapter" y "aplicaciones" (plural) mas la BD usa "capitulo" y "aplicacion" (singular).

#### Scenario: Mapeo CPT `aplicacion` 
- **GIVEN** un ítem WXR con `wp:post_type=aplicacion`
- **WHEN** se llama `series_for_item()`
- **THEN** se devuelve `("aplicaciones", SeriesType::Show, "Aplicaciones")`

#### Scenario: Mapeo CPT `capitulo` con `post_parent>0`
- **GIVEN** un ítem WXR con `wp:post_type=capitulo` y `wp:post_parent=123`
- **WHEN** se llama `series_for_item()`
- **THEN** se devuelve None (capítulos no serie propia; el contexto del lote resolver el tutorial slug por parent_id)
- **AND** el llamado posterior (en `src/import/mod.rs`) resolver la serie del tutorial con `post_id=123`

#### Scenario: Mapeo CPT `capitulo` con `post_parent=0`
- **GIVEN** un ítem WXR con `wp:post_type=capitulo` y `wp:post_parent=0`
- **WHEN** se importa
- **THEN** el sistema busca el tutorial padre por slug (del campo `wp:post_name`)
- **AND** si se encuentra, se crea el episodio en la serie del tutorial
- **AND** si no se encuentra, se omite el ítem

### Requirement: Resolver jerarquía capitulo → tutorial por slug
Cuando un ítem `capitulo` tiene `post_parent=0` (la BD WordPress asina el campo vacío), el importador SHALL resolver la jerarquía por el slug del tutorial:

1. Extraer el slug del ítem (por `wp:post_name`).
2. Buscar el tutorial cuyo slug coincide con el prefijo del slug del capitulo (antes del `capitulo` o `chapter`).
3. Si se encuentra el tutorial, se asigna el capitulo al su serie.
4. Si no se encuentra, se omite el capitulo con error "capitulo sin tutorial padre resuelto".

Este lógica se aplica en `src/import/mod.rs::map_wxr_item_for_model_b()` o un function dedicada en `src/import/wxr.rs`.

#### Scenario: Resolver capitulo por slug
- **GIVEN** un ítem WXR con `wp:post_type=capitulo`, `wp:post_name="mi-capitulo-de-tutorial-xyz"`, `wp:post_parent=0`
- **WHEN** se importa
- **THEN** el sistema busca el tutorial con slug que coincide "mi-capitulo-de-tutorial-xyz" o prefijo
- **AND** si se encuentra, se crea el episodio en la serie del tutorial
- **AND** si no, se omite
