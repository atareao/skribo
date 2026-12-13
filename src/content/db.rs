//! Persistencia del dominio de posts (CRUD + validaciones).

use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::markdown::render_markdown;

use super::models::{
    AdminPostResponse, NewPost, NewRedirect, PodcastMeta, Post, PostStatus, PostType, Redirect,
    SoftwareMeta,
};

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

/// Normaliza y valida un slug: trim + minúsculas, y patrón URL-safe.
/// Acepta solo `[a-z0-9]+(?:-[a-z0-9]+)*` (sin barras, sin espacios, sin `..`).
pub fn normalize_and_validate_slug(raw: &str) -> AppResult<String> {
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
                "slug inválido: solo se permiten minúsculas ASCII, dígitos y guiones (formato: a-z0-9-separado-por-guiones)".to_string(),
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

// NOTA (endurecimiento futuro): las columnas críticas (id, slug, timestamps)
// usan `unwrap_or_default()`. Hoy es seguro porque la SELECT fija las columnas
// (POST_COLUMNS) y el esquema lo garantiza la migración; pero si el esquema y
// el código divergen, el fallo se manifestaría como valores vacíos silenciosos
// en lecturas en vez de un error tipado. Valorar migrar a `try_get` con
// propagación de `AppError::Database` si se introduce acceso desde rutas públicas.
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

const POST_COLUMNS: &str = "id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id, meta_title, meta_description, canonical_url, og_title, og_description, og_image_id, robots_noindex, focus_keyword, template_name";
const POST_COLUMNS_P: &str = "p.id, p.slug, p.post_type, p.title, p.summary, p.content_md, p.content_html, p.status, p.visibility, p.password_hash, p.published_at, p.created_at, p.updated_at, p.tutorial_id, p.featured_media_id, p.chapter_order, p.external_id, p.meta_title, p.meta_description, p.canonical_url, p.og_title, p.og_description, p.og_image_id, p.robots_noindex, p.focus_keyword, p.template_name";

/// Valida las reglas de negocio previas a persistir (slug ya normalizado).
fn validate_new_post_fields(input: &NewPost, normalized_slug: &str) -> AppResult<()> {
    if normalized_slug.is_empty() {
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
    // UNIQUE(post_type, slug) → 409 Conflict.
    // Se prefiere la clasificación del driver (kind/código extendido SQLite
    // 2067 = SQLITE_CONSTRAINT_UNIQUE) sobre el texto del mensaje, cuyo
    // formato puede variar entre versiones de SQLite; el texto queda como
    // respaldo. Sin cambio de comportamiento externo.
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().map(|c| c == "2067").unwrap_or(false)
            || (msg.contains("UNIQUE")
                && (msg.contains("posts.slug") || msg.contains("post_type")));
        if is_unique {
            return AppError::Conflict("slug ya existe para este post_type".to_string());
        }
    }
    AppError::Database(e)
}

/// Normaliza `template_name`: vacío/solo espacios = sin override (NULL).
fn normalized_template_name(value: &Option<String>) -> Option<&str> {
    match value.as_deref() {
        Some(name) if !name.trim().is_empty() => Some(name),
        _ => None,
    }
}

/// Crea un post: UUID v7, content_html precompilado, timestamps.
pub async fn create_post(pool: &SqlitePool, input: &NewPost) -> AppResult<Post> {
    let slug = normalize_and_validate_slug(&input.slug)?;
    validate_new_post_fields(input, &slug)?;

    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();
    let rendered = render_markdown(&input.content_md);
    let published_at: Option<String> = if input.status == PostStatus::Published {
        Some(now.clone())
    } else {
        None
    };

    let result = sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id, meta_title, meta_description, canonical_url, og_title, og_description, og_image_id, robots_noindex, focus_keyword, template_name) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&slug)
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
    .bind(&input.featured_media_id)
    .bind(input.chapter_order)
    .bind(&input.external_id)
    .bind(&input.meta_title)
    .bind(&input.meta_description)
    .bind(&input.canonical_url)
    .bind(&input.og_title)
    .bind(&input.og_description)
    .bind(&input.og_image_id)
    .bind(input.robots_noindex)
    .bind(&input.focus_keyword)
    .bind(normalized_template_name(&input.template_name))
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
            sqlx::query("INSERT OR IGNORE INTO post_terms (post_id, term_id) VALUES (?, ?)")
                .bind(&id)
                .bind(&term_id)
                .execute(pool)
                .await
                .map_err(AppError::Database)?;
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
    let slug = normalize_and_validate_slug(&input.slug)?;
    validate_new_post_fields(input, &slug)?;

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
        "UPDATE posts SET slug = ?, post_type = ?, title = ?, summary = ?, content_md = ?, content_html = ?, status = ?, visibility = ?, password_hash = ?, published_at = ?, updated_at = ?, tutorial_id = ?, featured_media_id = ?, chapter_order = ?, meta_title = ?, meta_description = ?, canonical_url = ?, og_title = ?, og_description = ?, og_image_id = ?, robots_noindex = ?, focus_keyword = ?, template_name = ? WHERE id = ?",
    )
    .bind(&slug)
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
    .bind(&input.featured_media_id)
    .bind(input.chapter_order)
    .bind(&input.meta_title)
    .bind(&input.meta_description)
    .bind(&input.canonical_url)
    .bind(&input.og_title)
    .bind(&input.og_description)
    .bind(&input.og_image_id)
    .bind(input.robots_noindex)
    .bind(&input.focus_keyword)
    .bind(normalized_template_name(&input.template_name))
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

    // Sincronizar términos en transacción: borrar existentes e insertar los nuevos
    // (si existen en terms). Ignora slugs inexistentes.
    let mut tx = pool.begin().await.map_err(AppError::Database)?;
    sqlx::query("DELETE FROM post_terms WHERE post_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;
    for slug in &input.term_slugs {
        if let Some(row) = sqlx::query("SELECT id FROM terms WHERE slug = ?")
            .bind(slug)
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::Database)?
        {
            let term_id: String = row.try_get("id").map_err(AppError::Database)?;
            sqlx::query("INSERT OR IGNORE INTO post_terms (post_id, term_id) VALUES (?, ?)")
                .bind(id)
                .bind(&term_id)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
        }
    }
    tx.commit().await.map_err(AppError::Database)?;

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

    // Reconstruir el índice FTS5 desde la tabla de contenido (external-content).
    // Cura cualquier desincronización previa (p. ej. entradas borradas a mano).
    sqlx::query("INSERT INTO posts_fts(posts_fts) VALUES ('rebuild')")
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

    Ok(count)
}

/// Convierte texto libre en expresión MATCH segura de FTS5.
///
/// Cada término se entrecomilla (las `"` internas se duplican, escape FTS5) y
/// se descartan los términos sin caracteres alfanuméricos (operadores sueltos
/// como `*` o paréntesis). Devuelve `None` si no queda ningún término útil.
/// Semántica de los términos múltiples: AND implícito (espacio).
fn fts_match_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .filter(|term| term.chars().any(char::is_alphanumeric))
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

/// Busca posts por texto completo (FTS5 + BM25).
///
/// - Insensible a diacríticos gracias al tokenizador `unicode61 remove_diacritics 2`.
/// - Ordena por relevancia BM25 (menor = más relevante, valor negativo de FTS5).
pub async fn search_posts(
    pool: &SqlitePool,
    q: &super::models::SearchPostsQuery,
) -> AppResult<(Vec<super::models::SearchHit>, i64)> {
    let Some(query) = fts_match_query(&q.query) else {
        return Err(AppError::Validation("q es requerido".to_string()));
    };
    let query = query.as_str();
    let limit = if q.limit <= 0 { 20 } else { q.limit };
    let offset = q.offset.max(0);

    // Filtros opcionales sobre la tabla `posts` (parámetros ligados, sin
    // interpolación). Se aplican junto al MATCH de FTS para no romper el
    // ranking BM25 ni el total.
    let mut filter_clauses: Vec<&str> = Vec::new();
    if q.post_type.is_some() {
        filter_clauses.push("p.post_type = ?");
    }
    if q.status.is_some() {
        filter_clauses.push("p.status = ?");
    }
    let filter_sql = if filter_clauses.is_empty() {
        String::new()
    } else {
        format!(" AND {}", filter_clauses.join(" AND "))
    };

    let count_sql = format!(
        "SELECT COUNT(*) as c \
         FROM posts_fts \
         JOIN posts p ON p.rowid = posts_fts.rowid \
         WHERE posts_fts MATCH ?{filter_sql}"
    );
    let mut count_q = sqlx::query(&count_sql).bind(query);
    if let Some(t) = q.post_type {
        count_q = count_q.bind(t.as_str());
    }
    if let Some(s) = q.status {
        count_q = count_q.bind(s.as_str());
    }
    let count_row = count_q.fetch_one(pool).await.map_err(AppError::Database)?;
    let total: i64 = count_row.try_get("c").unwrap_or(0);

    let sql = format!(
        "SELECT {POST_COLUMNS_P}, bm25(posts_fts) AS rank \
         FROM posts_fts \
         JOIN posts p ON p.rowid = posts_fts.rowid \
         WHERE posts_fts MATCH ?{filter_sql} \
         ORDER BY bm25(posts_fts) \
         LIMIT ? OFFSET ?"
    );
    let mut list_q = sqlx::query(&sql).bind(query);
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

    let hits = rows
        .iter()
        .map(|row| super::models::SearchHit {
            post: row_to_post(row),
            rank: row.try_get::<f64, _>("rank").unwrap_or(0.0),
        })
        .collect();

    Ok((hits, total))
}

/// Obtiene metadatos de podcast para un post (si existe).
pub async fn get_podcast_meta(pool: &SqlitePool, post_id: &str) -> AppResult<Option<PodcastMeta>> {
    let row = sqlx::query(
        "SELECT audio_url, audio_type, duration_seconds, episode_number, season_number, episode_type, explicit, guid \
         FROM podcast_episodes WHERE post_id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    Ok(row.map(|r| PodcastMeta {
        audio_url: r.try_get("audio_url").unwrap_or_default(),
        audio_type: r
            .try_get("audio_type")
            .unwrap_or_else(|_| "audio/mpeg".to_string()),
        duration_seconds: r.try_get("duration_seconds").unwrap_or(0),
        episode_number: r.try_get("episode_number").ok().flatten(),
        season_number: r.try_get("season_number").ok().flatten(),
        episode_type: r.try_get("episode_type").ok().flatten(),
        explicit: r
            .try_get::<i64, _>("explicit")
            .map(|v| v != 0)
            .unwrap_or(false),
        guid: r.try_get("guid").ok().flatten(),
    }))
}

/// Obtiene metadatos de software para un post (si existe).
pub async fn get_software_meta(
    pool: &SqlitePool,
    post_id: &str,
) -> AppResult<Option<SoftwareMeta>> {
    let row = sqlx::query(
        "SELECT version, license, repository_url, download_url, changelog_md, requirements_md, platform, architecture \
         FROM software_profiles WHERE post_id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    Ok(row.map(|r| SoftwareMeta {
        version: r.try_get("version").unwrap_or_default(),
        license: r.try_get("license").ok().flatten(),
        repository_url: r.try_get("repository_url").ok().flatten(),
        download_url: r.try_get("download_url").ok().flatten(),
        changelog_md: r.try_get("changelog_md").ok().flatten(),
        requirements_md: r.try_get("requirements_md").ok().flatten(),
        platform: r.try_get("platform").ok().flatten(),
        architecture: r.try_get("architecture").ok().flatten(),
    }))
}

/// Obtiene slugs de términos asociados a un post (ordenados).
pub async fn get_term_slugs(pool: &SqlitePool, post_id: &str) -> AppResult<Vec<String>> {
    let rows = sqlx::query(
        "SELECT t.slug FROM terms t \
         JOIN post_terms pt ON pt.term_id = t.id \
         WHERE pt.post_id = ? \
         ORDER BY t.slug ASC",
    )
    .bind(post_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    Ok(rows
        .into_iter()
        .map(|r| r.try_get("slug").unwrap_or_default())
        .collect())
}

/// Obtiene respuesta admin completa: Post + metadatos 1:1 + términos.
pub async fn get_admin_post(pool: &SqlitePool, id: &str) -> AppResult<AdminPostResponse> {
    let post = get_post_by_id(pool, id).await?;
    let podcast = get_podcast_meta(pool, id).await?;
    let software = get_software_meta(pool, id).await?;
    let term_slugs = get_term_slugs(pool, id).await?;
    let featured_image_url = match &post.featured_media_id {
        Some(media_id) => {
            let row = sqlx::query("SELECT filename FROM media_files WHERE id = ?")
                .bind(media_id)
                .fetch_optional(pool)
                .await
                .map_err(AppError::Database)?;
            row.and_then(|r| r.try_get::<String, _>("filename").ok())
                .map(|filename| format!("/media/{filename}"))
        }
        None => None,
    };

    Ok(AdminPostResponse {
        post,
        podcast,
        software,
        featured_image_url,
        term_slugs,
    })
}

// ── Redirects CRUD ──

fn row_to_redirect(row: &sqlx::sqlite::SqliteRow) -> Redirect {
    Redirect {
        id: row.try_get("id").unwrap_or_default(),
        from_path: row.try_get("from_path").unwrap_or_default(),
        to_path: row.try_get("to_path").unwrap_or_default(),
        status_code: row.try_get("status_code").unwrap_or(301),
        created_at: row.try_get("created_at").unwrap_or_default(),
        updated_at: row.try_get("updated_at").unwrap_or_default(),
    }
}

fn is_valid_redirect_status_code(code: i64) -> bool {
    matches!(code, 301 | 302 | 307 | 308)
}

fn validate_redirect_input(input: &NewRedirect) -> AppResult<()> {
    // CR/LF check on raw input before trim (trim would hide trailing CR/LF).
    // Mensaje distingue el campo para no confundir al cliente.
    if input.from_path.as_bytes().contains(&b'\r') || input.from_path.as_bytes().contains(&b'\n') {
        return Err(AppError::Validation(
            "from_path no puede contener CR/LF".to_string(),
        ));
    }
    if input.to_path.as_bytes().contains(&b'\r') || input.to_path.as_bytes().contains(&b'\n') {
        return Err(AppError::Validation(
            "Destino no seguro: to_path no puede contener CR/LF".to_string(),
        ));
    }

    let from = input.from_path.trim();
    let to = input.to_path.trim();

    // Política case-sensitivity (fijada por tests):
    // - from_path/to_path se almacenan y buscan case-sensitive (UNIQUE/lookup SQL).
    // - self-loop se rechaza case-insensitive para bloquear /A/ -> /a/.
    if !crate::public::redirects::is_safe_redirect_target(from) {
        return Err(AppError::Validation(
            "from_path no es un path same-site seguro: debe ser un path relativo que empiece por '/'"
                .to_string(),
        ));
    }
    if !crate::public::redirects::is_safe_redirect_target(to) {
        return Err(AppError::Validation(
            "Destino no seguro: to_path debe ser un path relativo same-site".to_string(),
        ));
    }
    if crate::public::redirects::is_self_loop(from, to) {
        return Err(AppError::Validation(
            "Self-loop detectado: from_path y to_path resuelven al mismo path".to_string(),
        ));
    }
    if !is_valid_redirect_status_code(input.status_code) {
        return Err(AppError::Validation(
            "status_code inválido: debe ser 301, 302, 307 o 308".to_string(),
        ));
    }
    Ok(())
}

fn map_redirect_db_error(e: sqlx::Error) -> AppError {
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().is_some_and(|c| c == "2067")
            || (msg.contains("UNIQUE") && msg.contains("from_path"));
        if is_unique {
            return AppError::Conflict("from_path ya existe".to_string());
        }
    }
    AppError::Database(e)
}

/// Límite por defecto de paginación de redirects.
pub const DEFAULT_REDIRECTS_LIMIT: i64 = 20;
/// Límite superior de paginación de redirects (clamp defensivo).
pub const MAX_REDIRECTS_LIMIT: i64 = 100;

/// Clampa `limit` a [1, 100]: `<=0` → 20, `>100` → 100.
pub fn clamp_redirect_limit(limit: i64) -> i64 {
    if limit <= 0 {
        DEFAULT_REDIRECTS_LIMIT
    } else {
        limit.min(MAX_REDIRECTS_LIMIT)
    }
}

/// Lista redirects con paginación. Devuelve (items, total).
pub async fn list_redirects(
    pool: &SqlitePool,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Redirect>, i64)> {
    let limit = clamp_redirect_limit(limit);
    let offset = offset.max(0);

    let total_row = sqlx::query("SELECT COUNT(*) as c FROM redirects")
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)?;
    let total: i64 = total_row.try_get("c").unwrap_or(0);

    let rows = sqlx::query(
        "SELECT id, from_path, to_path, status_code, created_at, updated_at \
         FROM redirects ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    Ok((rows.iter().map(row_to_redirect).collect(), total))
}

/// Obtiene un redirect por id.
pub async fn get_redirect(pool: &SqlitePool, id: &str) -> AppResult<Redirect> {
    let row = sqlx::query(
        "SELECT id, from_path, to_path, status_code, created_at, updated_at \
         FROM redirects WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    match row {
        Some(r) => Ok(row_to_redirect(&r)),
        None => Err(AppError::NotFound(format!("redirect {id} no encontrado"))),
    }
}

/// Crea un redirect.
pub async fn create_redirect(pool: &SqlitePool, input: &NewRedirect) -> AppResult<Redirect> {
    validate_redirect_input(input)?;
    let from = input.from_path.trim().to_string();
    let to = input.to_path.trim().to_string();

    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();

    let result = sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&from)
    .bind(&to)
    .bind(input.status_code)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_redirect_db_error(e));
    }

    get_redirect(pool, &id).await
}

/// Actualiza un redirect.
pub async fn update_redirect(
    pool: &SqlitePool,
    id: &str,
    input: &NewRedirect,
) -> AppResult<Redirect> {
    validate_redirect_input(input)?;
    let from = input.from_path.trim().to_string();
    let to = input.to_path.trim().to_string();

    // Comprobar existencia
    let _ = get_redirect(pool, id).await?;

    let now = now_utc();
    let result = sqlx::query(
        "UPDATE redirects SET from_path = ?, to_path = ?, status_code = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&from)
    .bind(&to)
    .bind(input.status_code)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_redirect_db_error(e));
    }

    get_redirect(pool, id).await
}

/// Borra un redirect.
pub async fn delete_redirect(pool: &SqlitePool, id: &str) -> AppResult<()> {
    let _ = get_redirect(pool, id).await?;
    sqlx::query("DELETE FROM redirects WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::models::{NewPost, PostStatus, PostType, Visibility};
    use sqlx::SqlitePool;
    use tempfile::TempDir;

    async fn test_pool() -> (SqlitePool, TempDir) {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("test.db");
        // Use SqliteConnectOptions like Database::new does
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&db_path)
                    .create_if_missing(true)
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        // Run migrations
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        (pool, dir)
    }

    fn base_new_post(slug: &str) -> NewPost {
        NewPost {
            slug: slug.to_string(),
            post_type: PostType::Post,
            title: "Test Post".to_string(),
            summary: Some("Test summary".to_string()),
            content_md: "# Test\n\nContent".to_string(),
            status: PostStatus::Published,
            visibility: Visibility::Public,
            tutorial_id: None,
            chapter_order: 0,
            password_hash: None,
            featured_media_id: None,
            external_id: None,
            // SEO fields
            meta_title: None,
            meta_description: None,
            canonical_url: None,
            og_title: None,
            og_description: None,
            og_image_id: None,
            robots_noindex: 0,
            focus_keyword: None,
            template_name: None,
            podcast: None,
            software: None,
            term_slugs: Vec::new(),
        }
    }

    // ── SEO fields: row ↔ struct mapping ──

    #[tokio::test]
    async fn row_to_post_maps_seo_fields_when_null() {
        let (pool, _dir) = test_pool().await;
        let input = base_new_post("seo-null-test");
        let created = create_post(&pool, &input).await.unwrap();

        // Verify all SEO fields are None/0 by default
        assert!(created.meta_title.is_none());
        assert!(created.meta_description.is_none());
        assert!(created.canonical_url.is_none());
        assert!(created.og_title.is_none());
        assert!(created.og_description.is_none());
        assert!(created.og_image_id.is_none());
        assert_eq!(created.robots_noindex, 0);
        assert!(created.focus_keyword.is_none());
    }

    #[tokio::test]
    async fn row_to_post_maps_seo_fields_when_present() {
        let (pool, _dir) = test_pool().await;

        // Insert directly with SEO fields to test row_to_post
        let id = uuid::Uuid::now_v7().to_string();
        let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        sqlx::query(
            "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at, chapter_order, meta_title, meta_description, canonical_url, og_title, og_description, og_image_id, robots_noindex, focus_keyword) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
        )
        .bind(&id)
        .bind("seo-present-test")
        .bind("post")
        .bind("SEO Test")
        .bind(Some("Summary"))
        .bind("# Content")
        .bind("<p>Content</p>")
        .bind("published")
        .bind("public")
        .bind(Some(now.clone()))
        .bind(&now)
        .bind(&now)
        .bind(0)
        .bind(Some("Custom Meta Title"))
        .bind(Some("Custom meta description"))
        .bind(Some("https://custom.canonical/url/"))
        .bind(Some("Custom OG Title"))
        .bind(Some("Custom OG description"))
        .bind(None::<String>) // og_image_id
        .bind(1) // robots_noindex
        .bind(Some("focus keyword"))
        .execute(&pool)
        .await
        .unwrap();

        let post = get_post_by_id(&pool, &id).await.unwrap();
        assert_eq!(post.meta_title, Some("Custom Meta Title".to_string()));
        assert_eq!(
            post.meta_description,
            Some("Custom meta description".to_string())
        );
        assert_eq!(
            post.canonical_url,
            Some("https://custom.canonical/url/".to_string())
        );
        assert_eq!(post.og_title, Some("Custom OG Title".to_string()));
        assert_eq!(
            post.og_description,
            Some("Custom OG description".to_string())
        );
        assert_eq!(post.og_image_id, None);
        assert_eq!(post.robots_noindex, 1);
        assert_eq!(post.focus_keyword, Some("focus keyword".to_string()));
    }

    // ── SEO fields: persistence round-trip ──

    #[tokio::test]
    async fn create_and_get_post_persists_seo_fields() {
        let (pool, _dir) = test_pool().await;
        let mut input = base_new_post("seo-roundtrip-create");
        input.meta_title = Some("Override Title".to_string());
        input.meta_description = Some("Override description".to_string());
        input.canonical_url = Some("https://custom.canonical/url/".to_string());
        input.og_title = Some("Custom OG Title".to_string());
        input.og_description = Some("Custom OG description".to_string());
        input.robots_noindex = 1;
        input.focus_keyword = Some("focus keyword".to_string());
        let created = create_post(&pool, &input).await.unwrap();

        assert_eq!(created.meta_title, Some("Override Title".to_string()));
        assert_eq!(
            created.meta_description,
            Some("Override description".to_string())
        );
        assert_eq!(
            created.canonical_url,
            Some("https://custom.canonical/url/".to_string())
        );
        assert_eq!(created.og_title, Some("Custom OG Title".to_string()));
        assert_eq!(
            created.og_description,
            Some("Custom OG description".to_string())
        );
        assert_eq!(created.robots_noindex, 1);
        assert_eq!(created.focus_keyword, Some("focus keyword".to_string()));
    }

    #[tokio::test]
    async fn update_post_persists_seo_fields() {
        let (pool, _dir) = test_pool().await;
        let input = base_new_post("seo-roundtrip-update");
        let created = create_post(&pool, &input).await.unwrap();

        let mut update_input = base_new_post("seo-roundtrip-update");
        update_input.meta_title = Some("Updated Title".to_string());
        update_input.meta_description = Some("Updated description".to_string());
        update_input.canonical_url = Some("https://updated.canonical/url/".to_string());
        update_input.og_title = Some("Updated OG Title".to_string());
        update_input.og_description = Some("Updated OG description".to_string());
        update_input.robots_noindex = 1;
        update_input.focus_keyword = Some("updated focus".to_string());
        let updated = update_post(&pool, &created.id, &update_input)
            .await
            .unwrap();

        assert_eq!(updated.meta_title, Some("Updated Title".to_string()));
        assert_eq!(
            updated.meta_description,
            Some("Updated description".to_string())
        );
        assert_eq!(
            updated.canonical_url,
            Some("https://updated.canonical/url/".to_string())
        );
        assert_eq!(updated.og_title, Some("Updated OG Title".to_string()));
        assert_eq!(
            updated.og_description,
            Some("Updated OG description".to_string())
        );
        assert_eq!(updated.robots_noindex, 1);
        assert_eq!(updated.focus_keyword, Some("updated focus".to_string()));
    }

    // ── POST_COLUMNS coverage ──

    #[test]
    fn post_columns_includes_seo_fields() {
        // This test will verify that POST_COLUMNS constant includes all SEO columns
        // After migration, it should contain: meta_title, meta_description, canonical_url, og_title, og_description, og_image_id, robots_noindex, focus_keyword
        assert!(POST_COLUMNS.contains("meta_title"));
        assert!(POST_COLUMNS.contains("meta_description"));
        assert!(POST_COLUMNS.contains("canonical_url"));
        assert!(POST_COLUMNS.contains("og_title"));
        assert!(POST_COLUMNS.contains("og_description"));
        assert!(POST_COLUMNS.contains("og_image_id"));
        assert!(POST_COLUMNS.contains("robots_noindex"));
        assert!(POST_COLUMNS.contains("focus_keyword"));
        assert!(POST_COLUMNS.contains("template_name"));
    }

    #[test]
    fn post_columns_p_includes_seo_fields() {
        assert!(POST_COLUMNS_P.contains("meta_title"));
        assert!(POST_COLUMNS_P.contains("meta_description"));
        assert!(POST_COLUMNS_P.contains("canonical_url"));
        assert!(POST_COLUMNS_P.contains("og_title"));
        assert!(POST_COLUMNS_P.contains("og_description"));
        assert!(POST_COLUMNS_P.contains("og_image_id"));
        assert!(POST_COLUMNS_P.contains("robots_noindex"));
        assert!(POST_COLUMNS_P.contains("focus_keyword"));
        assert!(POST_COLUMNS_P.contains("template_name"));
    }

    // Original FTS tests
    #[test]
    fn fts_match_quotea_cada_termino() {
        assert_eq!(
            fts_match_query("canción rust").as_deref(),
            Some("\"canción\" \"rust\"")
        );
    }

    #[test]
    fn fts_match_duplica_comillas_internas() {
        assert_eq!(fts_match_query("a\"b").as_deref(), Some("\"a\"\"b\""));
    }

    #[test]
    fn fts_match_descarta_terminos_sin_alfanumericos() {
        assert_eq!(fts_match_query("rust * ( )").as_deref(), Some("\"rust\""));
    }

    #[test]
    fn fts_match_vacio_o_solo_signos_es_none() {
        assert_eq!(fts_match_query(""), None);
        assert_eq!(fts_match_query("   "), None);
        assert_eq!(fts_match_query("* ( )"), None);
    }
}
