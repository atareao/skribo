//! Endpoint admin de subida de media (multipart).

use std::sync::Arc;

use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};

use crate::error::AppError;
use crate::media::{self, UploadInput};
use crate::web::AppState;

/// Lee un campo multipart de forma incremental cortando al superar `cap`.
async fn read_field_capped(
    mut field: axum::extract::multipart::Field<'_>,
    cap: u64,
    too_large: AppError,
) -> Result<Vec<u8>, AppError> {
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let chunk = field
            .chunk()
            .await
            .map_err(|e| AppError::Validation(format!("Error leyendo fichero: {}", e)))?;
        match chunk {
            Some(bytes) => {
                if (buf.len() as u64).saturating_add(bytes.len() as u64) > cap {
                    return Err(too_large);
                }
                buf.extend_from_slice(&bytes);
            }
            None => break,
        }
    }
    Ok(buf)
}

pub async fn upload_media(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let cfg = state.settings.get().media.clone();
    // max_size_mb validado > 0 en PUT settings; fallback defensivo a 25 MiB.
    let max_bytes: u64 = if cfg.max_size_mb > 0 {
        (cfg.max_size_mb as u64) * 1024 * 1024
    } else {
        25 * 1024 * 1024
    };
    // Techo generoso para campos de texto (alt_text/caption cortos por validación posterior).
    const MAX_TEXT_FIELD_BYTES: u64 = 16 * 1024;

    let mut file_bytes: Option<Vec<u8>> = None;
    let mut original_name = String::new();
    let mut alt_text: Option<String> = None;
    let mut caption: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::Validation(format!("Multipart inválido: {}", e)))?
    {
        match field.name() {
            Some("file") => {
                original_name = field.file_name().unwrap_or("upload").to_string();
                let bytes = read_field_capped(
                    field,
                    max_bytes,
                    AppError::PayloadTooLarge(format!(
                        "El fichero supera el máximo permitido de {} MB",
                        cfg.max_size_mb
                    )),
                )
                .await?;
                file_bytes = Some(bytes);
            }
            Some("alt_text") => {
                let raw = read_field_capped(
                    field,
                    MAX_TEXT_FIELD_BYTES,
                    AppError::Validation("alt_text demasiado largo".to_string()),
                )
                .await?;
                alt_text = Some(
                    String::from_utf8(raw)
                        .map_err(|e| AppError::Validation(format!("alt_text no UTF-8: {}", e)))?,
                );
            }
            Some("caption") => {
                let raw = read_field_capped(
                    field,
                    MAX_TEXT_FIELD_BYTES,
                    AppError::Validation("caption demasiado largo".to_string()),
                )
                .await?;
                caption = Some(
                    String::from_utf8(raw)
                        .map_err(|e| AppError::Validation(format!("caption no UTF-8: {}", e)))?,
                );
            }
            _ => {}
        }
    }

    let bytes =
        file_bytes.ok_or_else(|| AppError::Validation("Campo 'file' obligatorio".to_string()))?;

    let file = media::store_media(
        &state.db,
        &state.config.media_dir,
        &cfg.allowed_mime_types,
        &cfg.thumbnail_widths,
        UploadInput {
            original_name,
            bytes,
            alt_text,
            caption,
        },
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(crate::media::MediaFileResponse::from_file(file)),
    )
        .into_response())
}

use axum::extract::{Path, Query};
use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
pub struct ListMediaParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Payload de PATCH: `Option<Option<String>>` distingue campo ausente
/// (conservar) de `null` explícito (limpiar).
#[derive(Debug, Deserialize, Default)]
pub struct UpdateMediaPayload {
    #[serde(default)]
    pub alt_text: Option<Option<String>>,
    #[serde(default)]
    pub caption: Option<Option<String>>,
}

/// GET /api/admin/media — paginado con eco de limit/offset efectivos.
pub async fn list_media(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListMediaParams>,
) -> Result<Response, AppError> {
    // Mismo patrón que list_posts: limit<=0 → 20; offset<0 → 0.
    let limit = match params.limit {
        Some(l) if l > 0 => l,
        _ => 20,
    };
    let offset = params.offset.unwrap_or(0).max(0);
    let (files, total) = media::list_media_files(&state.db, limit, offset).await?;
    let items: Vec<crate::media::MediaFileResponse> =
        files.into_iter().map(|f| f.into_response()).collect();
    Ok(Json(serde_json::json!({
        "items": items,
        "total": total,
        "limit": limit,
        "offset": offset,
    }))
    .into_response())
}

/// GET /api/admin/media/{id}
pub async fn get_media(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let file = media::get_media_file(&state.db, &id).await?;
    Ok(Json(file.into_response()).into_response())
}

/// PATCH /api/admin/media/{id} — solo alt_text/caption.
pub async fn update_media(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateMediaPayload>,
) -> Result<Response, AppError> {
    let existing = media::get_media_file(&state.db, &id).await?;
    let alt_text = payload.alt_text.unwrap_or(existing.alt_text.clone());
    let caption = payload.caption.unwrap_or(existing.caption.clone());
    let updated = media::update_media_file(&state.db, &id, &alt_text, &caption).await?;
    Ok(Json(updated.into_response()).into_response())
}

/// DELETE /api/admin/media/{id} — original + variantes del disco y la fila.
/// La FK ON DELETE SET NULL deja las destacadas referenciantes a NULL.
pub async fn delete_media(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let file = media::get_media_file(&state.db, &id).await?;
    media::delete_media_files_on_disk(&state.config.media_dir, &file).await;
    media::delete_media_row(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
