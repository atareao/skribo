//! Series repository: CRUD + list + reorder.
//! Uses sqlx raw queries (no macros) following db.rs patterns.

#![allow(dead_code)]

use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::models::series::{Series, SeriesStatus, SeriesType};

// Nueva serie para creacion
#[derive(Debug, Clone, Default)]
pub struct NewSeries {
    pub slug: String,
    pub r#type: SeriesType,
    pub title: String,
    pub description: Option<String>,
    pub description_html: Option<String>,
    pub cover_image: Option<String>,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,
    pub intro_content_md: Option<String>,
    pub intro_content_html: Option<String>,
    pub allow_comments_on_intro: bool,
    pub default_season: i16,
    pub status: SeriesStatus,
    /// Plantilla de la landing (`None` → `'series.html'` en create).
    pub template: Option<String>,
    /// Plantilla por defecto de los episodios (`None` → NULL/auto).
    pub episode_template: Option<String>,
}

/// Query para columnas de serie.
const SERIES_COLUMNS: &str = "id, slug, type, title, description, description_html,
    cover_image, seo_title, seo_description, seo_json_ld, intro_content_md,
    intro_content_html, allow_comments_on_intro, default_season, sort_order,
    status, created_at, updated_at, template, episode_template";

// Normaliza y valida un slug de serie.
pub fn normalize_series_slug(raw: &str) -> AppResult<String> {
    let slug = raw.trim().to_lowercase();
    if slug.is_empty() {
        return Err(AppError::Validation("slug es requerido".to_string()));
    }
    let mut chars = slug.chars().peekable();
    let mut prev_dash = false;
    let mut first = true;
    for ch in chars.by_ref() {
        let ok = ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-';
        if !ok {
            return Err(AppError::Validation(
                "slug inválido: solo se permiten minúsculas ASCII, dígitos y guiones".to_string(),
            ));
        }
        if ch == '-' {
            if first || prev_dash {
                return Err(AppError::Validation(
                    "slug inválido: no puede empezar/terminar con guion ni tener guiones dobles"
                        .to_string(),
                ));
            }
            prev_dash = true;
        } else {
            prev_dash = false;
        }
        first = false;
    }
    if prev_dash {
        return Err(AppError::Validation(
            "slug inválido: no puede terminar con guion".to_string(),
        ));
    }
    Ok(slug)
}

// Crea una serie.
pub async fn create(pool: &SqlitePool, input: &NewSeries) -> AppResult<Series> {
    let slug = normalize_series_slug(&input.slug)?;

    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let result = sqlx::query(
        "INSERT INTO series (slug, type, title, description, description_html,
            cover_image, seo_title, seo_description, seo_json_ld, intro_content_md,
            intro_content_html, allow_comments_on_intro, default_season, sort_order,
            status, created_at, updated_at, template, episode_template)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&slug)
    .bind(input.r#type.to_string().as_str())
    .bind(&input.title)
    .bind(&input.description)
    .bind(&input.description_html)
    .bind(&input.cover_image)
    .bind(&input.seo_title)
    .bind(&input.seo_description)
    .bind(&input.seo_json_ld)
    .bind(&input.intro_content_md)
    .bind(&input.intro_content_html)
    .bind(input.allow_comments_on_intro)
    .bind(input.default_season)
    .bind(0) // sort_order inicial
    .bind(input.status.to_string())
    .bind(&now)
    .bind(&now)
    .bind(
        input
            .template
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or("series.html"),
    )
    .bind(input.episode_template.as_deref())
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    // Devolvemos la serie por slug (más simple que last_insert_rowid)
    get_by_slug(pool, &slug).await
}

/// Obtiene una serie por ID.
pub async fn get_by_id(pool: &SqlitePool, id: &str) -> AppResult<Series> {
    let sql = format!("SELECT {SERIES_COLUMNS} FROM series WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(map_series_row(&r)),
        None => Err(AppError::NotFound(format!("series {id} no encontrado"))),
    }
}

/// Obtiene una serie por slug.
pub async fn get_by_slug(pool: &SqlitePool, slug: &str) -> AppResult<Series> {
    let sql = format!("SELECT {SERIES_COLUMNS} FROM series WHERE slug = ?");
    let row = sqlx::query(&sql)
        .bind(slug)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(map_series_row(&r)),
        None => Err(AppError::NotFound(format!("series {slug} no encontrado"))),
    }
}

// Lista series con filtros opcionales y paginación opcional (limit/offset).
// `q` filtra por título (LIKE parcial; SQLite es case-insensitive para ASCII).
// Devuelve `(items, total)`: `total` es el recuento real con los mismos
// filtros (COUNT), no `items.len()`. Sin `limit` se devuelve todo. Cada item
// lleva `episodes_count` y `last_episode_at` (agregados de `episodes`).
pub async fn list(
    pool: &SqlitePool,
    r#type: Option<SeriesType>,
    status: Option<SeriesStatus>,
    q: Option<&str>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<(Vec<Series>, i64)> {
    let mut where_clauses: Vec<String> = Vec::new();
    let mut binds: Vec<String> = Vec::new();

    if let Some(t) = r#type.as_ref() {
        where_clauses.push("type = ?".to_string());
        binds.push(t.to_string());
    }
    if let Some(s) = status.as_ref() {
        where_clauses.push("status = ?".to_string());
        binds.push(s.to_string());
    }
    if let Some(title_q) = q.map(str::trim).filter(|s| !s.is_empty()) {
        where_clauses.push("title LIKE ?".to_string());
        binds.push(format!("%{title_q}%"));
    }

    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", where_clauses.join(" AND "))
    };

    // Total real con los mismos filtros.
    let count_sql = format!("SELECT COUNT(*) as cnt FROM series{where_sql}");
    let mut cq = sqlx::query(&count_sql);
    for b in &binds {
        cq = cq.bind(b);
    }
    let count_row = cq.fetch_one(pool).await.map_err(AppError::Database)?;
    let total: i64 = sqlx::Row::get(&count_row, "cnt");

    // Página solicitada, con agregados de episodios por serie.
    let limit = limit.filter(|l| *l > 0);
    let offset = offset.filter(|o| *o > 0);
    let mut page_sql = format!(
        "SELECT {SERIES_COLUMNS},
            (SELECT COUNT(*) FROM episodes e WHERE e.series_id = series.id) AS episodes_count,
            (SELECT MAX(COALESCE(e.published_at, e.created_at)) FROM episodes e WHERE e.series_id = series.id) AS last_episode_at
         FROM series{where_sql} ORDER BY sort_order, created_at DESC"
    );
    if limit.is_some() {
        page_sql.push_str(" LIMIT ?");
    }
    if offset.is_some() {
        page_sql.push_str(" OFFSET ?");
    }
    let mut query = sqlx::query(&page_sql);
    for b in &binds {
        query = query.bind(b);
    }
    if let Some(l) = limit {
        query = query.bind(l);
    }
    if let Some(o) = offset {
        query = query.bind(o);
    }

    let rows = query.fetch_all(pool).await.map_err(AppError::Database)?;
    Ok((rows.iter().map(map_series_row).collect(), total))
}

// Lista series por tipo.
pub async fn list_by_type(pool: &SqlitePool, r#type: SeriesType) -> AppResult<(Vec<Series>, i64)> {
    list(pool, Some(r#type), None, None, None, None).await
}

// Actualiza una serie.
pub async fn update(pool: &SqlitePool, id: &str, input: &NewSeries) -> AppResult<Series> {
    // Verificar existencia
    let _existing = get_by_id(pool, id).await?;

    let slug = normalize_series_slug(&input.slug)?;
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let result = sqlx::query(
        "UPDATE series SET slug = ?, type = ?, title = ?, description = ?,
            description_html = ?, cover_image = ?, seo_title = ?, seo_description = ?,
            seo_json_ld = ?, intro_content_md = ?, intro_content_html = ?,
            allow_comments_on_intro = ?, default_season = ?, status = ?,
            template = COALESCE(NULLIF(?, ''), 'series.html'),
            episode_template = ?,
            updated_at = ? WHERE id = ?",
    )
    .bind(&slug)
    .bind(input.r#type.to_string().as_str())
    .bind(&input.title)
    .bind(&input.description)
    .bind(&input.description_html)
    .bind(&input.cover_image)
    .bind(&input.seo_title)
    .bind(&input.seo_description)
    .bind(&input.seo_json_ld)
    .bind(&input.intro_content_md)
    .bind(&input.intro_content_html)
    .bind(input.allow_comments_on_intro)
    .bind(input.default_season)
    .bind(input.status.to_string())
    .bind(input.template.as_deref().unwrap_or(""))
    .bind(input.episode_template.as_deref())
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_id(pool, id).await
}

/// Archivo suave de una serie: `status='archived'` sin borrar la fila ni
/// sus episodios (soft delete, #125). Idempotente.
pub async fn archive(pool: &SqlitePool, id: &str) -> AppResult<Series> {
    // Verificar existencia (404 si no existe).
    let _ = get_by_id(pool, id).await?;

    let result = sqlx::query(
        "UPDATE series SET status = 'archived', updated_at = datetime('now') WHERE id = ?",
    )
    .bind(id)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_id(pool, id).await
}

/// Reordena una serie (actualiza sort_order).
pub async fn reorder(pool: &SqlitePool, id: i64, sort_order: i32) -> AppResult<Series> {
    let result =
        sqlx::query("UPDATE series SET sort_order = ?, updated_at = datetime('now') WHERE id = ?")
            .bind(sort_order)
            .bind(id.to_string())
            .execute(pool)
            .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_id(pool, &id.to_string()).await
}

/// Mapea una fila de serie desde SQLite a la struct Series.
fn map_series_row(row: &sqlx::sqlite::SqliteRow) -> Series {
    let type_str: String = row.try_get("type").unwrap_or_default();
    let series_type: SeriesType = type_str.parse().unwrap_or(SeriesType::Post);
    let status_str: String = row.try_get("status").unwrap_or_default();
    let series_status: SeriesStatus = status_str.parse().unwrap_or(SeriesStatus::Draft);
    Series {
        id: row.try_get("id").unwrap_or(0),
        slug: row.try_get("slug").unwrap_or_default(),
        r#type: series_type,
        title: row.try_get("title").unwrap_or_default(),
        description: row.try_get("description").ok().flatten(),
        description_html: row.try_get("description_html").ok().flatten(),
        cover_image: row.try_get("cover_image").ok().flatten(),
        seo_title: row.try_get("seo_title").ok().flatten(),
        seo_description: row.try_get("seo_description").ok().flatten(),
        seo_json_ld: row.try_get("seo_json_ld").ok().flatten(),
        intro_content_md: row.try_get("intro_content_md").ok().flatten(),
        intro_content_html: row.try_get("intro_content_html").ok().flatten(),
        allow_comments_on_intro: row
            .try_get::<i64, _>("allow_comments_on_intro")
            .unwrap_or(0)
            != 0,
        default_season: row.try_get("default_season").unwrap_or(1),
        sort_order: row.try_get("sort_order").unwrap_or(0),
        status: series_status,
        created_at: row.try_get("created_at").unwrap_or_default(),
        updated_at: row.try_get("updated_at").unwrap_or_default(),
        canonical_url: row.try_get("canonical_url").ok().flatten(),
        og_title: row.try_get("og_title").ok().flatten(),
        og_description: row.try_get("og_description").ok().flatten(),
        robots_noindex: row.try_get("robots_noindex").unwrap_or(0),
        focus_keyword: row.try_get("focus_keyword").ok().flatten(),
        template: row
            .try_get::<Option<String>, _>("template")
            .ok()
            .flatten()
            .unwrap_or_else(|| "series.html".to_string()),
        episode_template: row.try_get("episode_template").ok().flatten(),
        episodes_count: row.try_get::<i64, _>("episodes_count").ok(),
        last_episode_at: row
            .try_get::<Option<String>, _>("last_episode_at")
            .ok()
            .flatten(),
    }
}

/// Maps a sqlx error to AppError.
fn map_db_error(e: sqlx::Error) -> AppError {
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().map(|c| c == "2067").unwrap_or(false)
            || (msg.contains("UNIQUE") && msg.contains("series.slug"));
        if is_unique {
            return AppError::Conflict("slug ya existe para esta serie".to_string());
        }
    }
    AppError::Database(e)
}
