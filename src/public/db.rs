//! Consultas de lectura pública (read_pool). Solo contenido published+public.

use sqlx::{Row, SqlitePool};

use crate::content::models::Post;
use crate::error::{AppError, AppResult};

const POST_COLUMNS: &str = "id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id, meta_title, meta_description, canonical_url, og_title, og_description, og_image_id, robots_noindex, focus_keyword, template_name";
const POST_COLUMNS_P: &str = "p.id, p.slug, p.post_type, p.title, p.summary, p.content_md, p.content_html, p.status, p.visibility, p.password_hash, p.published_at, p.created_at, p.updated_at, p.tutorial_id, p.featured_media_id, p.chapter_order, p.external_id, p.meta_title, p.meta_description, p.canonical_url, p.og_title, p.og_description, p.og_image_id, p.robots_noindex, p.focus_keyword, p.template_name";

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
        featured_media_id: row.try_get("featured_media_id").ok().flatten(),
        external_id: row.try_get("external_id").ok().flatten(),
        chapter_order: row.try_get("chapter_order").unwrap_or(0),

        // SEO fields
        meta_title: row.try_get("meta_title").ok().flatten(),
        meta_description: row.try_get("meta_description").ok().flatten(),
        canonical_url: row.try_get("canonical_url").ok().flatten(),
        og_title: row.try_get("og_title").ok().flatten(),
        og_description: row.try_get("og_description").ok().flatten(),
        og_image_id: row.try_get("og_image_id").ok().flatten(),
        robots_noindex: row.try_get("robots_noindex").unwrap_or(0),
        focus_keyword: row.try_get("focus_keyword").ok().flatten(),
        template_name: row.try_get("template_name").ok().flatten(),
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PublicListQuery {
    pub post_type: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone)]
pub struct TermRow {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub taxonomy: String,
}

#[derive(Debug, Clone)]
pub struct PodcastEpisodeRow {
    pub audio_url: String,
    pub audio_type: String,
    pub duration_seconds: i64,
    pub episode_number: Option<i64>,
    pub season_number: Option<i64>,
    pub episode_type: String,
    pub explicit: bool,
    #[allow(dead_code)]
    pub guid: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SoftwareProfileRow {
    pub version: String,
    pub license: Option<String>,
    pub repository_url: Option<String>,
    pub download_url: Option<String>,
    pub platform: String,
    pub architecture: String,
}

#[allow(dead_code)]
pub async fn list_published_public(
    pool: &SqlitePool,
    q: &PublicListQuery,
) -> AppResult<(Vec<Post>, i64)> {
    let limit = if q.limit <= 0 { 10 } else { q.limit };
    let offset = q.offset.max(0);

    let (count_sql, list_sql) = if q.post_type.is_some() {
        (
            "SELECT COUNT(*) as c FROM posts WHERE status = 'published' AND visibility = 'public' AND post_type = ?".to_string(),
            format!(
                "SELECT {POST_COLUMNS} FROM posts \
                 WHERE status = 'published' AND visibility = 'public' AND post_type = ? \
                 ORDER BY COALESCE(published_at, created_at) DESC, created_at DESC, id DESC \
                 LIMIT ? OFFSET ?"
            ),
        )
    } else {
        (
            "SELECT COUNT(*) as c FROM posts WHERE status = 'published' AND visibility = 'public'"
                .to_string(),
            format!(
                "SELECT {POST_COLUMNS} FROM posts \
                 WHERE status = 'published' AND visibility = 'public' \
                 ORDER BY COALESCE(published_at, created_at) DESC, created_at DESC, id DESC \
                 LIMIT ? OFFSET ?"
            ),
        )
    };

    let total: i64 = if let Some(ref pt) = q.post_type {
        let row = sqlx::query(&count_sql)
            .bind(pt)
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)?;
        row.try_get("c").unwrap_or(0)
    } else {
        let row = sqlx::query(&count_sql)
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)?;
        row.try_get("c").unwrap_or(0)
    };

    let rows = if let Some(ref pt) = q.post_type {
        sqlx::query(&list_sql)
            .bind(pt)
            .bind(limit)
            .bind(offset)
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)?
    } else {
        sqlx::query(&list_sql)
            .bind(limit)
            .bind(offset)
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)?
    };

    Ok((rows.iter().map(row_to_post).collect(), total))
}

pub async fn get_published_public_by_slug_and_type(
    pool: &SqlitePool,
    slug: &str,
    post_type: &str,
) -> AppResult<Option<Post>> {
    let sql = format!(
        "SELECT {POST_COLUMNS} FROM posts \
         WHERE slug = ? AND post_type = ? AND status = 'published' AND visibility = 'public'"
    );
    let row = sqlx::query(&sql)
        .bind(slug)
        .bind(post_type)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(row.as_ref().map(row_to_post))
}

pub async fn list_tutorial_chapters(pool: &SqlitePool, tutorial_id: &str) -> AppResult<Vec<Post>> {
    let sql = format!(
        "SELECT {POST_COLUMNS} FROM posts \
         WHERE tutorial_id = ? AND post_type = 'chapter' AND status = 'published' AND visibility = 'public' \
         ORDER BY chapter_order ASC, created_at ASC, id ASC"
    );
    let rows = sqlx::query(&sql)
        .bind(tutorial_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(rows.iter().map(row_to_post).collect())
}

pub async fn get_podcast_episode(
    pool: &SqlitePool,
    post_id: &str,
) -> AppResult<Option<PodcastEpisodeRow>> {
    let row = sqlx::query(
        "SELECT audio_url, audio_type, duration_seconds, episode_number, season_number, episode_type, explicit, guid \
         FROM podcast_episodes WHERE post_id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;
    Ok(row.map(|r| PodcastEpisodeRow {
        audio_url: r.try_get("audio_url").unwrap_or_default(),
        audio_type: r
            .try_get("audio_type")
            .unwrap_or_else(|_| "audio/mpeg".to_string()),
        duration_seconds: r.try_get("duration_seconds").unwrap_or(0),
        episode_number: r.try_get("episode_number").ok(),
        season_number: r.try_get("season_number").ok(),
        episode_type: r
            .try_get("episode_type")
            .unwrap_or_else(|_| "full".to_string()),
        explicit: r.try_get::<i64, _>("explicit").unwrap_or(0) != 0,
        guid: r.try_get("guid").ok(),
    }))
}

pub async fn get_software_profile(
    pool: &SqlitePool,
    post_id: &str,
) -> AppResult<Option<SoftwareProfileRow>> {
    let row = sqlx::query(
        "SELECT version, license, repository_url, download_url, platform, architecture \
         FROM software_profiles WHERE post_id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;
    Ok(row.map(|r| SoftwareProfileRow {
        version: r.try_get("version").unwrap_or_default(),
        license: r.try_get("license").ok(),
        repository_url: r.try_get("repository_url").ok(),
        download_url: r.try_get("download_url").ok(),
        platform: r.try_get("platform").unwrap_or_else(|_| "any".to_string()),
        architecture: r
            .try_get("architecture")
            .unwrap_or_else(|_| "any".to_string()),
    }))
}

pub async fn get_term_by_slug_and_taxonomy(
    pool: &SqlitePool,
    slug: &str,
    taxonomy: &str,
) -> AppResult<Option<TermRow>> {
    let row =
        sqlx::query("SELECT id, slug, name, taxonomy FROM terms WHERE slug = ? AND taxonomy = ?")
            .bind(slug)
            .bind(taxonomy)
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)?;
    Ok(row.map(|r| TermRow {
        id: r.try_get("id").unwrap_or_default(),
        slug: r.try_get("slug").unwrap_or_default(),
        name: r.try_get("name").unwrap_or_default(),
        taxonomy: r.try_get("taxonomy").unwrap_or_default(),
    }))
}

pub async fn list_posts_by_term(
    pool: &SqlitePool,
    term_id: &str,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Post>, i64)> {
    let limit = if limit <= 0 { 10 } else { limit };
    let offset = offset.max(0);

    let count_row = sqlx::query(
        "SELECT COUNT(*) as c FROM posts p \
         JOIN post_terms pt ON pt.post_id = p.id \
         WHERE pt.term_id = ? AND p.status = 'published' AND p.visibility = 'public'",
    )
    .bind(term_id)
    .fetch_one(pool)
    .await
    .map_err(AppError::Database)?;
    let total: i64 = count_row.try_get("c").unwrap_or(0);

    let sql = format!(
        "SELECT {POST_COLUMNS_P} FROM posts p \
         JOIN post_terms pt ON pt.post_id = p.id \
         WHERE pt.term_id = ? AND p.status = 'published' AND p.visibility = 'public' \
         ORDER BY COALESCE(p.published_at, p.created_at) DESC, p.created_at DESC, p.id DESC \
         LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query(&sql)
        .bind(term_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;
    Ok((rows.iter().map(row_to_post).collect(), total))
}
