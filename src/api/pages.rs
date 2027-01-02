use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::content::page_repo;
use crate::error::{AppError, AppResult};
use crate::web::AppState;

#[derive(Debug, Deserialize, Default)]
pub struct ListPagesParams {
    pub status: Option<String>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Lista páginas con filtro de status opcional.
pub async fn list_pages(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListPagesParams>,
) -> AppResult<impl IntoResponse> {
    let status = match params.status.as_deref() {
        Some(s) => Some(match s.to_lowercase().as_str() {
            "draft" => crate::models::page::PageStatus::Draft,
            "published" => crate::models::page::PageStatus::Published,
            "archived" => crate::models::page::PageStatus::Archived,
            _ => return Err(AppError::Validation(format!("status inválido: {s}"))),
        }),
        None => None,
    };
    // Normalización de paginación (precedente api::episodes/redirects):
    // default 20, tope 100, offset >= 0.
    let limit = params.limit.filter(|l| *l > 0).unwrap_or(20).min(100);
    let offset = params.offset.filter(|o| *o > 0).unwrap_or(0);
    let (items, total) = page_repo::list_paginated(
        &state.db.read_pool,
        status,
        params.q.as_deref(),
        limit,
        offset,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    })))
}

/// Payload para crear/actualizar página.
#[derive(Debug, Deserialize, Default)]
pub struct NewPagePayload {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content_md: String,
    #[serde(default)]
    pub content_html: Option<String>,
    #[serde(default)]
    pub seo_title: Option<String>,
    #[serde(default)]
    pub seo_description: Option<String>,
    #[serde(default)]
    pub seo_json_ld: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default = "default_template")]
    pub template: String,
}

fn default_template() -> String {
    "page.html".to_string()
}

/// Crea una página.
pub async fn create_page(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewPagePayload>,
) -> AppResult<impl IntoResponse> {
    let rendered = crate::markdown::render_markdown(&payload.content_md);
    let content_html = payload.content_html.unwrap_or(rendered.html);
    let input = page_repo::NewPage {
        slug: payload.slug,
        title: payload.title,
        content_md: payload.content_md,
        content_html,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        status: match payload.status.to_lowercase().as_str() {
            "draft" => crate::models::page::PageStatus::Draft,
            "published" => crate::models::page::PageStatus::Published,
            "archived" => crate::models::page::PageStatus::Archived,
            _ => {
                return Err(AppError::Validation(format!(
                    "status inválido: {}",
                    payload.status
                )))
            }
        },
        template: payload.template,
    };
    let created = page_repo::create(&state.db.write_pool, &input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// GET /api/admin/pages/{id}
pub async fn get_page(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let page = page_repo::get_by_id(&state.db.read_pool, &id).await?;
    Ok(Json(page))
}

/// PUT /api/admin/pages/{id}
pub async fn update_page(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<NewPagePayload>,
) -> AppResult<impl IntoResponse> {
    let rendered = crate::markdown::render_markdown(&payload.content_md);
    let content_html = payload.content_html.unwrap_or(rendered.html);
    let input = page_repo::NewPage {
        slug: payload.slug,
        title: payload.title,
        content_md: payload.content_md,
        content_html,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        status: match payload.status.to_lowercase().as_str() {
            "draft" => crate::models::page::PageStatus::Draft,
            "published" => crate::models::page::PageStatus::Published,
            "archived" => crate::models::page::PageStatus::Archived,
            _ => {
                return Err(AppError::Validation(format!(
                    "status inválido: {}",
                    payload.status
                )))
            }
        },
        template: payload.template,
    };
    let updated = page_repo::update(&state.db.write_pool, &id, &input).await?;
    Ok(Json(updated))
}

/// DELETE /api/admin/pages/{id}
pub async fn delete_page(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    page_repo::delete(&state.db.write_pool, &id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
