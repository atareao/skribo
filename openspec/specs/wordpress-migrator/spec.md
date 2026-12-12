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
