# Comentarios y Federación Mastodon (T5.1–T5.7)

Gestión de comentarios en episodios y series, con capacidad de federación bidireccional con Mastodon.

## Ficheros implicados
- `src/content/comment_repo.rs`: Modelo `CommentFilter`, `list`, `count_pending`, `reply`, `create_from_activitypub`.
- `src/public/handlers.rs`: Handler público `POST /{series_slug}/{identifier}/comments/` (form, validación, rate-limit, estado `pending`).
- `src/api/comments.rs` / `src/api.rs::admin_routes`: Handlers admin (GET/PUT/POST/DELETE) para gestión de comentarios.
- `src/events/{mod,comment}.rs`: Bus de eventos (`CommentCreated`, `CommentApproved`, `CommentSpammed`).
- `src/integrations/mastodon.rs`: Lógica de federación (`build_status_text`, `federate_comment_to_mastodon`).
- `src/public/inbox.rs`: Handler `POST /inbox` para parsear `Create/Note` (inbound de ActivityPub).

## Flujo de Comentarios
1. **Inbound (Federación):** Comentario llega vía ActivityPub → `src/public/inbox.rs` parsea `Create/Note` → `CommentRepo::create_from_activitypub` (deduplicación por `mastodon_url`) → Estado `pending`.
2. **Submit (Público):** Usuario envía form → `src/public/handlers.rs` (validación, `ip_hash` sha256, rate-limit ≥10/h) → Estado `pending` → Evento `CommentCreated`.
3. **Gestión (Admin):** Admin usa `/api/comments` → `PUT approve/spam/reply/delete` → Evento (`CommentApproved`/`CommentSpammed`).
4. **Outbound (Federación):** Evento `CommentApproved` → `src/events/comment.rs` → `federate_comment_to_mastodon` (API REST Mastodon) → Publicación en Mastodon.
5. **Visualización:** Hilo solo `Approved` en `templates/episode.html` y `templates/series.html` (intro).

## Contratos API
- **Público:** `POST /{series_slug}/{identifier}/comments/` (Formulario, validación, rate-limit, estado `pending`).
- **Admin:** `GET /comments` (filtros+paginación), `PUT /comments/:id/approve/spam/reply/delete` (gestión de estado).

## Settings Implicados
- `mastodon.enabled` (boolean)
- `mastodon.instance_url` (string)
- `mastodon.access_token` (string)

## Decisiones Clave
- **Federación:** Se usa API REST Mastodon (`POST /api/v1/statuses`) en lugar de ActivityPub directa.
- **Seguridad:** No se implementó firma HTTP ActivityPub (deuda).
- **Fallback:** Uso de `ip_hash` sha256 para rate-limit, con fallback a IP si la cabecera no está presente.
- **Intro:** Episodio 0 virtual para permitir comentarios en la intro de la serie (`allow_comments_on_intro`).

## Habilitación
Configurar `mastodon.enabled` y proporcionar `mastodon.instance_url` y `mastodon.access_token` en la tabla `settings`.

## Follow-ups / Deuda
- **Firma HTTP:** Implementar firma HTTP ActivityPub en `src/public/inbox.rs` (deuda).
- **Dashboard Admin:** `CommentsDashboard` en `admin-ui` pendiente de desarrollo (T-admin-ui).
- **Rate-Limit:** Verificar si la IP real está detrás de un proxy mal configurado (requiere revisión de infraestructura).