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

/// Deserializador para `Option<Option<T>>`: distingue campo ausente (`None`
/// del outer) de JSON `null` explícito (`Some(None)`). Sin él, serde colapsa
/// ambos casos en `None` y un PUT con `"template": null` se interpretaría
/// como "conservar" (#116).
fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    serde::Deserialize::deserialize(deserializer).map(Some)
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
    /// Plantilla de la landing (#116): ausente/vacía → `'series.html'`.
    #[serde(default)]
    pub template: Option<String>,
    /// Plantilla por defecto de los episodios (#116): ausente conserva en
    /// update; null/"" → NULL (automático).
    #[serde(default)]
    pub episode_template: Option<Option<String>>,
}

/// Payload de actualización de serie (#116): todos los campos opcionales,
/// para distinguir «campo ausente» (conservar) de «null explícito» (vaciar).
#[derive(Debug, Deserialize, Default)]
pub struct UpdateSeriesPayload {
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<Option<String>>,
    #[serde(default)]
    pub description_html: Option<Option<String>>,
    #[serde(default)]
    pub cover_image: Option<Option<String>>,
    #[serde(default)]
    pub seo_title: Option<Option<String>>,
    #[serde(default)]
    pub seo_description: Option<Option<String>>,
    #[serde(default)]
    pub seo_json_ld: Option<Option<String>>,
    #[serde(default)]
    pub intro_content_md: Option<Option<String>>,
    #[serde(default)]
    pub intro_content_html: Option<Option<String>>,
    #[serde(default)]
    pub allow_comments_on_intro: Option<bool>,
    #[serde(default)]
    pub default_season: Option<i16>,
    #[serde(default)]
    pub status: Option<String>,
    /// Plantilla de la landing (#116): ausente conserva; `null`/vacío →
    /// `'series.html'` (default).
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub template: Option<Option<String>>,
    /// Plantilla por defecto de los episodios (#116): ausente conserva;
    /// null/"" → NULL (automático).
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub episode_template: Option<Option<String>>,
}

/// Normaliza y valida `template` para create/update de serie.
/// `None` o vacía → `Some("series.html")` (default); valor explícito debe
/// ser seleccionable como plantilla de landing (`is_selectable_series`).
async fn resolve_series_template(
    state: &Arc<AppState>,
    raw: Option<String>,
) -> AppResult<Option<String>> {
    match raw {
        None => Ok(Some("series.html".to_string())),
        Some(t) if t.trim().is_empty() => Ok(Some("series.html".to_string())),
        Some(t) => {
            if !state.templates.is_selectable_series(&t).await? {
                return Err(AppError::Validation(format!(
                    "template de serie inválido o no seleccionable: {t}"
                )));
            }
            Ok(Some(t))
        }
    }
}

/// Normaliza y valida `episode_template` para create/update de serie.
/// `None` (campo ausente en update) → `None` = conservar; `Some(None)` o
/// `Some(Some(""))` → NULL (automático); valor explícito debe ser
/// seleccionable como plantilla de episodio (`is_selectable`).
async fn resolve_series_episode_template(
    state: &Arc<AppState>,
    raw: Option<Option<String>>,
) -> AppResult<Option<Option<String>>> {
    match raw {
        // Campo ausente en el payload: conservar (update) / NULL (create).
        None => Ok(None),
        // null o "" explícitos → NULL (automático).
        Some(None) => Ok(Some(None)),
        Some(Some(t)) if t.trim().is_empty() => Ok(Some(None)),
        Some(Some(t)) => {
            if !state.templates.is_selectable(&t).await? {
                return Err(AppError::Validation(format!(
                    "episode_template inválido o no seleccionable: {t}"
                )));
            }
            Ok(Some(Some(t)))
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct ListParams {
    pub r#type: Option<String>,
    pub status: Option<String>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Lista series con filtros opcionales (tipo, status) y paginación real.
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

    let limit = params.limit.filter(|l| *l > 0).unwrap_or(20);
    let offset = params.offset.filter(|o| *o > 0).unwrap_or(0);

    let (items, total) = series_repo::list(
        &state.db.read_pool,
        r#type,
        status,
        params.q.as_deref(),
        Some(limit),
        Some(offset),
    )
    .await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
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

    // Plantillas (#116): create sin campos → 'series.html' / NULL.
    let template = resolve_series_template(&state, payload.template).await?;
    let episode_template = resolve_series_episode_template(&state, payload.episode_template)
        .await?
        .unwrap_or_default();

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
        template,
        episode_template,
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

/// GET /api/admin/series/by-slug/{slug}
///
/// Devuelve la serie completa identificada por su slug (globalmente único).
/// La SPA accede al detalle por slug (`/admin/series/:slug`); las mutaciones
/// (PUT/DELETE) siguen usando el `id` numérico. Slug inexistente → 404.
pub async fn get_series_by_slug(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> AppResult<impl IntoResponse> {
    let series = series_repo::get_by_slug(&state.db.read_pool, &slug).await?;
    Ok(Json(series))
}

/// PUT /api/admin/series/{id}
pub async fn update_series(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateSeriesPayload>,
) -> AppResult<impl IntoResponse> {
    let existing = series_repo::get_by_id(&state.db.read_pool, &id).await?;

    // Campos opcionales: ausente conserva el valor actual.
    let slug = payload.slug.unwrap_or_else(|| existing.slug.clone());
    // Validar slug reservado
    if is_reserved_slug(&slug) {
        return Err(AppError::Validation(format!(
            "el slug '{}' es reservado y no puede usarse",
            slug
        )));
    }
    let r#type = payload
        .r#type
        .unwrap_or_else(|| existing.r#type.to_string());
    let title = payload.title.unwrap_or_else(|| existing.title.clone());
    let description = match payload.description {
        Some(v) => v,
        None => existing.description.clone(),
    };
    let description_html = match payload.description_html {
        Some(v) => v,
        None => existing.description_html.clone(),
    };
    let cover_image = match payload.cover_image {
        Some(v) => v,
        None => existing.cover_image.clone(),
    };
    let seo_title = match payload.seo_title {
        Some(v) => v,
        None => existing.seo_title.clone(),
    };
    let seo_description = match payload.seo_description {
        Some(v) => v,
        None => existing.seo_description.clone(),
    };
    let seo_json_ld = match payload.seo_json_ld {
        Some(v) => v,
        None => existing.seo_json_ld.clone(),
    };
    let intro_content_md = match payload.intro_content_md {
        Some(v) => v,
        None => existing.intro_content_md.clone(),
    };
    let intro_content_html = match payload.intro_content_html {
        Some(v) => v,
        None => existing.intro_content_html.clone(),
    };
    let allow_comments_on_intro = payload
        .allow_comments_on_intro
        .unwrap_or(existing.allow_comments_on_intro);
    let default_season = payload.default_season.unwrap_or(existing.default_season);
    let status = payload
        .status
        .unwrap_or_else(|| existing.status.to_string());

    // Plantillas (#116): ausente conserva el valor actual; null/"" vacía
    // episode_template; vacío en template vuelve al default 'series.html'.
    let template = match payload.template {
        // Campo ausente → conservar la plantilla actual.
        None => Some(existing.template.clone()),
        Some(None) => Some("series.html".to_string()),
        Some(Some(t)) if t.trim().is_empty() => Some("series.html".to_string()),
        Some(Some(t)) => {
            if !state.templates.is_selectable_series(&t).await? {
                return Err(AppError::Validation(format!(
                    "template de serie inválido o no seleccionable: {t}"
                )));
            }
            Some(t)
        }
    };
    let episode_template =
        match resolve_series_episode_template(&state, payload.episode_template).await? {
            // Campo ausente → conservar el valor actual.
            None => existing.episode_template.clone(),
            Some(inner) => inner,
        };

    let input = NewSeries {
        slug,
        r#type: r#type
            .parse::<crate::models::SeriesType>()
            .map_err(|_| AppError::Validation("type inválido".to_string()))?,
        title,
        description,
        description_html,
        cover_image,
        seo_title,
        seo_description,
        seo_json_ld,
        intro_content_md,
        intro_content_html,
        allow_comments_on_intro,
        default_season,
        status: status
            .parse::<crate::models::SeriesStatus>()
            .map_err(|_| AppError::Validation("status inválido".to_string()))?,
        template,
        episode_template,
    };
    let updated = series_repo::update(&state.db.write_pool, &id, &input).await?;
    Ok(Json(updated))
}

/// DELETE /api/admin/series/{id} — borrado suave: archiva la serie (#125).
pub async fn delete_series(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let archived = series_repo::archive(&state.db.write_pool, &id).await?;
    Ok(Json(
        serde_json::json!({ "ok": true, "status": archived.status }),
    ))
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
    // Devolvemos la lista actualizada (sin paginación: reorder global).
    let (items, total) =
        series_repo::list(&state.db.read_pool, None, None, None, None, None).await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "items": items,
        "total": total,
        "limit": payload.series_orders.len(),
        "offset": 0,
    })))
}
