use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use sqlx::Row;
use std::sync::Arc;

use crate::api::series::is_reserved_slug;
use crate::content::episode_repo::{self, NewEpisode};
use crate::error::{AppError, AppResult};
use crate::models::episode::EpisodeStatus;
use crate::models::meta::EpisodeMeta;
use crate::web::AppState;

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

#[derive(Debug, Deserialize, Default)]
pub struct ListEpisodesParams {
    pub status: Option<String>,
    pub season: Option<i16>,
    pub number: Option<i32>,
    pub q: Option<String>,
    pub sort: Option<String>,
    pub order: Option<String>,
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
    // Normalización de paginación (precedente api::redirects): default 20,
    // tope 100, offset >= 0.
    let limit = params.limit.filter(|l| *l > 0).unwrap_or(20).min(100);
    let offset = params.offset.filter(|o| *o > 0).unwrap_or(0);

    let filter = episode_repo::EpisodeListFilter {
        status,
        season: params.season,
        number: params.number,
        q: params.q,
        sort: params.sort,
        order: params.order,
        limit: Some(limit),
        offset: Some(offset),
    };
    let (items, total) =
        episode_repo::list_by_series(&state.db.read_pool, series_id, filter).await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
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
    pub published_at: Option<String>,
    pub scheduled_at: Option<String>,
    pub series_id: Option<i64>,
    pub meta: Option<serde_json::Value>,
    /// Plantilla del episodio (#116): ausente conserva en update; null/"" →
    /// NULL (automático); valor explícito debe ser seleccionable.
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub template: Option<Option<String>>,
}

/// Resuelve el campo `template` del payload de episodio (#116).
/// `None` (ausente) → `None` = conservar (update) / automático (create);
/// `Some(None)` o `Some(Some(""))` → NULL (automático); valor explícito
/// debe ser seleccionable como `episodes.template`.
async fn resolve_episode_template(
    state: &Arc<AppState>,
    raw: Option<Option<String>>,
) -> AppResult<Option<Option<String>>> {
    match raw {
        None => Ok(None),
        Some(None) => Ok(Some(None)),
        Some(Some(t)) if t.trim().is_empty() => Ok(Some(None)),
        Some(Some(t)) => {
            if !state.templates.is_selectable(&t).await? {
                return Err(AppError::Validation(format!(
                    "template inválido o no seleccionable: {t}"
                )));
            }
            Ok(Some(Some(t)))
        }
    }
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

    // Plantilla (#116): ausente/null/"" → automático (NULL en BD); valor
    // explícito debe ser seleccionable como episodes.template.
    let template = resolve_episode_template(&state, payload.template)
        .await?
        .unwrap_or_default();
    let input = NewEpisode {
        series_id: Some(series_id),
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
        template,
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

/// GET /api/admin/episodes/by-slug/{series_slug}/{episode_slug} — resuelve un
/// episodio por el slug de su serie y el slug del episodio, devolviendo el
/// episodio completo y sus vecinos prev/next (orden temporada→número,
/// sin-envolver). 404 si la serie o el episodio no existen por slug.
pub async fn get_episode_by_slugs(
    State(state): State<Arc<AppState>>,
    Path((series_slug, episode_slug)): Path<(String, String)>,
) -> AppResult<impl IntoResponse> {
    let series =
        crate::content::series_repo::get_by_slug(&state.db.read_pool, &series_slug).await?;
    let episode = episode_repo::get_by_slug(&state.db.read_pool, series.id, &episode_slug).await?;
    let (prev, next) = episode_repo::get_neighbors(
        &state.db.read_pool,
        series.id,
        episode.season,
        episode.number,
        episode.id,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "episode": episode,
        "prev": prev,
        "next": next,
    })))
}

/// PUT /api/admin/episodes/{id} - Actualiza un episodio
pub async fn update_episode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(payload): Json<NewEpisodePayload>,
) -> AppResult<impl IntoResponse> {
    // Obtener el episodio existente para saber el tipo de serie y preservar campos
    let existing = episode_repo::get_by_id(&state.db.read_pool, &id.to_string()).await?;

    // --- Determinar la serie destino ---
    let destination_series_id = payload.series_id.or(existing.series_id);
    let series = crate::content::series_repo::get_by_id(
        &state.db.read_pool,
        &destination_series_id.unwrap_or(0).to_string(),
    )
    .await
    .map_err(|_| AppError::NotFound(format!("serie {:?} no encontrada", destination_series_id)))?;

    // --- Validar slug reservado ---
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

    // --- Validación de estado objetivo y transiciones de máquina de estados ---
    let new_status = match payload.status.as_deref() {
        Some(s) => s
            .parse::<EpisodeStatus>()
            .map_err(|e| AppError::Validation(format!("status inválido: {e}")))?,
        None => existing.status,
    };

    // Máquina de estados: from = existing.status, to = new_status
    let state_transition_valid = match (existing.status, new_status) {
        // draft puede ir a cualquier estado
        (EpisodeStatus::Draft, _) => true,
        // published puede ir a draft, scheduled, archived; published→published es no-op
        (EpisodeStatus::Published, EpisodeStatus::Published) => true,
        (EpisodeStatus::Published, EpisodeStatus::Draft) => true,
        (EpisodeStatus::Published, EpisodeStatus::Scheduled) => true,
        (EpisodeStatus::Published, EpisodeStatus::Archived) => true,
        // scheduled puede ir a draft, published, archived; scheduled→scheduled es no-op
        (EpisodeStatus::Scheduled, EpisodeStatus::Draft) => true,
        (EpisodeStatus::Scheduled, EpisodeStatus::Published) => true,
        (EpisodeStatus::Scheduled, EpisodeStatus::Scheduled) => true,
        (EpisodeStatus::Scheduled, EpisodeStatus::Archived) => true,
        // archived solo puede restaurarse a draft
        (EpisodeStatus::Archived, EpisodeStatus::Draft) => true,
        (EpisodeStatus::Archived, _) => false,
    };

    if !state_transition_valid {
        return Err(AppError::Validation(
            "transición de estado inválida".to_string(),
        ));
    }

    // --- Validar meta por tipo de serie DESTINO ---
    let meta_value = payload
        .meta
        .clone()
        .unwrap_or_else(|| serde_json::json!({}));
    validate_episode_meta_for_series(&series.r#type, &meta_value)?;

    let meta: EpisodeMeta = serde_json::from_value(meta_value).unwrap_or_default();

    // --- Parsear fechas del payload ---
    // Si el payload proporciona published_at o scheduled_at, deben ser RFC3339 válidos.
    // Si no son válidos → 400. Si no vienen del payload, usamos los valores existentes.
    let published_at_is_provided = payload.published_at.is_some();
    let scheduled_at_is_provided = payload.scheduled_at.is_some();

    let provided_published_at = if published_at_is_provided {
        payload
            .published_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
    } else {
        None
    };
    let provided_scheduled_at = if scheduled_at_is_provided {
        payload
            .scheduled_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
    } else {
        None
    };

    // Si el payload proporciona una fecha pero es inválida → 400
    if published_at_is_provided && provided_published_at.is_none() {
        return Err(AppError::Validation(
            "formato de published_at inválido, debe ser RFC3339".to_string(),
        ));
    }
    if scheduled_at_is_provided && provided_scheduled_at.is_none() {
        return Err(AppError::Validation(
            "formato de scheduled_at inválido, debe ser RFC3339".to_string(),
        ));
    }

    // Fechas efectivas: del payload si viene y es válida, si no la existente
    let effective_published_at = provided_published_at
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .or(existing.published_at);
    let effective_scheduled_at = provided_scheduled_at
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .or(existing.scheduled_at);

    // --- Reglas de fecha según estado objetivo ---
    // scheduled: exige scheduled_at efectiva
    if new_status == EpisodeStatus::Scheduled && effective_scheduled_at.is_none() {
        return Err(AppError::Validation(
            "episodes en estado scheduled requieren scheduled_at".to_string(),
        ));
    }
    // published: si no hay published_at efectiva, fijar ~now (UTC)
    let final_published_at =
        if new_status == EpisodeStatus::Published && effective_published_at.is_none() {
            Some(chrono::Utc::now())
        } else {
            effective_published_at
        };

    // --- Plantilla (#116): ausente conserva la actual; null/"" limpia (auto);
    // valor explícito debe ser seleccionable como episodes.template.
    let template = match resolve_episode_template(&state, payload.template).await? {
        // Campo ausente → conservar la plantilla actual.
        None => existing.template.clone(),
        Some(inner) => inner,
    };
    let input = NewEpisode {
        series_id: destination_series_id,
        number: payload.number.unwrap_or(existing.number),
        season: payload.season.unwrap_or(existing.season),
        slug,
        title: payload.title,
        content_md: payload.content_md.clone(),
        content_html: payload
            .content_html
            .clone()
            .unwrap_or_else(|| crate::markdown::render_markdown(&payload.content_md).html),
        excerpt: payload.excerpt,
        seo_title: payload.seo_title,
        seo_description: payload.seo_description,
        seo_json_ld: payload.seo_json_ld,
        status: new_status,
        published_at: final_published_at,
        scheduled_at: effective_scheduled_at,
        meta,
        sort_order: existing.sort_order,
        template,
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

#[derive(Debug, Deserialize)]
pub struct SearchEpisodesParams {
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    /// Filtro documentado; aceptado por compatibilidad de API (aún no aplicado en la consulta).
    #[allow(dead_code)]
    pub series_id: Option<i64>,
}

/// GET /api/admin/search — Búsqueda de episodios vía `episodes_fts` (FTS5).
///
/// Filtros opcionales: `q` (texto), `limit`, `offset`, `series_id`.
/// Respone: `{ items: [...], total, limit, offset }`.
pub async fn search_episodes(
    State(state): State<Arc<AppState>>,
    Query(params): Query<SearchEpisodesParams>,
) -> AppResult<impl IntoResponse> {
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let offset = params.offset.unwrap_or(0).max(0);
    let q_str = params.q.unwrap_or_default();
    let q = q_str.trim();

    let (items, total): (Vec<serde_json::Value>, i64) = if q.is_empty() {
        // Sin query, devolver todos episodios (paginado) ordenado por fecha desc.
        let rows = sqlx::query(
            "SELECT e.id, e.series_id, e.title, e.slug, e.number, e.season, \
                   e.excerpt, e.content_html, e.status, e.published_at, e.updated_at, \
                   e.scheduled_at, e.created_at, e.meta \
             FROM episodes e \
             ORDER BY COALESCE(e.published_at, e.created_at) DESC \
             LIMIT ? OFFSET ?",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&state.db.read_pool)
        .await?;

        let total_row = sqlx::query("SELECT COUNT(*) FROM episodes")
            .fetch_one(&state.db.read_pool)
            .await?;
        let total: i64 = total_row.try_get(0).unwrap_or(0);

        (rows.iter().map(|r| {
            let meta_json = r.try_get::<String, _>("meta").unwrap_or_else(|_| "{}".to_string());
            serde_json::json!({
                "id": r.try_get::<i64, _>("id").unwrap_or(0),
                "series_id": r.try_get::<i64, _>("series_id").unwrap_or(0),
                "title": r.try_get::<String, _>("title").unwrap_or_else(|_| "".to_string()),
                "slug": r.try_get::<String, _>("slug").unwrap_or_else(|_| "".to_string()),
                "number": r.try_get::<i64, _>("number").unwrap_or(0),
                "season": r.try_get::<i64, _>("season").unwrap_or(0),
                "excerpt": r.try_get::<String, _>("excerpt").unwrap_or_else(|_| "".to_string()),
                "content_html": r.try_get::<String, _>("content_html").unwrap_or_else(|_| "".to_string()),
                "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "draft".to_string()),
                "published_at": r.try_get::<Option<String>, _>("published_at").unwrap_or(None),
                "updated_at": r.try_get::<String, _>("updated_at").unwrap_or_else(|_| "".to_string()),
                "scheduled_at": r.try_get::<Option<String>, _>("scheduled_at").unwrap_or(None),
                "created_at": r.try_get::<String, _>("created_at").unwrap_or_else(|_| "".to_string()),
                "meta": serde_json::from_str::<serde_json::Value>(&meta_json).unwrap_or(serde_json::json!({})),
            })
        }).collect(), total)
    } else {
        // Con query, usa FTS5 ranking via episodes_fts.
        let query = r#"
            SELECT e.id, e.series_id, e.title, e.slug, e.number, e.season, \
                   e.excerpt, e.content_html, e.status, e.published_at, e.updated_at, \
                   e.scheduled_at, e.created_at, e.meta, \
                   bm25(episodes_fts) AS rank
            FROM episodes_fts f
            JOIN episodes e ON e.id = f.episode_id
            WHERE episodes_fts MATCH ?
            ORDER BY rank
            LIMIT ? OFFSET ?
        "#;

        let rows = sqlx::query(query)
            .bind(q)
            .bind(limit)
            .bind(offset)
            .fetch_all(&state.db.read_pool)
            .await?;

        // Para el total, cuenta matches sin paginado.
        let count_query = "SELECT COUNT(*) FROM episodes_fts WHERE episodes_fts MATCH ?";
        let count_row = sqlx::query(count_query)
            .bind(q)
            .fetch_one(&state.db.read_pool)
            .await?;
        let total = count_row.try_get::<i64, _>("COUNT(*)").unwrap_or(0);

        (rows.iter().map(|r| {
            let meta_json = r.try_get::<String, _>("meta").unwrap_or_else(|_| "{}".to_string());
            serde_json::json!({
                "id": r.try_get::<i64, _>("id").unwrap_or(0),
                "series_id": r.try_get::<i64, _>("series_id").unwrap_or(0),
                "title": r.try_get::<String, _>("title").unwrap_or_else(|_| "".to_string()),
                "slug": r.try_get::<String, _>("slug").unwrap_or_else(|_| "".to_string()),
                "number": r.try_get::<i64, _>("number").unwrap_or(0),
                "season": r.try_get::<i64, _>("season").unwrap_or(0),
                "excerpt": r.try_get::<String, _>("excerpt").unwrap_or_else(|_| "".to_string()),
                "content_html": r.try_get::<String, _>("content_html").unwrap_or_else(|_| "".to_string()),
                "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "draft".to_string()),
                "published_at": r.try_get::<Option<String>, _>("published_at").unwrap_or(None),
                "updated_at": r.try_get::<String, _>("updated_at").unwrap_or_else(|_| "".to_string()),
                "scheduled_at": r.try_get::<Option<String>, _>("scheduled_at").unwrap_or(None),
                "created_at": r.try_get::<String, _>("created_at").unwrap_or_else(|_| "".to_string()),
                "meta": serde_json::from_str::<serde_json::Value>(&meta_json).unwrap_or(serde_json::json!({})),
            })
        }).collect(), total)
    };

    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    })))
}
