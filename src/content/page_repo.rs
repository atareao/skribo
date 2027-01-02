//! Page repository: CRUD + publish.
//! Uses sqlx raw queries (no macros) following db.rs patterns.

#![allow(dead_code)]

use sqlx::Row;
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::models::page::{Page, PageStatus};
use chrono::{DateTime, NaiveDateTime, Utc};

// Columnas de página para SELECT completo.
const PAGE_COLUMNS: &str = "id, slug, title, content_md, content_html,
    seo_title, seo_description, seo_json_ld, status, template,
    created_at, updated_at";

// Helper: parsear DateTime<Utc> desde string de SQLite (%Y-%m-%d %H:%M:%S).
fn parse_db_datetime(s: &str) -> DateTime<Utc> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
        .map(|dt| DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn page_status_to_str(s: PageStatus) -> &'static str {
    match s {
        PageStatus::Draft => "draft",
        PageStatus::Published => "published",
        PageStatus::Archived => "archived",
    }
}

fn page_status_from_str(s: &str) -> PageStatus {
    match s.to_lowercase().as_str() {
        "published" => PageStatus::Published,
        "archived" => PageStatus::Archived,
        _ => PageStatus::Draft,
    }
}

fn row_to_page(r: &sqlx::sqlite::SqliteRow) -> Page {
    Page {
        id: r.try_get("id").unwrap_or(0),
        slug: r.try_get("slug").unwrap_or_default(),
        title: r.try_get("title").unwrap_or_default(),
        content_md: r.try_get("content_md").unwrap_or_default(),
        content_html: r.try_get("content_html").unwrap_or_default(),
        seo_title: r.try_get("seo_title").ok().flatten(),
        seo_description: r.try_get("seo_description").ok().flatten(),
        seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
        status: page_status_from_str(
            r.try_get::<String, _>("status")
                .unwrap_or_else(|_| "published".to_string())
                .as_str(),
        ),
        template: r
            .try_get("template")
            .unwrap_or_else(|_| "page.html".to_string()),
        created_at: parse_db_datetime(
            r.try_get::<String, _>("created_at")
                .unwrap_or_else(|_| "".to_string())
                .as_str(),
        ),
        updated_at: parse_db_datetime(
            r.try_get::<String, _>("updated_at")
                .unwrap_or_else(|_| "".to_string())
                .as_str(),
        ),
        canonical_url: r.try_get("canonical_url").ok().flatten(),
        og_title: r.try_get("og_title").ok().flatten(),
        og_description: r.try_get("og_description").ok().flatten(),
        robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
        focus_keyword: r.try_get("focus_keyword").ok().flatten(),
    }
}

/// Nuevo page para creación.
#[derive(Debug, Clone)]
pub struct NewPage {
    pub slug: String,
    pub title: String,
    pub content_md: String,
    pub content_html: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,
    pub status: PageStatus,
    pub template: String,
}

fn map_db_error(e: sqlx::Error) -> AppError {
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().map(|c| c == "2067").unwrap_or(false)
            || (msg.contains("UNIQUE") && msg.contains("pages.slug"));
        if is_unique {
            return AppError::Conflict("slug ya existe para esta pagina".to_string());
        }
    }
    AppError::Database(e)
}

pub async fn create(pool: &SqlitePool, input: &NewPage) -> AppResult<Page> {
    let slug = input.slug.trim().to_lowercase();
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let result = sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html,
            seo_title, seo_description, seo_json_ld, status, template,
            created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&slug)
    .bind(&input.title)
    .bind(&input.content_md)
    .bind(&input.content_html)
    .bind(&input.seo_title)
    .bind(&input.seo_description)
    .bind(&input.seo_json_ld)
    .bind(page_status_to_str(input.status))
    .bind(&input.template)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_slug(pool, &slug).await
}

/// Obtiene una página por ID.
pub async fn get_by_id(pool: &SqlitePool, id: &str) -> AppResult<Page> {
    let sql = format!("SELECT {PAGE_COLUMNS} FROM pages WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(row_to_page(&r)),
        None => Err(AppError::NotFound(format!("página {id} no encontrada"))),
    }
}

/// Obtiene una página por slug (búsqueda global única).
pub async fn get_by_slug(pool: &SqlitePool, slug: &str) -> AppResult<Page> {
    let sql = format!("SELECT {PAGE_COLUMNS} FROM pages WHERE slug = ?");
    let row = sqlx::query(&sql)
        .bind(slug)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(row_to_page(&r)),
        None => Err(AppError::NotFound(format!("página {slug} no encontrada"))),
    }
}

/// Lista páginas con filtro de status opcional.
pub async fn list(pool: &SqlitePool, status: Option<PageStatus>) -> AppResult<Vec<Page>> {
    let mut where_clauses: Vec<&str> = Vec::new();
    if status.is_some() {
        where_clauses.push("status = ?");
    }
    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", where_clauses.join(" AND "))
    };
    let sql = format!("SELECT {PAGE_COLUMNS} FROM pages{where_sql} ORDER BY created_at DESC");

    let mut q = sqlx::query(&sql);
    if let Some(s) = status {
        q = q.bind(page_status_to_str(s));
    }
    let rows = q.fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.iter().map(row_to_page).collect())
}

/// Lista páginas con filtro de status opcional, búsqueda por título (`q`,
/// LIKE) y paginación (limit/offset). Devuelve `(items, total)`: `total` es
/// el número TOTAL de páginas que matchean el filtro (sin paginar), para que
/// el frontend calibre la paginación. Mismo patrón que
/// `episode_repo::list_by_series`.
pub async fn list_paginated(
    pool: &SqlitePool,
    status: Option<PageStatus>,
    q: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Page>, i64)> {
    let mut where_clauses: Vec<String> = Vec::new();
    let mut binds: Vec<String> = Vec::new();

    if let Some(s) = status {
        where_clauses.push("status = ?".to_string());
        binds.push(page_status_to_str(s).to_string());
    }
    if let Some(q) = q.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        where_clauses.push("title LIKE '%' || ? || '%'".to_string());
        binds.push(q.to_string());
    }

    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", where_clauses.join(" AND "))
    };

    // Total real con los mismos filtros (sin paginar).
    let count_sql = format!("SELECT COUNT(*) as cnt FROM pages{where_sql}");
    let mut cq = sqlx::query(&count_sql);
    for b in &binds {
        cq = cq.bind(b);
    }
    let count_row = cq.fetch_one(pool).await.map_err(AppError::Database)?;
    let total: i64 = count_row.try_get("cnt").unwrap_or(0);

    // Página solicitada.
    let sql = format!(
        "SELECT {PAGE_COLUMNS} FROM pages{where_sql} ORDER BY created_at DESC LIMIT ? OFFSET ?"
    );
    let mut query = sqlx::query(&sql);
    for b in &binds {
        query = query.bind(b);
    }
    query = query.bind(limit).bind(offset);
    let rows = query.fetch_all(pool).await.map_err(AppError::Database)?;
    Ok((rows.iter().map(row_to_page).collect(), total))
}

/// Actualiza una página.
pub async fn update(pool: &SqlitePool, id: &str, input: &NewPage) -> AppResult<Page> {
    let _existing = get_by_id(pool, id).await?;

    let slug = input.slug.trim().to_lowercase();
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let result = sqlx::query(
        "UPDATE pages SET slug = ?, title = ?, content_md = ?, content_html = ?,
            seo_title = ?, seo_description = ?, seo_json_ld = ?, status = ?,
            template = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&slug)
    .bind(&input.title)
    .bind(&input.content_md)
    .bind(&input.content_html)
    .bind(&input.seo_title)
    .bind(&input.seo_description)
    .bind(&input.seo_json_ld)
    .bind(page_status_to_str(input.status))
    .bind(&input.template)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_id(pool, id).await
}

/// Elimina una página.
pub async fn delete(pool: &SqlitePool, id: &str) -> AppResult<()> {
    let _ = get_by_id(pool, id).await?;

    sqlx::query("DELETE FROM pages WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

    Ok(())
}

/// Publica una página (establece status = Published y actualiza updated_at).
pub async fn publish(pool: &SqlitePool, id: &str) -> AppResult<Page> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let id_num: i64 = id
        .parse()
        .map_err(|_| AppError::NotFound(format!("página {id} no encontrado")))?;

    let _ = sqlx::query("UPDATE pages SET status = ?, updated_at = ? WHERE id = ?")
        .bind(page_status_to_str(PageStatus::Published))
        .bind(&now)
        .bind(id_num)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

    get_by_id(pool, id).await
}
