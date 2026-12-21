# admin_ui Specification

## Purpose
Definir la interfaz de usuario (UI) de administración en React 19 con Ant Design v6, cubriendo rutas, componentes, hooks y comportamientos responsivos, asegurando una experiencia de usuario coherente y funcional.

## Requirements

### Requirement: Estructura y Navegación
La UI SHALL utilizar React Router v6 para definir rutas (`/series`, `/series/:id`, `/pages`, `/comments`, etc.) y debe ser una SPA bajo `/admin`. La navegación debe ser responsiva: usar **Drawer** en dispositivos móviles (<768px) y **Sider** en escritorio.
#### Scenario: Creación de serie vía drawer móvil
- **GIVEN** usuario en `/admin/series` en móvil (<768px)
- **WHEN** pulsa "Nueva serie"
- **THEN** Drawer se desliza desde la derecha con SeriesForm
- **WHEN** rellena campos requeridos (slug, tipo, título) y envía
- **THEN** Drawer se cierra, lista se actualiza, nueva serie aparece

### Requirement: Componentes de Series
La UI SHALL implementar `SeriesList` (Tabla/Lista) y `SeriesDetail` (Pestañas) para gestionar series. `SeriesList` debe soportar filtros (tipo, estado, búsqueda) y paginación. `SeriesDetail` debe mostrar pestañas para General, Intro/Post, Episodios, SEO y Comentarios.
#### Scenario: Detalle de serie
- **GIVEN** una serie existe
- **WHEN** se accede a `/admin/series/:id`
- **THEN** se muestran pestañas para General, Intro/Post, Episodios, SEO y Comentarios
- **AND** la información de SEO (`seo_title`, `seo_description`) es de solo lectura y auto-generada

### Requirement: Gestión de Episodios
La UI SHALL implementar `EpisodesList` (agrupado por `season`) y `EpisodeEditor` para gestionar episodios. `EpisodesList` debe permitir reordenamiento por arrastrar y soltar (drag-drop) y filtrar por temporada/estado.
#### Scenario: Reordenar episodios
- **GIVEN** EpisodesList con 3 episodios en temporada 1
- **WHEN** el usuario arrastra el episodio 3 a la posición 1
- **THEN** la UI se actualiza optimísticamente
- **AND** se envía POST `/episodes/reorder` con los nuevos `sort_orders`
- **AND** la lista refleja el orden del servidor tras el éxito

### Requirement: Metadatos Dinámicos
La UI SHALL usar `EpisodeMetaForm` para renderizar campos de metadatos dinámicamente según el `series.type` (ej. `AudioMetaFields` para `podcast`, `VideoMetaFields` para `show`, `SoftwareMetaFields` para `post`), manteniendo campos universales como `GistIdField` y `TocDisplay`.
#### Scenario: Formulario de meta muestra solo campos relevantes
- **GIVEN** edición de episodio en serie `podcast`
- **WHEN** se renderiza `EpisodeMetaForm`
- **THEN** `AudioMetaFields` visible y requerido
- **AND** `VideoMetaFields` y `SoftwareMetaFields` ocultos
- **GIVEN** edición de episodio en serie `show`
- **THEN** `VideoMetaFields` visible y requerido
- **AND** otros ocultos

### Requirement: Comentarios y Redirecciones
La UI SHALL implementar `CommentsDashboard` (vista global con filtros) y `CommentThread` (vista en modal/componente de árbol). `RedirectsList` debe incluir un `RedirectPatternBuilder` visual para construir patrones dinámicos (`{number}`, `{slug}`).
#### Scenario: Hilo de comentarios muestra respuestas anidadas
- **GIVEN** comentario con 2 respuestas, una respuesta tiene una respuesta
- **WHEN** se abre CommentsDashboard y se pulsa "Ver hilo"
- **THEN** modal muestra árbol:
- **AND** cada nodo tiene botón "Responder" que abre formulario en línea
#### Scenario: Previsualización del constructor de patrones de redirección funciona
- **GIVEN** RedirectsList, editando redirección con `series_id=1`
- **WHEN** el usuario introduce patrón fuente `episodio/{number}` y destino `/blog/{slug}/`
- **AND** escribe "42" en la entrada de previsualización
- **THEN** previsualización muestra: "Coincide: /podcast/atareao/episodio/42/ → Redirige a: /blog/episodio-42-docker/"

### Requirement: Configuración y Seguridad
La UI SHALL implementar `SettingsForm` para gestionar configuraciones (SMTP, Mastodon, etc.), asegurando que los campos de secretos (`smtp_pass`, `mastodon_token`) sean de solo escritura y se enmascaren en la interfaz.
#### Scenario: Configuración enmascara secretos
- **GIVEN** configuración con `smtp_pass` configurado
- **WHEN** se abre SettingsForm
- **THEN** el campo `smtp_pass` muestra `••••••••` con casilla "Actualizar"
- **WHEN** la casilla está marcada, el campo se vuelve editable
- **ON save**, se envía el nuevo valor y se enmascara de nuevo al recargar
