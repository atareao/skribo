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
    let example_post = serde_json::json!({
        "title": "Título de ejemplo",
        "slug": "ejemplo",
        "post_type": "post",
        "summary": "Resumen de ejemplo",
        "content_html": "<p>Contenido de ejemplo.</p>",
        "url": "/post/ejemplo/",
        "published_at": "2026-01-01 00:00:00",
        "updated_at": "2026-01-01 00:00:00",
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
        "post": example_post,
        "tutorial": {
            "title": "Tutorial de ejemplo",
            "slug": "tutorial-ejemplo",
            "content_html": "<p>Introducción del tutorial.</p>",
        },
        "chapters": [
            { "title": "Capítulo 1", "url": "/tutorial/tutorial-ejemplo/capitulo-1/", "slug": "capitulo-1" }
        ],
        "podcast": {
            "audio_url": "https://example.com/audio.mp3",
            "audio_type": "audio/mpeg",
            "duration_seconds": 60,
            "episode_number": 1,
            "season_number": 1,
            "episode_type": "full",
            "explicit": false,
        },
        "software": {
            "version": "1.0.0",
            "license": "GPL-3.0",
            "repository_url": "https://example.com/repo",
            "download_url": "https://example.com/download",
            "platform": "Linux",
            "architecture": "x86_64",
        },
        "term": { "name": "Categoría de ejemplo", "slug": "categoria-ejemplo", "taxonomy": "category" },
        "posts": [example_post],
        "results": [example_post],
        "query": "",
        "page": 1,
        "total_pages": 1,
        "has_prev": false,
        "has_next": false,
        "prev_url": "",
        "next_url": "",
    })
}

/// Contexto real cuando se pasa `slug`: busca el contenido publicado por slug
/// (cualquier tipo) y sustituye `post`/`tutorial`/`term` en la fixture.
async fn preview_context(state: &AppState, slug: Option<&str>) -> AppResult<serde_json::Value> {
    let mut ctx = fixture_context();
    let Some(slug) = slug else {
        return Ok(ctx);
    };
    let row = sqlx::query(
        "SELECT id, slug, post_type, title, summary, content_html, published_at, updated_at \
         FROM posts WHERE slug = ? AND status = 'published' AND visibility = 'public' \
         ORDER BY post_type LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(&state.db.read_pool)
    .await?;
    let Some(row) = row else {
        return Err(AppError::NotFound(format!(
            "contenido no encontrado: {slug}"
        )));
    };
    use sqlx::Row;
    let post_id: String = row.try_get("id").unwrap_or_default();
    let title: String = row.try_get("title").unwrap_or_default();
    let post_type: String = row.try_get("post_type").unwrap_or_default();
    let url = match post_type.as_str() {
        "page" => format!("/page/{slug}/"),
        "note" => format!("/note/{slug}/"),
        "podcast" => format!("/podcast/{slug}/"),
        "software" => format!("/software/{slug}/"),
        "tutorial" => format!("/tutorial/{slug}/"),
        "chapter" => format!("/tutorial/{slug}/"),
        _ => format!("/post/{slug}/"),
    };
    let real = serde_json::json!({
        "title": title,
        "slug": row.try_get::<String, _>("slug").unwrap_or_default(),
        "post_type": post_type,
        "summary": row.try_get::<Option<String>, _>("summary").ok().flatten(),
        "content_html": row.try_get::<String, _>("content_html").unwrap_or_default(),
        "published_at": row.try_get::<Option<String>, _>("published_at").ok().flatten(),
        "updated_at": row.try_get::<Option<String>, _>("updated_at").ok().flatten(),
        "url": url,
    });
    if let Some(obj) = ctx.as_object_mut() {
        obj.insert("post".to_string(), real.clone());
        if real["post_type"] == "tutorial" {
            obj.insert("tutorial".to_string(), real.clone());
        }
        if real["post_type"] == "podcast" {
            if let Ok(Some(meta)) =
                crate::content::get_podcast_meta(&state.db.read_pool, &post_id).await
            {
                if let Ok(v) = serde_json::to_value(&meta) {
                    obj.insert("podcast".to_string(), v);
                }
            }
        }
        if real["post_type"] == "software" {
            if let Ok(Some(meta)) =
                crate::content::get_software_meta(&state.db.read_pool, &post_id).await
            {
                if let Ok(v) = serde_json::to_value(&meta) {
                    obj.insert("software".to_string(), v);
                }
            }
        }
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
    Ok(ctx)
}

pub async fn list_templates(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> AppResult<impl IntoResponse> {
    // Paginación efectiva: limit <= 0 → default 20; offset negativo → 0.
    // La respuesta ecoa estos valores efectivos (no los solicitados anómalos).
    let limit = match params.limit {
        Some(l) if l > 0 => l,
        _ => 20,
    };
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
