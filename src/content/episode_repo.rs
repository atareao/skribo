//! Episodio repository: CRUD + FTS search + next_number + publish.
//! Uses sqlx raw queries (no macros) following db.rs patterns.

#![allow(dead_code)]

use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::models::episode::Episode;
use crate::models::episode::EpisodeStatus;
use crate::models::meta::EpisodeMeta;
use crate::models::Paginated;
use serde::{Deserialize, Serialize};
use sqlx::Row;

// Columnas de episodio para SELECT completo.
const EPISODE_COLUMNS: &str = "id, series_id, number, season, slug, title,
    content_md, content_html, excerpt, seo_title, seo_description,
    seo_json_ld, status, published_at, scheduled_at, meta, sort_order,
    created_at, updated_at, canonical_url, og_title, og_description,
    robots_noindex, focus_keyword, template, featured_image_url";

// Columnas para query FTS (seleccionamos solo las columnas basicas de episodes
// para evitar conflictos de nombre con las columnas FTS).
const EPISODE_COLUMNS_P: &str = "e.id, e.series_id, e.number, e.season, e.slug, e.title,
    e.content_md, e.content_html, e.excerpt, e.seo_title, e.seo_description,
    e.seo_json_ld, e.status, e.published_at, e.scheduled_at, e.meta, e.sort_order,
    e.created_at, e.updated_at, e.canonical_url, e.og_title, e.og_description,
    e.robots_noindex, e.focus_keyword, e.template, e.featured_image_url";

// Convierte una cadena JSON a EpisodeMeta.
fn json_to_episode_meta(json: &str) -> EpisodeMeta {
    serde_json::from_str(json).unwrap_or_default()
}

/// Convierte EpisodeMeta a cadena JSON para INSERT/UPDATE.
fn episode_meta_to_json(meta: &EpisodeMeta) -> String {
    serde_json::to_string(meta).unwrap_or_else(|_| {
        r#"{"audio":null,"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#
            .to_string()
    })
}

/// Payload para creación/actualización de episodio.
#[derive(Debug, Clone, Default)]
pub struct NewEpisode {
    pub series_id: Option<i64>,
    pub number: i32,
    pub season: i16,
    pub slug: String,
    pub title: String,
    pub content_md: String,
    pub content_html: String,
    pub excerpt: Option<String>,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,
    pub status: EpisodeStatus,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub scheduled_at: Option<chrono::DateTime<chrono::Utc>>,
    pub meta: EpisodeMeta,
    pub sort_order: i32,
    /// Plantilla del episodio (#116): `None` = automático (cascada).
    pub template: Option<String>,
}

// Crea un episodio.
pub async fn create(pool: &SqlitePool, input: &NewEpisode) -> AppResult<Episode> {
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let meta_json = episode_meta_to_json(&input.meta);
    let result = sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md,
            content_html, excerpt, seo_title, seo_description, seo_json_ld,
            status, published_at, scheduled_at, meta, sort_order,
            created_at, updated_at, template)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(input.series_id)
    .bind(input.number)
    .bind(input.season)
    .bind(&input.slug)
    .bind(&input.title)
    .bind(&input.content_md)
    .bind(&input.content_html)
    .bind(input.excerpt.as_deref())
    .bind(input.seo_title.as_deref())
    .bind(input.seo_description.as_deref())
    .bind(input.seo_json_ld.as_deref())
    .bind(input.status.to_string().as_str())
    .bind(
        input
            .published_at
            .as_ref()
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string()),
    )
    .bind(
        input
            .scheduled_at
            .as_ref()
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string()),
    )
    .bind(&meta_json)
    .bind(input.sort_order)
    .bind(&now)
    .bind(&now)
    .bind(input.template.as_deref())
    .execute(pool)
    .await;
    if let Err(e) = result {
        return Err(map_db_error(e));
    }
    // Return the created episode by id (we don't know it yet from the above query,
    // so we need to fetch it - for episodes with series_id, we can use slug lookup)
    if let Some(sid) = input.series_id {
        get_by_slug(pool, sid, &input.slug).await
    } else {
        // For episodes without series, we need to fetch by a different method
        // We'll fetch the most recent one with this slug and no series
        get_by_slug_without_series(pool, &input.slug).await
    }
}

/// Get episode by slug when series_id is NULL (for pages).
pub async fn get_by_slug_without_series(pool: &SqlitePool, slug: &str) -> AppResult<Episode> {
    let sql = format!(
        "SELECT {} FROM episodes WHERE series_id IS NULL AND slug = ?",
        EPISODE_COLUMNS
    );
    let row = sqlx::query(&sql)
        .bind(slug)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            Ok(Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            })
        }
        None => Err(AppError::NotFound(format!(
            "episode with slug {slug} and no series no encontrado"
        ))),
    }
}

// Obtiene un episodio por ID.
pub async fn get_by_id(pool: &SqlitePool, id: &str) -> AppResult<Episode> {
    let sql = format!("SELECT {} FROM episodes WHERE id = ?", EPISODE_COLUMNS);
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            Ok(Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            })
        }
        None => Err(AppError::NotFound(format!("episode {id} no encontrado"))),
    }
}

// Obtiene un episodio por slug dentro de una serie.
pub async fn get_by_slug(pool: &SqlitePool, series_id: i64, slug: &str) -> AppResult<Episode> {
    let sql = format!(
        "SELECT {} FROM episodes WHERE series_id = ? AND slug = ?",
        EPISODE_COLUMNS
    );
    let row = sqlx::query(&sql)
        .bind(series_id)
        .bind(slug)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            Ok(Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            })
        }
        None => Err(AppError::NotFound(format!(
            "episode {slug} en serie {series_id} no encontrado",
        ))),
    }
}

// Obtiene un episodio por numero dentro de una serie.
pub async fn get_by_number(pool: &SqlitePool, series_id: i64, number: i32) -> AppResult<Episode> {
    let sql = format!(
        "SELECT {} FROM episodes WHERE series_id = ? AND number = ?",
        EPISODE_COLUMNS
    );
    let row = sqlx::query(&sql)
        .bind(series_id)
        .bind(number)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            Ok(Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            })
        }
        None => Err(AppError::NotFound(format!(
            "episode {number} en serie {series_id} no encontrado",
        ))),
    }
}

/// Vecino ligero para la navegación anterior/siguiente del editor de episodios
/// (episode-editor-redesign): orden temporada→número dentro de la serie.
#[derive(Debug, Clone, Serialize)]
pub struct EpisodeNeighbor {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub season: i16,
    pub number: i32,
}

/// Devuelve el episodio anterior y siguiente a uno dado, por orden
/// (season, number) dentro de la serie, excluyéndose a sí mismo
/// (`exclude_id`). `None` en los extremos (sin-envolver).
pub async fn get_neighbors(
    pool: &SqlitePool,
    series_id: i64,
    season: i16,
    number: i32,
    exclude_id: i64,
) -> AppResult<(Option<EpisodeNeighbor>, Option<EpisodeNeighbor>)> {
    // Anterior: episodios con (season, number) menor, el más cercano primero.
    let prev_sql = "SELECT id, title, slug, season, number FROM episodes
        WHERE series_id = ? AND id != ?
          AND (season < ? OR (season = ? AND number < ?))
        ORDER BY season DESC, number DESC, id DESC
        LIMIT 1";
    // Siguiente: episodios con (season, number) mayor, el más cercano primero.
    let next_sql = "SELECT id, title, slug, season, number FROM episodes
        WHERE series_id = ? AND id != ?
          AND (season > ? OR (season = ? AND number > ?))
        ORDER BY season ASC, number ASC, id ASC
        LIMIT 1";

    let prev = sqlx::query(prev_sql)
        .bind(series_id)
        .bind(exclude_id)
        .bind(season)
        .bind(season)
        .bind(number)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .map(|r| EpisodeNeighbor {
            id: r.try_get("id").unwrap_or(0),
            title: r.try_get("title").unwrap_or_default(),
            slug: r.try_get("slug").unwrap_or_default(),
            season: r.try_get("season").unwrap_or(1),
            number: r.try_get("number").unwrap_or(1),
        });
    let next = sqlx::query(next_sql)
        .bind(series_id)
        .bind(exclude_id)
        .bind(season)
        .bind(season)
        .bind(number)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .map(|r| EpisodeNeighbor {
            id: r.try_get("id").unwrap_or(0),
            title: r.try_get("title").unwrap_or_default(),
            slug: r.try_get("slug").unwrap_or_default(),
            season: r.try_get("season").unwrap_or(1),
            number: r.try_get("number").unwrap_or(1),
        });
    Ok((prev, next))
}

/// Vecino de navegación pública anterior/siguiente (paridad atareao.es,
/// Fase 3): sólo `published`, orden por **número** (season→number,
/// sin-envolver) — el sitio real navega por número, no por fecha (en
/// producción numeración y fechas pueden cruzarse). Lleva `excerpt` para
/// el nav rico (badge nº + título + extracto).
#[derive(Debug, Clone, Serialize)]
pub struct EpisodeNeighborPublic {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub number: i32,
    pub excerpt: Option<String>,
}

pub async fn get_neighbors_public(
    pool: &SqlitePool,
    series_id: i64,
    season: i16,
    number: i32,
    exclude_id: i64,
) -> AppResult<(Option<EpisodeNeighborPublic>, Option<EpisodeNeighborPublic>)> {
    let prev_sql = "SELECT id, title, slug, number, excerpt FROM episodes
        WHERE series_id = ? AND id != ? AND status = 'published'
          AND (season < ? OR (season = ? AND number < ?))
        ORDER BY season DESC, number DESC, id DESC
        LIMIT 1";
    let next_sql = "SELECT id, title, slug, number, excerpt FROM episodes
        WHERE series_id = ? AND id != ? AND status = 'published'
          AND (season > ? OR (season = ? AND number > ?))
        ORDER BY season ASC, number ASC, id ASC
        LIMIT 1";

    let map_row = |r: sqlx::sqlite::SqliteRow| EpisodeNeighborPublic {
        id: r.try_get("id").unwrap_or(0),
        title: r.try_get("title").unwrap_or_default(),
        slug: r.try_get("slug").unwrap_or_default(),
        number: r.try_get("number").unwrap_or(1),
        excerpt: r.try_get("excerpt").ok().flatten(),
    };
    let prev = sqlx::query(prev_sql)
        .bind(series_id)
        .bind(exclude_id)
        .bind(season)
        .bind(season)
        .bind(number)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .map(map_row);
    let next = sqlx::query(next_sql)
        .bind(series_id)
        .bind(exclude_id)
        .bind(season)
        .bind(season)
        .bind(number)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .map(map_row);
    Ok((prev, next))
}

/// Registra una view del episodio con **dedup por IP/día** (paridad
/// atareao-views): si `(episode_id, ip_hash, day)` es nuevo, inserta en
/// `episode_view_log` e incrementa `episodes.views`; si ya existía (misma
/// IP el mismo día UTC), no cuenta. Devuelve el contador vigente.
/// Va por el write_pool (mutación); el llamador lo trata como best-effort.
pub async fn record_view(
    pool: &SqlitePool,
    episode_id: i64,
    ip_hash: &str,
    day: &str,
) -> AppResult<i64> {
    let res = sqlx::query(
        "INSERT OR IGNORE INTO episode_view_log (episode_id, ip_hash, day) VALUES (?, ?, ?)",
    )
    .bind(episode_id)
    .bind(ip_hash)
    .bind(day)
    .execute(pool)
    .await
    .map_err(AppError::Database)?;
    if res.rows_affected() > 0 {
        sqlx::query("UPDATE episodes SET views = views + 1 WHERE id = ?")
            .bind(episode_id)
            .execute(pool)
            .await
            .map_err(AppError::Database)?;
    }
    let views: i64 = sqlx::query_scalar("SELECT views FROM episodes WHERE id = ?")
        .bind(episode_id)
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(views)
}

// Filtros/orden/paginación para `list_by_series` (#120).
#[derive(Debug, Clone, Default)]
pub struct EpisodeListFilter {
    /// Filtra por estado exacto.
    pub status: Option<EpisodeStatus>,
    /// Filtra por temporada exacta.
    pub season: Option<i16>,
    /// Filtra por número exacto.
    pub number: Option<i32>,
    /// Búsqueda parcial case-insensitive sobre el título.
    pub q: Option<String>,
    /// Campo de orden: `season` | `number` | `status` | `title` | `published_at`.
    /// Valor desconocido → default (sort_order ASC, season/number ASC).
    pub sort: Option<String>,
    /// Dirección del orden: `asc` | `desc`. Desconocida → `desc`.
    pub order: Option<String>,
    /// Tamaño de página (None/<=0 → sin paginación).
    pub limit: Option<i64>,
    /// Desplazamiento (None/<0 → 0).
    pub offset: Option<i64>,
}

/// Devuelve `(items, total)`: `total` es el conteo real con los mismos
/// filtros (COUNT), no `items.len()`.
pub async fn list_by_series(
    pool: &SqlitePool,
    series_id: i64,
    filter: EpisodeListFilter,
) -> AppResult<(Vec<Episode>, i64)> {
    let mut where_clauses: Vec<String> = vec!["series_id = ?".to_string()];
    let mut binds: Vec<String> = Vec::new();

    if let Some(s) = filter.status.as_ref() {
        where_clauses.push("status = ?".to_string());
        binds.push(s.to_string());
    }
    if let Some(season) = filter.season {
        where_clauses.push("season = ?".to_string());
        binds.push(season.to_string());
    }
    if let Some(number) = filter.number {
        where_clauses.push("number = ?".to_string());
        binds.push(number.to_string());
    }
    if let Some(q) = filter
        .q
        .as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        where_clauses.push("title LIKE '%' || ? || '%'".to_string());
        binds.push(q.to_string());
    }

    let where_sql = format!(" WHERE {}", where_clauses.join(" AND "));

    // Total real con los mismos filtros.
    let count_sql = format!("SELECT COUNT(*) as cnt FROM episodes{where_sql}");
    let mut cq = sqlx::query(&count_sql).bind(series_id);
    for b in &binds {
        cq = cq.bind(b);
    }
    let count_row = cq.fetch_one(pool).await.map_err(AppError::Database)?;
    let total: i64 = count_row.try_get("cnt").unwrap_or(0);

    // Orden: whitelist de campos (#120). Con `sort` explícito se ordena por
    // ese campo y dirección (default DESC). Sin `sort` explícito se conserva
    // el orden original: sort_order ASC (reordenación manual drag-drop) con
    // desempate season/number ASC (identidad editorial que usa la paginación
    // pública de la landing).
    let order_dir = match filter.order.as_deref() {
        Some("asc") => "ASC",
        _ => "DESC",
    };
    let order_by = match filter.sort.as_deref() {
        Some("season") => format!("season {order_dir}, number DESC"),
        Some("number") => format!("number {order_dir}, season DESC"),
        Some("status") => format!("status {order_dir}, number DESC"),
        Some("title") => format!("title {order_dir}, number DESC"),
        // Listado podcast (paridad atareao.es): más recientes primero; los
        // published_at NULL quedan al final (SQLite: NULL < cualquier valor).
        Some("published_at") => format!("published_at {order_dir}, number DESC"),
        _ => "sort_order ASC, season ASC, number ASC".to_string(),
    };

    // Página solicitada.
    let limit = filter.limit.filter(|l| *l > 0);
    let offset = filter.offset.filter(|o| *o > 0);
    let mut page_sql = format!(
        "SELECT {} FROM episodes{where_sql} ORDER BY {order_by}",
        EPISODE_COLUMNS
    );
    if limit.is_some() {
        page_sql.push_str(" LIMIT ?");
    }
    if offset.is_some() {
        page_sql.push_str(" OFFSET ?");
    }
    let mut q = sqlx::query(&page_sql).bind(series_id);
    for b in &binds {
        q = q.bind(b);
    }
    if let Some(l) = limit {
        q = q.bind(l);
    }
    if let Some(o) = offset {
        q = q.bind(o);
    }

    let rows = q.fetch_all(pool).await.map_err(AppError::Database)?;
    let items = rows
        .into_iter()
        .map(|r| {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            Ok(Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            })
        })
        .collect::<AppResult<Vec<Episode>>>()?;
    Ok((items, total))
}

/// Temporada más reciente con al menos un episodio publicado (paridad
/// atareao.es: el landing del podcast abre por la última temporada).
/// Serie sin episodios publicados → `None`.
pub async fn latest_published_season(pool: &SqlitePool, series_id: i64) -> AppResult<Option<i16>> {
    let published = EpisodeStatus::Published.to_string();
    let row =
        sqlx::query("SELECT MAX(season) as s FROM episodes WHERE series_id = ? AND status = ?")
            .bind(series_id)
            .bind(&published)
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)?;
    Ok(row.try_get::<Option<i16>, _>("s").unwrap_or(None))
}

/// Temporadas con episodios publicados y su recuento, DESC (dropdown de
/// temporadas y «N episodios» del listing podcast).
pub async fn season_counts(pool: &SqlitePool, series_id: i64) -> AppResult<Vec<(i16, i64)>> {
    let published = EpisodeStatus::Published.to_string();
    let rows = sqlx::query(
        "SELECT season, COUNT(*) as cnt FROM episodes \
         WHERE series_id = ? AND status = ? \
         GROUP BY season ORDER BY season DESC",
    )
    .bind(series_id)
    .bind(&published)
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;
    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.try_get::<i16, _>("season").unwrap_or(1),
                r.try_get::<i64, _>("cnt").unwrap_or(0),
            )
        })
        .collect())
}

// Actualiza un episodio.
pub async fn update(pool: &SqlitePool, id: &str, input: &NewEpisode) -> AppResult<Episode> {
    let _existing = get_by_id(pool, id).await?;
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let meta_json = episode_meta_to_json(&input.meta);
    let result = sqlx::query(
        "UPDATE episodes SET series_id = ?, number = ?, season = ?, slug = ?,
            title = ?, content_md = ?, content_html = ?, excerpt = ?,
            seo_title = ?, seo_description = ?, seo_json_ld = ?,
            status = ?, published_at = ?, scheduled_at = ?,
            meta = ?, sort_order = ?, updated_at = ?, template = ? WHERE id = ?",
    )
    .bind(input.series_id)
    .bind(input.number)
    .bind(input.season)
    .bind(&input.slug)
    .bind(&input.title)
    .bind(&input.content_md)
    .bind(&input.content_html)
    .bind(input.excerpt.as_deref())
    .bind(input.seo_title.as_deref())
    .bind(input.seo_description.as_deref())
    .bind(input.seo_json_ld.as_deref())
    .bind(input.status.to_string().as_str())
    .bind(
        input
            .published_at
            .as_ref()
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
            .as_deref(),
    )
    .bind(
        input
            .scheduled_at
            .as_ref()
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
            .as_deref(),
    )
    .bind(&meta_json)
    .bind(input.sort_order)
    .bind(&now)
    .bind(input.template.as_deref())
    .bind(id)
    .execute(pool)
    .await;
    if let Err(e) = result {
        return Err(map_db_error(e));
    }
    get_by_id(pool, id).await
}

/// Elimina un episodio.
pub async fn delete(pool: &SqlitePool, id: &str) -> AppResult<()> {
    let _ = get_by_id(pool, id).await?;
    let id_num: i64 = id
        .parse()
        .map_err(|_| AppError::NotFound(format!("episode {id} no encontrado")))?;
    sqlx::query("DELETE FROM episodes WHERE id = ?")
        .bind(id_num)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(())
}

/// Publica un episodio (establece published_at y cambia status a Published).
pub async fn publish(pool: &SqlitePool, id: &str) -> AppResult<Episode> {
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let id_num: i64 = id
        .parse()
        .map_err(|_| AppError::NotFound(format!("episode {id} no encontrado")))?;
    let result = sqlx::query(
        "UPDATE episodes SET status = ?, published_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(EpisodeStatus::Published.to_string().as_str())
    .bind(&now)
    .bind(&now)
    .bind(id_num)
    .execute(pool)
    .await;
    if let Err(e) = result {
        return Err(map_db_error(e));
    }
    get_by_id(pool, id).await
}

pub async fn publish_with_dt(
    pool: &SqlitePool,
    id: &str,
    published_at: chrono::DateTime<chrono::Utc>,
) -> AppResult<Episode> {
    let published_str = published_at.format("%Y-%m-%d %H:%M:%S").to_string();
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let id_num: i64 = id
        .parse()
        .map_err(|_| AppError::NotFound(format!("episode {id} no encontrado")))?;
    let result = sqlx::query(
        "UPDATE episodes SET status = ?, published_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(EpisodeStatus::Published.to_string().as_str())
    .bind(&published_str)
    .bind(&now)
    .bind(id_num)
    .execute(pool)
    .await;
    if let Err(e) = result {
        return Err(map_db_error(e));
    }
    get_by_id(pool, id).await
}

/// Devuelve el proximo numero de episodio para una serie: SELECT MAX(number)+1 defaulting a 1.
pub async fn next_number(pool: &SqlitePool, series_id: i64) -> AppResult<i32> {
    let result = sqlx::query_scalar::<_, i32>(
        "SELECT COALESCE(MAX(number), 0) + 1 FROM episodes WHERE series_id = ?",
    )
    .bind(series_id)
    .fetch_one(pool)
    .await
    .map_err(AppError::Database)?;
    Ok(result)
}

/// Lista todas las episodes sin serie (pages).
pub async fn list_pages_without_series(pool: &SqlitePool) -> AppResult<Vec<Episode>> {
    let sql = format!(
        "SELECT {} FROM episodes WHERE series_id IS NULL ORDER BY updated_at DESC",
        EPISODE_COLUMNS
    );
    let rows = sqlx::query(&sql)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
    rows.into_iter()
        .map(|r| {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            Ok(Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            })
        })
        .collect::<AppResult<Vec<Episode>>>()
}

/// Lista los episodios publicados más recientes (cross-series), con contexto de serie.
/// Solo incluye episodios publicados con `published_at` no nulo de series publicadas.
/// `offset`/`limit` paginan (el archive `/blog/` usa offset>0; home y sitemap
/// pasan offset=0). Devuelve `total` real (COUNT con los mismos filtros).
pub async fn list_recent_published(
    pool: &SqlitePool,
    limit: i64,
    offset: i64,
) -> AppResult<Paginated<EpisodeWithSeries>> {
    let count_sql = "SELECT COUNT(*) as c \
         FROM episodes e \
         JOIN series s ON s.id = e.series_id \
         WHERE e.status = ? AND e.published_at IS NOT NULL AND s.status = ?";
    let published = EpisodeStatus::Published.to_string();
    let series_published = crate::models::series::SeriesStatus::Published.to_string();
    let count_row = sqlx::query(count_sql)
        .bind(&published)
        .bind(&series_published)
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)?;
    let total: i64 = count_row.try_get("c").unwrap_or(0);

    let list_sql = format!(
        "SELECT {EPISODE_COLUMNS_P}, \
            s.title as series_title, s.slug as series_slug, s.type as series_type \
         FROM episodes e \
         JOIN series s ON s.id = e.series_id \
         WHERE e.status = ? AND e.published_at IS NOT NULL AND s.status = ? \
         ORDER BY e.published_at DESC \
         LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query(&list_sql)
        .bind(&published)
        .bind(&series_published)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

    let items: Vec<EpisodeWithSeries> = rows
        .into_iter()
        .map(|r| {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            let episode = Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            };
            EpisodeWithSeries {
                episode,
                series_title: r.try_get("series_title").unwrap_or_default(),
                series_slug: r.try_get("series_slug").unwrap_or_default(),
                r#type: r.try_get("series_type").unwrap_or_default(),
            }
        })
        .collect();

    Ok(Paginated {
        items,
        total,
        offset,
        limit,
    })
}

/// Busca episodios por texto completo usando el FTS5 episodes_fts, uniéndolo
/// de vuelta a episodes + series (contexto unificado).
pub async fn search_fts(
    pool: &SqlitePool,
    query: &str,
    offset: i64,
    limit: i64,
) -> AppResult<Paginated<EpisodeWithSeries>> {
    let ftss_query = query.to_string();
    let count_sql = "SELECT COUNT(*) as c \
         FROM episodes_fts \
         JOIN episodes e ON e.id = episodes_fts.episode_id \
         JOIN series s ON s.id = e.series_id \
         WHERE episodes_fts MATCH ?"
        .to_string();
    let count_row = sqlx::query(&count_sql)
        .bind(&ftss_query)
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)?;
    let total: i64 = count_row.try_get("c").unwrap_or(0);

    let list_sql = format!(
        "SELECT {EPISODE_COLUMNS_P}, \
            s.title as series_title, s.slug as series_slug, s.type as series_type, \
            bm25(episodes_fts) AS rank \
         FROM episodes_fts \
         JOIN episodes e ON e.id = episodes_fts.episode_id \
         JOIN series s ON s.id = e.series_id \
         WHERE episodes_fts MATCH ? \
         ORDER BY bm25(episodes_fts) \
         LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query(&list_sql)
        .bind(&ftss_query)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

    let items: Vec<EpisodeWithSeries> = rows
        .into_iter()
        .map(|r| {
            let status_str: String = r.try_get("status").unwrap_or_default();
            let episode_status: EpisodeStatus = status_str.parse().unwrap_or(EpisodeStatus::Draft);
            let meta_str: String = r.try_get("meta").unwrap_or_else(|_| "{}".to_string());
            let episode = Episode {
                id: r.try_get("id").unwrap_or(0),
                series_id: r.try_get::<Option<i64>, _>("series_id").unwrap_or(None),
                number: r.try_get("number").unwrap_or(1),
                season: r.try_get("season").unwrap_or(1),
                slug: r.try_get("slug").unwrap_or_default(),
                title: r.try_get("title").unwrap_or_default(),
                content_md: r.try_get("content_md").unwrap_or_default(),
                content_html: r.try_get("content_html").unwrap_or_default(),
                excerpt: r.try_get("excerpt").ok().flatten(),
                seo_title: r.try_get("seo_title").ok().flatten(),
                seo_description: r.try_get("seo_description").ok().flatten(),
                seo_json_ld: r.try_get("seo_json_ld").ok().flatten(),
                status: episode_status,
                published_at: r
                    .try_get("published_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                scheduled_at: r
                    .try_get("scheduled_at")
                    .ok()
                    .map(|dt: chrono::DateTime<chrono::Utc>| dt),
                meta: json_to_episode_meta(&meta_str),
                sort_order: r.try_get("sort_order").unwrap_or(0),
                created_at: r.try_get("created_at").unwrap_or_default(),
                updated_at: r.try_get("updated_at").unwrap_or_default(),
                canonical_url: r.try_get("canonical_url").ok().flatten(),
                og_title: r.try_get("og_title").ok().flatten(),
                og_description: r.try_get("og_description").ok().flatten(),
                robots_noindex: r.try_get("robots_noindex").unwrap_or(0),
                focus_keyword: r.try_get("focus_keyword").ok().flatten(),
                template: r.try_get::<Option<String>, _>("template").ok().flatten(),
                featured_image_url: r
                    .try_get::<Option<String>, _>("featured_image_url")
                    .ok()
                    .flatten(),
            };
            EpisodeWithSeries {
                episode,
                series_title: r.try_get("series_title").unwrap_or_default(),
                series_slug: r.try_get("series_slug").unwrap_or_default(),
                r#type: r.try_get("series_type").unwrap_or_default(),
            }
        })
        .collect();

    Ok(Paginated {
        items,
        total,
        offset,
        limit,
    })
}

// Estructura devuelta al juntar episodio + serie para listings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeWithSeries {
    pub episode: Episode,
    pub series_title: String,
    pub series_slug: String,
    pub r#type: String,
}

/// Maps a sqlx error to AppError for episode operations.
fn map_db_error(e: sqlx::Error) -> AppError {
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().map(|c| c == "2067").unwrap_or(false)
            || (msg.contains("UNIQUE")
                && (msg.contains("episodes.slug") || msg.contains("series_id")));
        if is_unique {
            return AppError::Conflict("duplicate episode slug or number for series".to_string());
        }
    }
    AppError::Database(e)
}
