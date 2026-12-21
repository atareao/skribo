use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::api::series::is_reserved_slug;
use crate::content::episode_repo::{self, NewEpisode};
use crate::error::{AppError, AppResult};
use crate::models::episode::EpisodeStatus;
use crate::models::meta::EpisodeMeta;
use crate::web::AppState;

#[derive(Debug, Deserialize, Default)]
pub struct ListEpisodesParams {
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn list_episodes(
    State(state): State<Arc<AppState>>,
    Path(series_id): Path<i64>,
    Query(params): Query<ListEpisodesParams>,
) -> AppResult<impl IntoResponse> {
    let status = match params.status.as_deref() {
        Some(s) => Some(
            s.parse::<EpisodeStatus>()
                .map_err(|e| AppError::Validation(format!("status inválido: {e}")))?,
        ),
        None => None,
    };
    let items = episode_repo::list_by_series(&state.db.read_pool, series_id, status).await?;
    let total = items.len() as i64;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": params.limit.unwrap_or(20),
        "offset": params.offset.unwrap_or(0).max(0),
    })))
}

#[derive(Debug, Deserialize, Default)]
pub struct NewEpisodePayload {
    pub number: Option<i32>,
    pub season: Option<i16>,
    pub slug: Option<String>,
    pub title: String,
    #[serde(default)]
    pub content_md: String,
    #[serde(default)]
    pub content_html: Option<String>,
    pub excerpt: Option<String>,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,
    pub status: Option<String>,
    #[allow(dead_code)]
    pub published_at: Option<String>,
    pub meta: Option<serde_json::Value>,
}

fn slugify(title: &str) -> String {
    let mut s = String::new();
    let mut prev_dash = false;
    for ch in title.trim().to_lowercase().chars() {
        let c = if ch.is_ascii_alphanumeric() { ch } else { '-' };
        if c == '-' {
            if !prev_dash && !s.is_empty() {
                s.push('-');
                prev_dash = true;
            }
        } else {
            s.push(c);
            prev_dash = false;
        }
    }
    while s.ends_with('-') {
        s.pop();
    }
    if s.is_empty() {
        "episode".to_string()
    } else {
        s
    }
}

/// Valida que el meta del episodio cumple los requisitos del tipo de serie.
/// Reutilizada por create_episode y update_episode.
fn validate_episode_meta_for_series(
    series_type: &crate::models::series::SeriesType,
    meta_value: &serde_json::Value,
) -> AppResult<()> {
    match series_type {
        crate::models::series::SeriesType::Podcast => {
            let audio = meta_value.get("audio");
            if audio.is_none() || audio.unwrap().is_null() {
                return Err(AppError::Validation(
                    "meta de audio requerida para serie podcast".to_string(),
                ));
            }
        }
        crate::models::series::SeriesType::Show => {
            let video = meta_value.get("video");
            if video.is_none() || video.unwrap().is_null() {
                return Err(AppError::Validation(
                    "meta de video requerida para serie show".to_string(),
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

pub async fn create_episode(
    State(state): State<Arc<AppState>>,
    Path(series_id): Path<i64>,
    Json(payload): Json<NewEpisodePayload>,
) -> AppResult<impl IntoResponse> {
    // Ensure series exists and get type
    let series =
        crate::content::series_repo::get_by_id(&state.db.read_pool, &series_id.to_string()).await?;

    let number = match payload.number {
        Some(n) => n,
        None => episode_repo::next_number(&state.db.read_pool, series_id).await?,
    };
    let season = payload.season.unwrap_or(1);
    let slug = payload
        .slug
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| slugify(&payload.title));
    if is_reserved_slug(&slug) {
        return Err(AppError::Validation(format!(
            "el slug '{}' es reservado y no puede usarse",
            slug
        )));
    }
    let status = match payload.status.as_deref() {
        Some(s) => s
            .parse::<EpisodeStatus>()
            .map_err(|e| AppError::Validation(format!("status inválido: {e}")))?,
        None => EpisodeStatus::Draft,
    };

    let meta_value = payload
        .meta
        .clone()
        .unwrap_or_else(|| serde_json::json!({}));
    // Validate meta by series type
    validate_episode_meta_for_series(&series.r#type, &meta_value)?;

    let meta: EpisodeMeta = serde_json::from_value(meta_value).unwrap_or_default();
    let rendered = crate::markdown::render_markdown(&payload.content_md);
    let content_html = payload.content_html.unwrap_or(rendered.html);

    let input = NewEpisode {
        series_id,
        number,
        season,
        slug,
        title: payload.title,
        content_md: payload.content_md,
        content_html,
        excerpt: payload.excerpt,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        status,
        published_at: None,
        scheduled_at: None,
        meta,
        sort_order: 0,
    };

    let created = episode_repo::create(&state.db.write_pool, &input).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn publish_episode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(payload): Json<serde_json::Value>,
) -> AppResult<impl IntoResponse> {
    // Intentar extraer published_at opcional del body (formato RFC3339)
    let provided_published_at = payload
        .get("published_at")
        .and_then(|v| v.as_str())
        .and_then(|s| {
            chrono::DateTime::parse_from_rfc3339(s)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .ok()
        });

    let episode = if let Some(dt) = provided_published_at {
        episode_repo::publish_with_dt(&state.db.write_pool, &id.to_string(), dt).await?
    } else {
        episode_repo::publish(&state.db.write_pool, &id.to_string()).await?
    };
    Ok(Json(episode))
}

#[derive(Debug, Deserialize, Default)]
pub struct ReorderEpisodesPayload {
    pub episode_orders: Vec<EpisodeOrder>,
}

#[derive(Debug, Deserialize)]
pub struct EpisodeOrder {
    pub id: i64,
    pub sort_order: i32,
}

pub async fn reorder_episodes(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ReorderEpisodesPayload>,
) -> AppResult<impl IntoResponse> {
    for order in &payload.episode_orders {
        sqlx::query(
            "UPDATE episodes SET sort_order = ?, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(order.sort_order)
        .bind(order.id)
        .execute(&state.db.write_pool)
        .await
        .map_err(AppError::Database)?;
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// GET /api/admin/episodes/{id} - Ober un episodio individual
pub async fn get_episode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<impl IntoResponse> {
    let episode = episode_repo::get_by_id(&state.db.read_pool, &id.to_string()).await?;
    Ok(Json(episode))
}

/// PUT /api/admin/episodes/{id} - Actualiza un episodio
pub async fn update_episode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(payload): Json<NewEpisodePayload>,
) -> AppResult<impl IntoResponse> {
    // Obtener el episodio existente para saber el tipo de serie y preservar campos
    let existing = episode_repo::get_by_id(&state.db.read_pool, &id.to_string()).await?;

    // Obtener la serie para validar meta por tipo
    let series = crate::content::series_repo::get_by_id(
        &state.db.read_pool,
        &existing.series_id.to_string(),
    )
    .await?;

    // Validar slug reservado (misma lógica que create_episode + prefijos reservados)
    let slug = payload
        .slug
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| slugify(&payload.title));
    if is_reserved_slug(&slug) {
        return Err(AppError::Validation(format!(
            "el slug '{}' es reservado y no puede usarse",
            slug
        )));
    }

    // Validar meta por tipo de serie (misma validación que create_episode)
    let meta_value = payload
        .meta
        .clone()
        .unwrap_or_else(|| serde_json::json!({}));
    validate_episode_meta_for_series(&series.r#type, &meta_value)?;

    let status = match payload.status.as_deref() {
        Some(s) => s
            .parse::<EpisodeStatus>()
            .map_err(|e| AppError::Validation(format!("status inválido: {e}")))?,
        None => existing.status,
    };

    let meta: EpisodeMeta = serde_json::from_value(meta_value).unwrap_or_default();
    let rendered = crate::markdown::render_markdown(&payload.content_md);
    let content_html = payload.content_html.unwrap_or(rendered.html);

    let input = NewEpisode {
        series_id: existing.series_id,
        number: payload.number.unwrap_or(existing.number),
        season: payload.season.unwrap_or(existing.season),
        slug,
        title: payload.title,
        content_md: payload.content_md,
        content_html,
        excerpt: payload.excerpt,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        status,
        published_at: existing.published_at,
        scheduled_at: existing.scheduled_at,
        meta,
        sort_order: existing.sort_order,
    };

    let updated = episode_repo::update(&state.db.write_pool, &id.to_string(), &input).await?;
    Ok(Json(updated))
}

/// DELETE /api/admin/episodes/{id} - Elimina un episodio
pub async fn delete_episode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> AppResult<impl IntoResponse> {
    episode_repo::delete(&state.db.write_pool, &id.to_string()).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
