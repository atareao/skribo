//! Handlers admin para edición de plantillas públicas (BD + preview en vivo).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Extension, Json,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::api::auth::AdminEmail;
use crate::content::templates as repo;
use crate::error::{AppError, AppResult};
use crate::public::templates::{
    build_candidate_environment, embedded_source, is_allowlisted, is_valid_custom_template_name,
    validate_candidate,
};
use crate::web::AppState;

async fn require_known(state: &AppState, name: &str) -> AppResult<()> {
    if is_allowlisted(name) || repo::exists_custom_template(&state.db.read_pool, name).await? {
        Ok(())
    } else {
        Err(AppError::NotFound(format!(
            "plantilla no encontrada: {name}"
        )))
    }
}

#[derive(Debug, Deserialize)]
pub struct PutTemplatePayload {
    pub source: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTemplatePayload {
    pub name: String,
    pub source: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewPayload {
    pub source: String,
    pub slug: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ListParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Contexto fixture de ejemplo para preview sin slug.
fn fixture_context() -> serde_json::Value {
    let example_episode = serde_json::json!({
        "title": "Título de ejemplo",
        "slug": "ejemplo",
        "number": 1,
        "season": 1,
        "content_html": "<p>Contenido de ejemplo.</p>",
        "url": "/serie/ejemplo/1/",
        "series_slug": "serie",
        "published_at": "2026-01-01 00:00:00",
        "updated_at": "2026-01-01 00:00:00",
        "meta": {},
    });
    serde_json::json!({
        "site_name": "Skribo (preview)",
        "site_description": "Vista previa de plantilla",
        "page_title": "Ejemplo",
        "full_title": "Ejemplo - Skribo (preview)",
        "google_site_verification": "",
        "bing_site_verification": "",
        "umami_script_url": "",
        "umami_website_id": "",
        "meta_description": "Vista previa de plantilla",
        "canonical": "http://localhost/preview/",
        "og_type": "website",
        "og_title": "Ejemplo",
        "og_description": "Vista previa de plantilla",
        "og_image": null,
        "json_ld": "",
        "robots_noindex": false,
        "episode": example_episode,
        "page": {
            "title": "Página de ejemplo",
            "slug": "pagina-ejemplo",
            "content_html": "<p>Contenido de página.</p>",
            "url": "/pagina-ejemplo/",
        },
        "episodes": [example_episode],
        "results": [example_episode],
        "query": "",
        "page_num": 1,
        "total_pages": 1,
        "has_prev": false,
        "has_next": false,
        "prev_url": "",
        "next_url": "",
    })
}

/// Contexto real cuando se pasa `slug`: busca episodios o páginas publicadas por slug
/// y sustituye el contexto del fixture.
async fn preview_context(state: &AppState, slug: Option<&str>) -> AppResult<serde_json::Value> {
    let mut ctx = fixture_context();
    let Some(slug) = slug else {
        return Ok(ctx);
    };
    
    use sqlx::Row;
    
    // Try episodios primero
    let ep_row = sqlx::query(
        "SELECT e.id, s.slug AS series_slug, e.slug, e.title, e.number, e.season, e.content_html, \
               e.published_at, e.updated_at, e.meta \
         FROM episodes e \
         JOIN series s ON e.series_id = s.id \
         WHERE e.slug = ? AND e.status = 'published' \
         ORDER BY e.published_at DESC LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(&state.db.read_pool)
    .await?;
    
    if let Some(row) = ep_row {
        let title: String = row.try_get("title").unwrap_or_default();
        let slug_ep: String = row.try_get("slug").unwrap_or_default();
        let number: i64 = row.try_get::<i64, _>("number").unwrap_or(1);
        let season: i64 = row.try_get::<i64, _>("season").unwrap_or(1);
        let series_slug: String = row.try_get("series_slug").unwrap_or_default();
        let content_html: String = row.try_get("content_html").unwrap_or_default();
        let meta_json: String = row.try_get("meta").unwrap_or("{}");
        
        let real = serde_json::json!({
            "title": title,
            "slug": slug_ep,
            "number": number,
            "season": season,
            "content_html": content_html,
            "published_at": row.try_get::<Option<String>, _>("published_at").ok().flatten(),
            "updated_at": row.try_get::<Option<String>, _>("updated_at").ok().flatten(),
            "url": crate::public::urls::episode_public_url(&series_slug, &slug_ep, number as u32),
            "series_slug": series_slug,
            "meta": serde_json::from_str::<serde_json::Value>(meta_json).unwrap_or(serde_json::json!({})),
        });
        
        if let Some(obj) = ctx.as_object_mut() {
            obj.insert("episode".to_string(), real.clone());
            obj.insert("page_title".to_string(), real["title"].clone());
            obj.insert("full_title".to_string(), real["title"].clone());
            obj.insert(
                "canonical".to_string(),
                serde_json::json!(format!(
                    "http://localhost{}",
                    real["url"].as_str().unwrap_or("")
                )),
            );
        }
        return Ok(ctx);
    }
    
    // Try páginas
    let page_row = sqlx::query(
        "SELECT p.id, p.slug, p.title, p.content_html, p.published_at, p.updated_at \
         FROM pages p \
         WHERE p.slug = ? AND p.status = 'published' \
         LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(&state.db.read_pool)
    .await?;
    
    if let Some(row) = page_row {
        let title: String = row.try_get("title").unwrap_or_default();
        let slug_page: String = row.try_get("slug").unwrap_or_default();
        let content_html: String = row.try_get("content_html").unwrap_or_default();
        
        let real = serde_json::json!({
            "title": title,
            "slug": slug_page,
            "content_html": content_html,
            "published_at": row.try_get::<Option<String>, _>("published_at").ok().flatten(),
            "updated_at": row.try_get::<Option<String>, _>("updated_at").ok().flatten(),
            "url": format!("/{slug_page}/"),
        });
        
        if let Some(obj) = ctx.as_object_mut() {
            obj.insert("page".to_string(), real.clone());
            obj.insert("page_title".to_string(), real["title"].clone());
            obj.insert("full_title".to_string(), real["title"].clone());
            obj.insert(
                "canonical".to_string(),
                serde_json::json!(format!(
                    "http://localhost{}",
                    real["url"].as_str().unwrap_or("")
                )),
            );
        }
        return Ok(ctx);
    }
    
    Err(AppError::NotFound(format!(
        "contenido no encontrado: {slug}"
    )))
}

pub async fn list_templates(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> AppResult<impl IntoResponse> {
    // Paginación efectiva: default 20 si falta/<=0 y cota MAX_LIST_LIMIT;
    // la respuesta ecoa el valor efectivo (lo servido), no el solicitado.
    let limit = crate::css::clamp_list_limit(params.limit.unwrap_or(0));
    let offset = params.offset.unwrap_or(0).max(0);
    let (items, total) = repo::list_templates(&state.db.read_pool, limit, offset).await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    })))
}

pub async fn get_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> AppResult<impl IntoResponse> {
    require_known(&state, &name).await?;
    let detail = repo::get_template_detail(&state.db.read_pool, &name).await?;
    Ok(Json(detail))
}

pub async fn create_template(
    State(state): State<Arc<AppState>>,
    email: Option<Extension<AdminEmail>>,
    Json(payload): Json<CreateTemplatePayload>,
) -> AppResult<impl IntoResponse> {
    let raw_name = payload.name.as_str();
    if raw_name.trim() != raw_name {
        return Err(AppError::Validation(format!(
            "nombre de plantilla inválido: {raw_name} (no debe contener espacios al inicio/fin)"
        )));
    }
    let name = raw_name;
    if !is_valid_custom_template_name(name) {
        return Err(AppError::Validation(format!(
            "nombre de plantilla inválido: {name} (usa ^[a-z0-9]+(?:[-_][a-z0-9]+)*\\.html$, máx 80 chars)"
        )));
    }
    if is_allowlisted(name) || repo::exists_custom_template(&state.db.read_pool, name).await? {
        return Err(AppError::Conflict(format!(
            "la plantilla ya existe: {name}"
        )));
    }

    // Lock: serializa validate+publish+reload para evitar divergencia.
    let _guard = state.templates.lock_mutation().await;
    // Re-chequeo dentro del lock: un perdedor que pasó el pre-check antes de
    // que el ganador persistiera debe recibir 409 aunque su source sea inválida
    // (no 400 por validar antes de detectar el duplicado).
    if is_allowlisted(name) || repo::exists_custom_template(&state.db.read_pool, name).await? {
        return Err(AppError::Conflict(format!(
            "la plantilla ya existe: {name}"
        )));
    }
    let overrides = state.templates.current_overrides().await?;
    validate_candidate(&overrides, name, &payload.source)
        .map_err(|e| AppError::Validation(format!("plantilla {name} no compila: {e}")))?;

    let created_by = email.map(|Extension(e)| e.0);
    let version = repo::create_custom_template(
        &state.db.write_pool,
        name,
        &payload.source,
        payload.note.as_deref(),
        created_by.as_deref(),
    )
    .await?;
    state.templates.reload().await?;
    ensure_active(&state, name, &payload.source).await?;
    Ok((StatusCode::CREATED, Json(version)))
}

pub async fn put_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    email: Option<Extension<AdminEmail>>,
    Json(payload): Json<PutTemplatePayload>,
) -> AppResult<impl IntoResponse> {
    require_known(&state, &name).await?;
    // Lock: serializa validate+publish+reload para que dos mutaciones
    // concurrentes no validen contra el mismo snapshot y diverjan DB/runtime.
    let _guard = state.templates.lock_mutation().await;
    // Validar el entorno candidato completo ANTES de persistir nada.
    let overrides = state.templates.current_overrides().await?;
    validate_candidate(&overrides, &name, &payload.source)
        .map_err(|e| AppError::Validation(format!("plantilla {name} no compila: {e}")))?;

    let created_by = email.map(|Extension(e)| e.0);
    let version = repo::publish_version(
        &state.db.write_pool,
        &name,
        &payload.source,
        payload.note.as_deref(),
        created_by.as_deref(),
    )
    .await?;
    state.templates.reload().await?;
    ensure_active(&state, &name, &payload.source).await?;
    Ok(Json(version))
}

pub async fn preview_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(payload): Json<PreviewPayload>,
) -> AppResult<impl IntoResponse> {
    require_known(&state, &name).await?;
    let overrides = state.templates.current_overrides().await?;
    let env = build_candidate_environment(&overrides, &name, &payload.source)
        .map_err(|e| AppError::Validation(format!("plantilla {name} no compila: {e}")))?;
    let ctx = preview_context(&state, payload.slug.as_deref()).await?;
    let tmpl = env
        .get_template(&name)
        .map_err(|e| AppError::Validation(format!("plantilla {name} no compila: {e}")))?;
    let html = tmpl
        .render(&ctx)
        .map_err(|e| AppError::Validation(format!("error renderizando {name}: {e}")))?;
    Ok(Json(serde_json::json!({ "html": html })))
}

pub async fn list_versions(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> AppResult<impl IntoResponse> {
    require_known(&state, &name).await?;
    let items = repo::list_versions(&state.db.read_pool, &name).await?;
    Ok(Json(serde_json::json!({ "items": items })))
}

pub async fn restore_version(
    State(state): State<Arc<AppState>>,
    Path((name, version_num)): Path<(String, i64)>,
    email: Option<Extension<AdminEmail>>,
) -> AppResult<impl IntoResponse> {
    require_known(&state, &name).await?;
    // Lock: evita la carrera validate→publish→reload entre mutaciones.
    let _guard = state.templates.lock_mutation().await;
    // Leer el source histórico y validarlo contra el entorno candidato
    // ACTUAL ANTES de publicar. Un source que compilaba antes puede no
    // compilar hoy (p. ej. si base.html cambió). Sin esta validación la BD
    // quedaría marcada vigente pero el runtime caería a fallback embebido.
    let source = repo::version_source(&state.db.read_pool, &name, version_num).await?;
    let overrides = state.templates.current_overrides().await?;
    validate_candidate(&overrides, &name, &source).map_err(|e| {
        AppError::Validation(format!(
            "plantilla {name} no compila al restaurar v{version_num}: {e}"
        ))
    })?;

    let created_by = email.map(|Extension(e)| e.0);
    let note = format!("restaurada desde v{version_num}");
    let version = repo::publish_version(
        &state.db.write_pool,
        &name,
        &source,
        Some(&note),
        created_by.as_deref(),
    )
    .await?;
    state.templates.reload().await?;
    ensure_active(&state, &name, &source).await?;
    Ok(Json(version))
}

pub async fn reset_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    email: Option<Extension<AdminEmail>>,
) -> AppResult<impl IntoResponse> {
    if !is_allowlisted(&name) {
        if repo::exists_custom_template(&state.db.read_pool, &name).await? {
            return Err(AppError::Validation(format!(
                "la plantilla ad-hoc no tiene original embebido: {name}"
            )));
        }
        return Err(AppError::NotFound(format!(
            "plantilla no encontrada: {name}"
        )));
    }
    let _guard = state.templates.lock_mutation().await;
    // Reset publica el embebido actual. Se valida igual que cualquier
    // candidato por consistencia (un entorno con overrides corruptos en
    // otras plantillas podría hacerlo fallar; en tal caso mejor 400 claro
    // que persistir y activar fallback silencioso).
    let source = embedded_source(&name).unwrap_or_default();
    let overrides = state.templates.current_overrides().await?;
    validate_candidate(&overrides, &name, &source).map_err(|e| {
        AppError::Validation(format!("plantilla {name} no compila al resetear: {e}"))
    })?;
    let created_by = email.map(|Extension(e)| e.0);
    let version = repo::publish_version(
        &state.db.write_pool,
        &name,
        &source,
        Some("reset al original"),
        created_by.as_deref(),
    )
    .await?;
    state.templates.reload().await?;
    ensure_active(&state, &name, &source).await?;
    Ok(Json(version))
}

pub async fn delete_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> AppResult<impl IntoResponse> {
    let _guard = state.templates.lock_mutation().await;
    repo::delete_custom_template(&state.db.write_pool, &name).await?;
    state.templates.reload().await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Verificación post-reload: confirma que la fuente publicada quedó activa
/// en el entorno efectivo. Si no (p. ej. un override corrupto externo lo
/// impidió), devuelve 409 para no mentir con un 200 divergente.
async fn ensure_active(state: &AppState, name: &str, expected_source: &str) -> AppResult<()> {
    if state
        .templates
        .published_is_active(name, expected_source)
        .await?
    {
        Ok(())
    } else {
        Err(AppError::Conflict(format!(
            "la plantilla {name} se publicó pero no quedó activa en el runtime; revisa overrides conflictivos"
        )))
    }
}
