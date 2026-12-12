//! Persistencia idempotente de posts importados desde WordPress.
//!
//! Reglas (grupo 5 del migrador):
//! - Upsert por `external_id` (`wp:<post_id>`): si ya existe, se omite.
//! - Colisión de `(post_type, slug)` con otro `external_id`: no se sobrescribe;
//!   se omite y se registra el motivo.
//! - Escritura transaccional por lotes en el `write_pool`.

use std::collections::HashMap;

use sqlx::{Row, SqlitePool};

use crate::content::db::normalize_and_validate_slug;
use crate::content::models::{PostStatus, PostType};
use crate::error::{AppError, AppResult};

use super::content::ConvertedContent;
use super::wxr::{map_post_type, map_status, mapped_status_to_post_status};
use super::WxrItem;

/// Resultado de persistir un único ítem.
#[derive(Debug, Clone)]
pub enum PersistOutcome {
    /// Fila creada.
    Created(Box<crate::content::Post>),
    /// Ya existía un post con el mismo `external_id` (idempotente).
    AlreadyImported {
        external_id: String,
        post_id: String,
    },
    /// Omitido sin modificar la BD (colisión de slug, estado no importable, etc.).
    Skipped { external_id: String, reason: String },
}

/// Resumen de un lote importado.
#[derive(Debug, Clone, Default)]
pub struct BatchReport {
    pub created: usize,
    pub already_imported: usize,
    pub skipped: Vec<SkippedItem>,
}

/// Ítem omitido con motivo.
#[derive(Debug, Clone)]
pub struct SkippedItem {
    pub external_id: String,
    pub reason: String,
}

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn external_id_for(item: &WxrItem) -> String {
    format!("wp:{}", item.post_id.trim())
}

fn normalize_imported_slug(raw: &str, external_id: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!(
            "slug vacío para {external_id}"
        )));
    }
    normalize_and_validate_slug(trimmed)
}

fn normalize_post_date(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn row_to_post(row: &sqlx::sqlite::SqliteRow) -> crate::content::Post {
    crate::content::Post {
        id: row.try_get("id").unwrap_or_default(),
        slug: row.try_get("slug").unwrap_or_default(),
        post_type: row.try_get("post_type").unwrap_or_default(),
        title: row.try_get("title").unwrap_or_default(),
        summary: row.try_get("summary").ok().flatten(),
        content_md: row.try_get("content_md").unwrap_or_default(),
        content_html: row.try_get("content_html").unwrap_or_default(),
        status: row.try_get("status").unwrap_or_default(),
        visibility: row.try_get("visibility").unwrap_or_default(),
        password_hash: row.try_get("password_hash").ok().flatten(),
        published_at: row.try_get("published_at").ok().flatten(),
        created_at: row.try_get("created_at").unwrap_or_default(),
        updated_at: row.try_get("updated_at").unwrap_or_default(),
        tutorial_id: row.try_get("tutorial_id").ok().flatten(),
        featured_media_id: row.try_get("featured_media_id").ok().flatten(),
        external_id: row.try_get("external_id").ok().flatten(),
        chapter_order: row.try_get("chapter_order").unwrap_or(0),
    }
}

const POST_COLUMNS: &str = "id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id";

async fn find_by_external_id(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    external_id: &str,
) -> AppResult<Option<String>> {
    let row = sqlx::query("SELECT id FROM posts WHERE external_id = ?")
        .bind(external_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row.map(|r| r.try_get::<String, _>("id").unwrap_or_default()))
}

async fn find_by_type_and_slug(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    post_type: &str,
    slug: &str,
) -> AppResult<Option<(String, Option<String>)>> {
    let row = sqlx::query("SELECT id, external_id FROM posts WHERE post_type = ? AND slug = ?")
        .bind(post_type)
        .bind(slug)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row.map(|r| {
        (
            r.try_get::<String, _>("id").unwrap_or_default(),
            r.try_get::<Option<String>, _>("external_id").ok().flatten(),
        )
    }))
}

async fn insert_post(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    post_type: PostType,
    status: PostStatus,
    slug: &str,
    external_id: &str,
) -> AppResult<crate::content::Post> {
    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();
    let published_at = if status == PostStatus::Published {
        normalize_post_date(&item.post_date).or_else(|| Some(now.clone()))
    } else {
        None
    };

    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'public', NULL, ?, ?, ?, NULL, NULL, 0, ?)",
    )
    .bind(&id)
    .bind(slug)
    .bind(post_type.as_str())
    .bind(&item.title)
    .bind(None::<String>)
    .bind(&converted.content_md)
    .bind(&converted.content_html)
    .bind(status.as_str())
    .bind(&published_at)
    .bind(&now)
    .bind(&now)
    .bind(external_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;

    let sql = format!("SELECT {POST_COLUMNS} FROM posts WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(&id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row_to_post(&row))
}

/// Persiste un ítem WXR dentro de una transacción abierta.
///
/// No hace commit ni rollback: el llamador controla la transacción (esto
/// permite componer lotes atómicos).
pub async fn persist_post_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
) -> AppResult<PersistOutcome> {
    let external_id = external_id_for(item);

    let mapped = map_status(&item.status);
    let Some(status) = mapped_status_to_post_status(mapped) else {
        return Ok(PersistOutcome::Skipped {
            external_id,
            reason: format!("estado de WordPress omitido: {}", item.status),
        });
    };

    let post_type = map_post_type(&item.post_type, custom_map);
    let slug = normalize_imported_slug(&item.slug, &external_id)?;

    if let Some(existing_id) = find_by_external_id(tx, &external_id).await? {
        return Ok(PersistOutcome::AlreadyImported {
            external_id,
            post_id: existing_id,
        });
    }

    if let Some((_existing_id, existing_external)) =
        find_by_type_and_slug(tx, post_type.as_str(), &slug).await?
    {
        let existing_external = existing_external.unwrap_or_else(|| "<none>".to_string());
        return Ok(PersistOutcome::Skipped {
            external_id,
            reason: format!(
                "colisión de slug ({}, {}) con otro post (external_id existente: {})",
                post_type.as_str(),
                slug,
                existing_external
            ),
        });
    }

    let post = insert_post(tx, item, converted, post_type, status, &slug, &external_id).await?;
    Ok(PersistOutcome::Created(Box::new(post)))
}

/// Persiste un ítem WXR de forma idempotente (transacción propia, autocommit).
pub async fn persist_post(
    pool: &SqlitePool,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
) -> AppResult<PersistOutcome> {
    let mut tx = pool.begin().await.map_err(AppError::Database)?;
    let outcome = persist_post_tx(&mut tx, item, converted, custom_map).await?;
    tx.commit().await.map_err(AppError::Database)?;
    Ok(outcome)
}

/// Persiste un lote de ítems WXR en una única transacción atómica.
///
/// Si cualquier error inesperado de BD ocurre, la transacción completa se
/// revierte (rollback por drop). Los ítems omitidos por reglas de negocio
/// (idempotencia/colisión/estado) se registran en el reporte, no abortan.
pub async fn persist_posts_batch(
    pool: &SqlitePool,
    items: &[WxrItem],
    custom_map: &HashMap<String, String>,
) -> AppResult<BatchReport> {
    let mut tx = pool.begin().await.map_err(AppError::Database)?;
    let mut report = BatchReport::default();

    for item in items {
        let converted = super::content::convert_wordpress_html(&item.content_html_raw)
            .map_err(|e| AppError::Internal(format!("conversión de contenido falló: {e}")))?;
        let outcome = persist_post_tx(&mut tx, item, &converted, custom_map).await?;
        match outcome {
            PersistOutcome::Created(_) => report.created += 1,
            PersistOutcome::AlreadyImported { .. } => report.already_imported += 1,
            PersistOutcome::Skipped {
                external_id,
                reason,
            } => report.skipped.push(SkippedItem {
                external_id,
                reason,
            }),
        }
    }

    tx.commit().await.map_err(AppError::Database)?;
    Ok(report)
}
