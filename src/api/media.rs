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

pub async fn upload_media(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let cfg = state.settings.get().media.clone();
    let max_bytes: u64 = if cfg.max_size_mb > 0 {
        (cfg.max_size_mb as u64) * 1024 * 1024
    } else {
        0
    };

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
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::Validation(format!("Error leyendo fichero: {}", e)))?;
                if max_bytes > 0 && (bytes.len() as u64) > max_bytes {
                    return Err(AppError::PayloadTooLarge(format!(
                        "El fichero supera el máximo permitido de {} MB",
                        cfg.max_size_mb
                    )));
                }
                file_bytes = Some(bytes.to_vec());
            }
            Some("alt_text") => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                alt_text = Some(text);
            }
            Some("caption") => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                caption = Some(text);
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
