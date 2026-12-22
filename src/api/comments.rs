use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;

use crate::content::comment_repo::{self, CommentFilter};
use crate::error::{AppError, AppResult};
use crate::events::comment::Event;
use crate::models::comment::{Comment, CommentStatus};
use crate::models::pagination::Paginated;
use crate::web::AppState;

#[derive(Debug, Deserialize, Default)]
pub struct ListCommentsParams {
    pub status: Option<String>,
    pub episode_id: Option<i64>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct ReplyPayload {
    pub content_md: String,
    pub author_name: Option<String>,
}

fn parse_status(s: &str) -> Option<CommentStatus> {
    match s.to_lowercase().as_str() {
        "pending" => Some(CommentStatus::Pending),
        "approved" => Some(CommentStatus::Approved),
        "spam" => Some(CommentStatus::Spam),
        _ => None,
    }
}

pub async fn list_comments_handler(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListCommentsParams>,
) -> AppResult<Json<Paginated<Comment>>> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(50).clamp(1, 200);
    let offset = ((page - 1) * per_page) as i64;
    let limit = per_page as i64;

    let status = match params
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(
            parse_status(raw)
                .ok_or_else(|| AppError::Validation(format!("status inválido: {raw}")))?,
        ),
        None => None,
    };

    let filter = CommentFilter {
        episode_id: params.episode_id,
        status,
        search: None,
        limit,
        offset,
    };

    let result = comment_repo::list(&state.db.read_pool, &filter).await?;
    Ok(Json(result))
}

pub async fn approve_comment_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<Json<Comment>> {
    let comment = comment_repo::set_status(
        &state.db.write_pool,
        &id.to_string(),
        CommentStatus::Approved,
    )
    .await?;
    state.events.publish(Event::CommentApproved {
        comment_id: comment.id,
        episode_id: comment.episode_id,
    });
    Ok(Json(comment))
}

pub async fn spam_comment_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<Json<Comment>> {
    let comment =
        comment_repo::set_status(&state.db.write_pool, &id.to_string(), CommentStatus::Spam)
            .await?;
    state.events.publish(Event::CommentSpammed {
        comment_id: comment.id,
        episode_id: comment.episode_id,
    });
    Ok(Json(comment))
}

pub async fn reply_comment_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(payload): Json<ReplyPayload>,
) -> AppResult<(StatusCode, Json<Comment>)> {
    if payload.content_md.trim().is_empty() {
        return Err(AppError::Validation("content_md es requerido".to_string()));
    }
    let author_name = payload
        .author_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Admin");

    let comment =
        comment_repo::reply(&state.db.write_pool, id, author_name, &payload.content_md).await?;
    state.events.publish(Event::CommentCreated {
        comment_id: comment.id,
        episode_id: comment.episode_id,
        author_name: comment.author_name.clone(),
        status: comment.status,
    });
    Ok((StatusCode::CREATED, Json(comment)))
}

pub async fn delete_comment_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    comment_repo::delete(&state.db.write_pool, &id.to_string()).await?;
    Ok(Json(()))
}
