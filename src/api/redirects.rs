use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::content::redirect_repo::{self, NewRedirectEntry};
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
    // Compat con legacy: limit<=0 -> 20, >100 -> 100
    let limit = match params.limit.unwrap_or(0) {
        l if l <= 0 => 20,
        l if l > 100 => 100,
        l => l,
    };
    let offset = params.offset.unwrap_or(0).max(0);
    let (items, total) = redirect_repo::list_paginated(&state.db.read_pool, limit, offset).await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    })))
}

pub async fn create_redirect(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewRedirectEntry>,
) -> AppResult<impl IntoResponse> {
    let redirect = redirect_repo::create(&state.db.write_pool, &payload).await?;
    Ok((StatusCode::CREATED, Json(redirect)))
}

pub async fn get_redirect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let redirect = redirect_repo::get_by_id(&state.db.read_pool, &id).await?;
    Ok(Json(redirect))
}

pub async fn update_redirect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<NewRedirectEntry>,
) -> AppResult<impl IntoResponse> {
    let redirect = redirect_repo::update(&state.db.write_pool, &id, &payload).await?;
    Ok(Json(redirect))
}

pub async fn delete_redirect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    redirect_repo::delete(&state.db.write_pool, &id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
