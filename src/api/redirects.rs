//! Handlers CRUD admin para redirects.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::content::{self, NewRedirect};
use crate::error::AppResult;
use crate::web::AppState;

#[derive(Debug, Deserialize, Default)]
pub struct ListRedirectsParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn list_redirects(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListRedirectsParams>,
) -> AppResult<impl IntoResponse> {
    // Valor efectivo compartido con el repo: limit<=0 -> 20, >100 -> 100.
    let limit = crate::content::db::clamp_redirect_limit(params.limit.unwrap_or(0));
    let offset = params.offset.unwrap_or(0).max(0);
    let (items, total) = content::list_redirects(&state.db.read_pool, limit, offset).await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    })))
}

pub async fn create_redirect(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewRedirect>,
) -> AppResult<impl IntoResponse> {
    let redirect = content::create_redirect(&state.db.write_pool, &payload).await?;
    Ok((StatusCode::CREATED, Json(redirect)))
}

pub async fn get_redirect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let redirect = content::get_redirect(&state.db.read_pool, &id).await?;
    Ok(Json(redirect))
}

pub async fn update_redirect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<NewRedirect>,
) -> AppResult<impl IntoResponse> {
    let redirect = content::update_redirect(&state.db.write_pool, &id, &payload).await?;
    Ok(Json(redirect))
}

pub async fn delete_redirect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    content::delete_redirect(&state.db.write_pool, &id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
