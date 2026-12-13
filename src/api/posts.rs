//! Handlers CRUD admin para posts.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::content::{self, AdminPostResponse, ListPostsQuery, NewPost, PostStatus, PostType};
use crate::error::{AppError, AppResult};
use crate::web::AppState;

#[derive(Debug, Deserialize, Default)]
pub struct ListParams {
    pub post_type: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn list_posts(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> AppResult<impl IntoResponse> {
    let post_type = match params.post_type.as_deref() {
        Some(s) => Some(
            s.parse::<PostType>()
                .map_err(|_| AppError::Validation(format!("post_type inválido: {s}")))?,
        ),
        None => None,
    };
    let status = match params.status.as_deref() {
        Some(s) => Some(
            s.parse::<PostStatus>()
                .map_err(|_| AppError::Validation(format!("status inválido: {s}")))?,
        ),
        None => None,
    };
    // Paginación efectiva: limit <= 0 → default 20; offset negativo → 0.
    // La respuesta ecoa estos valores efectivos (no los solicitados anómalos).
    let q = ListPostsQuery {
        post_type,
        status,
        limit: match params.limit {
            Some(l) if l > 0 => l,
            _ => 20,
        },
        offset: params.offset.unwrap_or(0).max(0),
    };
    let (items, total) = content::list_posts(&state.db.read_pool, &q).await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": q.limit,
        "offset": q.offset,
    })))
}

/// Valida que `featured_media_id` y `og_image_id` (si vienen) existan en `media_files`.
async fn validate_featured_media(state: &AppState, payload: &NewPost) -> AppResult<()> {
    if let Some(media_id) = &payload.featured_media_id {
        let row = sqlx::query("SELECT 1 as one FROM media_files WHERE id = ?")
            .bind(media_id)
            .fetch_optional(&state.db.read_pool)
            .await?;
        if row.is_none() {
            return Err(AppError::Validation(format!(
                "featured_media_id no existe: {media_id}"
            )));
        }
    }
    if let Some(media_id) = &payload.og_image_id {
        let row = sqlx::query("SELECT 1 as one FROM media_files WHERE id = ?")
            .bind(media_id)
            .fetch_optional(&state.db.read_pool)
            .await?;
        if row.is_none() {
            return Err(AppError::Validation(format!(
                "og_image_id no existe: {media_id}"
            )));
        }
    }
    Ok(())
}

/// Valida `template_name` (si viene no vacío): debe ser una plantilla de
/// detalle seleccionable ([`crate::public::templates::SELECTABLE_DETAIL_TEMPLATES`])
/// y el `post_type` debe admitir override por post (post/page/note).
/// Vacío o solo espacios = sin override (se normaliza a NULL al persistir).
fn validate_template_name(payload: &NewPost) -> AppResult<()> {
    let Some(name) = payload.template_name.as_deref() else {
        return Ok(());
    };
    if name.trim().is_empty() {
        return Ok(());
    }
    if !crate::public::templates::is_selectable_template(name) {
        return Err(AppError::Validation(format!(
            "template_name no es una plantilla de detalle seleccionable: {name} \
             (permitidas: detail.html, podcast.html, software.html, tutorial.html, chapter.html)"
        )));
    }
    if !matches!(
        payload.post_type,
        PostType::Post | PostType::Page | PostType::Note
    ) {
        return Err(AppError::Validation(format!(
            "template_name solo se admite en posts de tipo post/page/note \
             (post_type actual: {})",
            payload.post_type.as_str()
        )));
    }
    Ok(())
}

pub async fn create_post(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewPost>,
) -> AppResult<impl IntoResponse> {
    validate_template_name(&payload)?;
    validate_featured_media(&state, &payload).await?;
    let post = content::create_post(&state.db.write_pool, &payload).await?;
    crate::public::sitemap::invalidate(&state).await;
    let admin = content::get_admin_post(&state.db.read_pool, &post.id).await?;
    Ok((StatusCode::CREATED, Json(admin)))
}

pub async fn get_post(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let post: AdminPostResponse = content::get_admin_post(&state.db.read_pool, &id).await?;
    Ok(Json(post))
}

pub async fn update_post(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<NewPost>,
) -> AppResult<impl IntoResponse> {
    validate_template_name(&payload)?;
    validate_featured_media(&state, &payload).await?;
    let post = content::update_post(&state.db.write_pool, &id, &payload).await?;
    crate::public::sitemap::invalidate(&state).await;
    let admin = content::get_admin_post(&state.db.read_pool, &post.id).await?;
    Ok(Json(admin))
}

pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    content::delete_post(&state.db.write_pool, &id).await?;
    crate::public::sitemap::invalidate(&state).await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize, Default)]
pub struct SearchParams {
    pub q: Option<String>,
    pub post_type: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn search_posts(
    State(state): State<Arc<AppState>>,
    Query(params): Query<SearchParams>,
) -> AppResult<impl IntoResponse> {
    let q = params.q.unwrap_or_default();
    let q = q.trim().to_string();
    if q.is_empty() {
        return Err(AppError::Validation("q es requerido".to_string()));
    }
    let post_type = match params.post_type.as_deref() {
        Some(s) => Some(
            s.parse::<PostType>()
                .map_err(|_| AppError::Validation(format!("post_type inválido: {s}")))?,
        ),
        None => None,
    };
    let status = match params.status.as_deref() {
        Some(s) => Some(
            s.parse::<PostStatus>()
                .map_err(|_| AppError::Validation(format!("status inválido: {s}")))?,
        ),
        None => None,
    };
    let query = crate::content::SearchPostsQuery {
        query: q,
        limit: params.limit.unwrap_or(20),
        offset: params.offset.unwrap_or(0),
        post_type,
        status,
    };
    let (items, total) = crate::content::search_posts(&state.db.read_pool, &query).await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": query.limit,
        "offset": query.offset,
    })))
}
