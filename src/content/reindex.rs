//! Reindex de contenido (Model B): recompila `content_html` de episodios y
//! páginas desde su `content_md`, y reconstruye el índice FTS5 `episodes_fts`.
//!
//! Usado por `skribo reindex` tras cambios en el pipeline de Markdown.

use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::markdown::render_markdown;

/// Recompila `content_html` de todos los episodios y páginas desde su
/// `content_md`, y reconstruye `episodes_fts`. Devuelve cuántas filas
/// (episodios + páginas) se recompilaron.
pub async fn reindex_all(pool: &SqlitePool) -> AppResult<u64> {
    let mut count: u64 = 0;

    // Episodios
    let episode_rows = sqlx::query("SELECT id, content_md FROM episodes ORDER BY id ASC")
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
    for row in &episode_rows {
        let id: i64 = row.try_get("id").unwrap_or(0);
        let md: String = row.try_get("content_md").unwrap_or_default();
        let html = render_markdown(&md).html;
        let res = sqlx::query(
            "UPDATE episodes SET content_html = ?, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(&html)
        .bind(id)
        .execute(pool)
        .await;
        if res.is_ok() {
            count += 1;
        }
    }

    // Páginas
    let page_rows = sqlx::query("SELECT id, content_md FROM pages ORDER BY id ASC")
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
    for row in &page_rows {
        let id: i64 = row.try_get("id").unwrap_or(0);
        let md: String = row.try_get("content_md").unwrap_or_default();
        let html = render_markdown(&md).html;
        let res = sqlx::query(
            "UPDATE pages SET content_html = ?, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(&html)
        .bind(id)
        .execute(pool)
        .await;
        if res.is_ok() {
            count += 1;
        }
    }

    // Reconstruir el índice FTS5 de episodios desde la tabla `episodes`.
    // `episodes_fts` no es external-content (guarda sus propias columnas), así
    // que se vacía y se repuebla en lugar de usar el comando 'rebuild'.
    sqlx::query("DELETE FROM episodes_fts")
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    sqlx::query(
        "INSERT INTO episodes_fts(rowid, series_id, episode_id, episode_number, season, title, content_html, meta) \
         SELECT id, series_id, id, number, season, title, content_html, meta FROM episodes",
    )
    .execute(pool)
    .await
    .map_err(AppError::Database)?;

    Ok(count)
}
