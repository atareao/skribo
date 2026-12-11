//! Persistencia del dominio de posts (CRUD + validaciones).

use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::markdown::render_markdown;

use super::models::{NewPost, Post, PostStatus, PostType};

/// Filtros/paginación para el listado.
#[derive(Debug, Clone, Default)]
pub struct ListPostsQuery {
    pub post_type: Option<PostType>,
    pub status: Option<PostStatus>,
    pub limit: i64,
    pub offset: i64,
}

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn row_to_post(row: &sqlx::sqlite::SqliteRow) -> Post {
    Post {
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
        chapter_order: row.try_get("chapter_order").unwrap_or(0),
    }
}

const POST_COLUMNS: &str = "id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, chapter_order";

/// Valida las reglas de negocio previas a persistir.
fn validate_new_post(input: &NewPost) -> AppResult<()> {
    if input.slug.trim().is_empty() {
        return Err(AppError::Validation("slug es requerido".to_string()));
    }
    if input.title.trim().is_empty() {
        return Err(AppError::Validation("title es requerido".to_string()));
    }
    if input.post_type == PostType::Chapter
        && input
            .tutorial_id
            .as_deref()
            .map(str::is_empty)
            .unwrap_or(true)
    {
        return Err(AppError::Validation(
            "chapter requiere tutorial_id".to_string(),
        ));
    }
    Ok(())
}

fn map_db_error(e: sqlx::Error) -> AppError {
    // UNIQUE(post_type, slug) → 409 Conflict
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message().to_string();
        if msg.contains("UNIQUE") && (msg.contains("posts.slug") || msg.contains("post_type")) {
            return AppError::Conflict("slug ya existe para este post_type".to_string());
        }
        if msg.contains("UNIQUE constraint failed") {
            return AppError::Conflict("slug ya existe para este post_type".to_string());
        }
    }
    AppError::Database(e)
}

/// Crea un post: UUID v7, content_html precompilado, timestamps.
pub async fn create_post(pool: &SqlitePool, input: &NewPost) -> AppResult<Post> {
    validate_new_post(input)?;

    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();
    let rendered = render_markdown(&input.content_md);
    let published_at: Option<String> = if input.status == PostStatus::Published {
        Some(now.clone())
    } else {
        None
    };

    let result = sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, chapter_order) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&input.slug)
    .bind(input.post_type.as_str())
    .bind(&input.title)
    .bind(&input.summary)
    .bind(&input.content_md)
    .bind(&rendered.html)
    .bind(input.status.as_str())
    .bind(input.visibility.as_str())
    .bind(&input.password_hash)
    .bind(&published_at)
    .bind(&now)
    .bind(&now)
    .bind(&input.tutorial_id)
    .bind(input.chapter_order)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    // Metadatos 1:1 opcionales
    if let Some(p) = &input.podcast {
        sqlx::query(
            "INSERT INTO podcast_episodes (post_id, audio_url, audio_type, duration_seconds, episode_number, season_number, episode_type, explicit, guid) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&p.audio_url)
        .bind(&p.audio_type)
        .bind(p.duration_seconds)
        .bind(p.episode_number)
        .bind(p.season_number)
        .bind(p.episode_type.as_deref().unwrap_or("full"))
        .bind(if p.explicit { 1 } else { 0 })
        .bind(&p.guid)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    }
    if let Some(s) = &input.software {
        let changelog_html = s.changelog_md.as_deref().map(|md| render_markdown(md).html);
        let requirements_html = s
            .requirements_md
            .as_deref()
            .map(|md| render_markdown(md).html);
        sqlx::query(
            "INSERT INTO software_profiles (post_id, version, license, repository_url, download_url, changelog_md, changelog_html, requirements_md, requirements_html, platform, architecture) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&s.version)
        .bind(&s.license)
        .bind(&s.repository_url)
        .bind(&s.download_url)
        .bind(&s.changelog_md)
        .bind(&changelog_html)
        .bind(&s.requirements_md)
        .bind(&requirements_html)
        .bind(s.platform.as_deref().unwrap_or("any"))
        .bind(s.architecture.as_deref().unwrap_or("any"))
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    }

    // Taxonomías: asociar términos existentes por slug (gancho).
    for slug in &input.term_slugs {
        if let Some(row) = sqlx::query("SELECT id FROM terms WHERE slug = ?")
            .bind(slug)
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)?
        {
            let term_id: String = row.try_get("id").map_err(AppError::Database)?;
            let _ =
                sqlx::query("INSERT OR IGNORE INTO post_terms (post_id, term_id) VALUES (?, ?)")
                    .bind(&id)
                    .bind(&term_id)
                    .execute(pool)
                    .await;
        }
    }

    get_post_by_id(pool, &id).await
}

/// Obtiene un post por id.
pub async fn get_post_by_id(pool: &SqlitePool, id: &str) -> AppResult<Post> {
    let sql = format!("SELECT {POST_COLUMNS} FROM posts WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(row_to_post(&r)),
        None => Err(AppError::NotFound(format!("post {id} no encontrado"))),
    }
}

/// Lista posts con filtros y paginación. Devuelve (items, total).
pub async fn list_posts(pool: &SqlitePool, q: &ListPostsQuery) -> AppResult<(Vec<Post>, i64)> {
    let limit = if q.limit <= 0 { 20 } else { q.limit };
    let offset = q.offset.max(0);

    let mut where_clauses: Vec<&str> = Vec::new();
    if q.post_type.is_some() {
        where_clauses.push("post_type = ?");
    }
    if q.status.is_some() {
        where_clauses.push("status = ?");
    }
    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", where_clauses.join(" AND "))
    };

    let count_sql = format!("SELECT COUNT(*) as c FROM posts{where_sql}");
    let mut count_q = sqlx::query(&count_sql);
    if let Some(t) = q.post_type {
        count_q = count_q.bind(t.as_str());
    }
    if let Some(s) = q.status {
        count_q = count_q.bind(s.as_str());
    }
    let total_row = count_q.fetch_one(pool).await.map_err(AppError::Database)?;
    let total: i64 = total_row.try_get("c").unwrap_or(0);

    let list_sql = format!(
        "SELECT {POST_COLUMNS} FROM posts{where_sql} ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
    );
    let mut list_q = sqlx::query(&list_sql);
    if let Some(t) = q.post_type {
        list_q = list_q.bind(t.as_str());
    }
    if let Some(s) = q.status {
        list_q = list_q.bind(s.as_str());
    }
    let rows = list_q
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

    Ok((rows.iter().map(row_to_post).collect(), total))
}

/// Actualiza un post (recompila content_html). Fijar `published_at` al publicar.
pub async fn update_post(pool: &SqlitePool, id: &str, input: &NewPost) -> AppResult<Post> {
    validate_new_post(input)?;

    // Comprobar existencia
    let existing = get_post_by_id(pool, id).await?;

    let now = now_utc();
    let rendered = render_markdown(&input.content_md);

    let published_at: Option<String> = if input.status == PostStatus::Published {
        // Conservar si ya tenía fecha; si no, fijar ahora.
        existing.published_at.clone().or(Some(now.clone()))
    } else {
        existing.published_at.clone()
    };

    let result = sqlx::query(
        "UPDATE posts SET slug = ?, post_type = ?, title = ?, summary = ?, content_md = ?, content_html = ?, status = ?, visibility = ?, password_hash = ?, published_at = ?, updated_at = ?, tutorial_id = ?, chapter_order = ? WHERE id = ?",
    )
    .bind(&input.slug)
    .bind(input.post_type.as_str())
    .bind(&input.title)
    .bind(&input.summary)
    .bind(&input.content_md)
    .bind(&rendered.html)
    .bind(input.status.as_str())
    .bind(input.visibility.as_str())
    .bind(&input.password_hash)
    .bind(&published_at)
    .bind(&now)
    .bind(&input.tutorial_id)
    .bind(input.chapter_order)
    .bind(id)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    // Metadatos 1:1: upsert si vienen
    if let Some(p) = &input.podcast {
        sqlx::query(
            "INSERT INTO podcast_episodes (post_id, audio_url, audio_type, duration_seconds, episode_number, season_number, episode_type, explicit, guid) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(post_id) DO UPDATE SET audio_url=excluded.audio_url, audio_type=excluded.audio_type, duration_seconds=excluded.duration_seconds, episode_number=excluded.episode_number, season_number=excluded.season_number, episode_type=excluded.episode_type, explicit=excluded.explicit, guid=excluded.guid, updated_at=datetime('now')",
        )
        .bind(id)
        .bind(&p.audio_url)
        .bind(&p.audio_type)
        .bind(p.duration_seconds)
        .bind(p.episode_number)
        .bind(p.season_number)
        .bind(p.episode_type.as_deref().unwrap_or("full"))
        .bind(if p.explicit { 1 } else { 0 })
        .bind(&p.guid)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    }
    if let Some(s) = &input.software {
        let changelog_html = s.changelog_md.as_deref().map(|md| render_markdown(md).html);
        let requirements_html = s
            .requirements_md
            .as_deref()
            .map(|md| render_markdown(md).html);
        sqlx::query(
            "INSERT INTO software_profiles (post_id, version, license, repository_url, download_url, changelog_md, changelog_html, requirements_md, requirements_html, platform, architecture) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(post_id) DO UPDATE SET version=excluded.version, license=excluded.license, repository_url=excluded.repository_url, download_url=excluded.download_url, changelog_md=excluded.changelog_md, changelog_html=excluded.changelog_html, requirements_md=excluded.requirements_md, requirements_html=excluded.requirements_html, platform=excluded.platform, architecture=excluded.architecture, updated_at=datetime('now')",
        )
        .bind(id)
        .bind(&s.version)
        .bind(&s.license)
        .bind(&s.repository_url)
        .bind(&s.download_url)
        .bind(&s.changelog_md)
        .bind(&changelog_html)
        .bind(&s.requirements_md)
        .bind(&requirements_html)
        .bind(s.platform.as_deref().unwrap_or("any"))
        .bind(s.architecture.as_deref().unwrap_or("any"))
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    }

    get_post_by_id(pool, id).await
}

/// Borra un post. La FK `tutorial_id ON DELETE SET NULL` deja huérfanos
/// los capítulos (siguen existiendo con tutorial_id NULL).
pub async fn delete_post(pool: &SqlitePool, id: &str) -> AppResult<()> {
    // 404 si no existe
    let _ = get_post_by_id(pool, id).await?;
    sqlx::query("DELETE FROM posts WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(())
}

/// Reconstruye `content_html` para todos los posts (orden: created_at ASC, id).
/// Usado por `skribo reindex`.
pub async fn reindex_all_posts(pool: &SqlitePool) -> AppResult<u64> {
    let rows = sqlx::query("SELECT id, content_md FROM posts ORDER BY created_at ASC, id ASC")
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

    let mut count: u64 = 0;
    for row in &rows {
        let id: String = row.try_get("id").unwrap_or_default();
        let md: String = row.try_get("content_md").unwrap_or_default();
        let html = render_markdown(&md).html;
        let res = sqlx::query(
            "UPDATE posts SET content_html = ?, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(&html)
        .bind(&id)
        .execute(pool)
        .await;
        if res.is_ok() {
            count += 1;
        }
    }
    Ok(count)
}
