# comments_federation Specification

## Purpose
Define la estructura de datos, los métodos de repositorio y los flujos de eventos para la gestión de comentarios en episodios, incluyendo la federación con Mastodon y la validación de entrada, asegurando la coherencia entre el sistema local y externo.

## Requirements

### Requirement: Modelo de Comentario y Estados
El sistema SHALL definir el modelo `Comment` con campos esenciales (ID, `episode_id`, `parent_id`, `author_name`, `content_md`, `content_html`, `mastodon_url`, `mastodon_account`, `ip_hash`, etc.) y gestionar los estados (`Pending`, `Approved`, `Spam`).
#### Scenario: Comentario local aprobado y federado
- **GIVEN** un episodio publicado con comentarios habilitados
- **WHEN** el usuario envía el formulario de comentarios (nombre, email, contenido_md)
- **THEN** el comentario es creado con `status=Pending`
- **AND** `content_html` está saneado (sin scripts, HTML seguro)
- **AND** `ip_hash` es almacenado para limitación de tasa
- **AND** el panel de administración muestra +1 pendiente

### Requirement: Métodos de Repositorio y Flujo de Comentarios
El sistema SHALL exponer métodos CRUD (`list`, `get_thread`, `create`, `update_status`, `reply`, `delete`) y funcionalidades específicas como `get_thread` (anidación) y `count_pending`.
#### Scenario: Thread de comentarios se muestra correctamente
- **GIVEN** un episodio con 3 comentarios principales, uno con 2 respuestas
- **WHEN** se renderiza el detalle del episodio (público)
- **THEN** solo se muestran comentarios con `status=Approved`
- **AND** la visualización es anidada: padre → respuestas indentadas
- **AND** cada comentario muestra nombre de autor, avatar (gravatar desde email), `content_html` y tiempo relativo
- **AND** el enlace "Responder" abre el formulario en ese nivel

### Requirement: Federación ActivityPub (Mastodon)
El sistema SHALL manejar la federación de comentarios a Mastodon, incluyendo el *inbox handler* (`POST /inbox`) y el evento de aprobación (`CommentApproved`).
#### Scenario: Aprobación local → Federación a Mastodon
- **GIVEN** un comentario pendiente en un episodio de podcast
- **AND** `settings.mastodon_access_token` está configurado
- **AND** la serie permite la federación
- **WHEN** el administrador hace clic en "Aprobar" en el panel de comentarios
- **THEN** el comentario cambia a `status=Approved`
- **AND** se emite el evento `Event::CommentApproved`
- **AND** se envía una nota `Create/Note` a Mastodon con:
    - `content` = `comment.content_html` (truncado + enlace)
    - `inReplyTo` = URL canónica del episodio
    - `tag` = [Mención(autor@instancia) si se conoce el email del autor]

#### Scenario: Recepción de respuesta de Mastodon vía inbox
- **GIVEN** un usuario de Mastodon responde a un comentario federado
- **WHEN** `POST /inbox` recibe `Create/Note` con `inReplyTo` = URL del episodio
- **AND** la firma es verificada
- **THEN** se crea un comentario con:
    - `status=Approved` (federado = auto-aprobado)
    - `mastodon_url` = ID de la nota
    - `mastodon_account` = `preferredUsername` + "@" + `domain` del actor
    - `content_html` = `sanitized note.content`
    - `parent_id` = ID del comentario local si `inReplyTo` coincide

### Requirement: Manejo de Entrada y Seguridad
El sistema SHALL implementar validaciones de entrada, limitación de tasa por IP (`ip_hash`) y manejar la recepción de actividad externa (ActivityPub).
#### Scenario: Comentario local enviado en episodio
- **GIVEN** un episodio publicado con comentarios habilitados
- **WHEN** el usuario envía el formulario de comentarios (nombre, email, contenido_md)
- **THEN** el comentario es creado con `status=Pending`
- **AND** `content_html` está saneado
- **AND** `ip_hash` está almacenado para limitación de tasa
- **AND** el panel de administración muestra +1 pendiente

#### Scenario: Recepción de actividad ActivityPub
- **GIVEN** una actividad ActivityPub (ej. `Create/Note`)
- **WHEN** se recibe `POST /inbox`
- **THEN** `comment_repo.create_from_activitypub(note)` es llamado
- **AND** se responde con `200 OK` (o `202 ACCEPTED` para otras actividades)

#### Scenario: Limitación de tasa por IP
- **GIVEN** 10 comentarios desde la misma IP en 1 hora
- **WHEN** se envía el 11º comentario
- **THEN** la API responde con `429 Too Many Requests`
- **AND** el comentario no es creado

### Requirement: Flujo de Eventos
El sistema SHALL emitir eventos clave (`CommentCreated`, `CommentApproved`) que son consumidos por *handlers* externos (ej. federación a Mastodon).
#### Scenario: Spam elimina de vista pública
- **GIVEN** un comentario aprobado (local o federado)
- **WHEN** el administrador marca "Spam"
- **THEN** el comentario cambia a `status=Spam`
- **AND** está oculto del detalle público del episodio
- **AND** se emite el evento `Event::CommentSpam` (para futuras acciones)
