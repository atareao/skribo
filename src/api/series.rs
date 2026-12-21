use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::content::series_repo::{self, normalize_series_slug, NewSeries};
use crate::error::{AppError, AppResult};
use crate::web::AppState;

fn default_type() -> String {
    "post".to_string()
}
fn default_season() -> i16 {
    1
}

/// Verifica si un slug está reservado (coincidencia exacta O prefijo sitemap/feed)
pub(crate) fn is_reserved_slug(slug: &str) -> bool {
    let slug_lower = slug.trim().to_lowercase();
    // Coincidencias exactas conocidas
    let exact_reserved: &[&str] = &[
        "contacto", "search", "admin", "sitemap", "feed", "health", "inbox", "mcp",
    ];
    if exact_reserved.contains(&slug_lower.as_str()) {
        return true;
    }
    // Prefijos prohibidos: sitemap* y feed*
    let prefixes: &[&str] = &["sitemap", "feed"];
    for prefix in prefixes {
        if slug_lower.starts_with(prefix) {
            return true;
        }
    }
    false
}

#[derive(Debug, Deserialize, Default)]
pub struct NewSeriesPayload {
    pub slug: String,
    #[serde(default = "default_type")]
    pub r#type: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub description_html: Option<String>,
    #[serde(default)]
    pub cover_image: Option<String>,
    #[serde(default)]
    pub seo_title: Option<String>,
    #[serde(default)]
    pub seo_description: Option<String>,
    #[serde(default)]
    pub seo_json_ld: Option<String>,
    #[serde(default)]
    pub intro_content_md: Option<String>,
    #[serde(default)]
    pub intro_content_html: Option<String>,
    #[serde(default)]
    pub allow_comments_on_intro: bool,
    #[serde(default = "default_season")]
    pub default_season: i16,
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct ListParams {
    pub r#type: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Lista series con filtros opcionales (tipo, status).
pub async fn list_series(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> AppResult<impl IntoResponse> {
    let r#type = params
        .r#type
        .as_deref()
        .and_then(|s| s.parse::<crate::models::SeriesType>().ok());
    let status = params
        .status
        .as_deref()
        .and_then(|s| s.parse::<crate::models::SeriesStatus>().ok());

    let items = series_repo::list(&state.db.read_pool, r#type, status).await?;
    let total = items.len() as i64;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": params.limit.unwrap_or(20),
        "offset": params.offset.unwrap_or(0).max(0),
    })))
}

/// Crea una serie.
pub async fn create_series(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewSeriesPayload>,
) -> AppResult<impl IntoResponse> {
    // Validar slug reservado (coincidencia exacta o prefijo sitemap/feed)
    if is_reserved_slug(&payload.slug) {
        return Err(AppError::Validation(format!(
            "el slug '{}' es reservado y no puede usarse",
            payload.slug
        )));
    }

    // Validar slug formato (usar la normalización del repo)
    let normalized = normalize_series_slug(&payload.slug)?;

    let input = NewSeries {
        slug: normalized,
        r#type: payload
            .r#type
            .parse::<crate::models::SeriesType>()
            .map_err(|_| AppError::Validation("type inválido".to_string()))?,
        title: payload.title,
        description: payload.description,
        description_html: payload.description_html,
        cover_image: payload.cover_image,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        intro_content_md: payload.intro_content_md,
        intro_content_html: payload.intro_content_html,
        allow_comments_on_intro: payload.allow_comments_on_intro,
        default_season: payload.default_season,
        status: payload
            .status
            .parse::<crate::models::SeriesStatus>()
            .map_err(|_| AppError::Validation("status inválido".to_string()))?,
    };
    let created = series_repo::create(&state.db.write_pool, &input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// GET /api/admin/series/{id}
pub async fn get_series(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let series = series_repo::get_by_id(&state.db.read_pool, &id).await?;
    Ok(Json(series))
}

/// PUT /api/admin/series/{id}
pub async fn update_series(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<NewSeriesPayload>,
) -> AppResult<impl IntoResponse> {
    // Validar slug reservado
    if is_reserved_slug(&payload.slug) {
        return Err(AppError::Validation(format!(
            "el slug '{}' es reservado y no puede usarse",
            payload.slug
        )));
    }

    let input = NewSeries {
        slug: payload.slug,
        r#type: payload
            .r#type
            .parse::<crate::models::SeriesType>()
            .map_err(|_| AppError::Validation("type inválido".to_string()))?,
        title: payload.title,
        description: payload.description,
        description_html: payload.description_html,
        cover_image: payload.cover_image,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        intro_content_md: payload.intro_content_md,
        intro_content_html: payload.intro_content_html,
        allow_comments_on_intro: payload.allow_comments_on_intro,
        default_season: payload.default_season,
        status: payload
            .status
            .parse::<crate::models::SeriesStatus>()
            .map_err(|_| AppError::Validation("status inválido".to_string()))?,
    };
    let updated = series_repo::update(&state.db.write_pool, &id, &input).await?;
    Ok(Json(updated))
}

/// DELETE /api/admin/series/{id}
pub async fn delete_series(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    series_repo::delete(&state.db.write_pool, &id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Reordenar series.
#[derive(Debug, Deserialize, Default)]
pub struct ReorderPayload {
    pub series_orders: Vec<SerieOrder>,
}

#[derive(Debug, Deserialize)]
pub struct SerieOrder {
    pub id: i64,
    pub sort_order: i32,
}

pub async fn reorder_series(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ReorderPayload>,
) -> AppResult<impl IntoResponse> {
    for order in &payload.series_orders {
        series_repo::reorder(&state.db.write_pool, order.id, order.sort_order).await?;
    }
    // Devolvemos la lista actualizada
    let items = series_repo::list(&state.db.read_pool, None, None).await?;
    let total = items.len() as i64;
    Ok(Json(serde_json::json!({
        "ok": true,
        "items": items,
        "total": total,
        "limit": payload.series_orders.len(),
        "offset": 0,
    })))
}
