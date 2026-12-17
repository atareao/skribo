//! Comment repository: CRUD + thread CRT + status transitions.
//! Uses sqlx raw queries (no macros) following db.rs patterns.

#![allow(dead_code)]

use sqlx::Row;
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::models::comment::{Comment, CommentStatus, CommentThread};
use chrono::{DateTime, NaiveDateTime, Utc};

// Columnas de comentario para SELECT completo.
const COMMENT_COLUMNS: &str = "id, episode_id, parent_id, author_name, author_email,
    author_url, content_md, content_html, status, mastodon_url,
    mastodon_account, ip_hash, user_agent, created_at, updated_at";

// Helper: parsear DateTime<Utc> desde string de SQLite (%Y-%m-%d %H:%M:%S).
fn parse_db_datetime(s: &str) -> DateTime<Utc> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
        .map(|dt| DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn comment_status_to_str(s: CommentStatus) -> &'static str {
    match s {
        CommentStatus::Pending => "pending",
        CommentStatus::Approved => "approved",
        CommentStatus::Spam => "spam",
    }
}

fn comment_status_from_str(s: &str) -> CommentStatus {
    match s.to_lowercase().as_str() {
        "approved" => CommentStatus::Approved,
        "spam" => CommentStatus::Spam,
        _ => CommentStatus::Pending,
    }
}

fn row_to_comment(r: &sqlx::sqlite::SqliteRow) -> Comment {
    Comment {
        id: r.try_get("id").unwrap_or(0),
        episode_id: r.try_get("episode_id").unwrap_or(0),
        parent_id: r.try_get("parent_id").ok().flatten(),
        author_name: r.try_get("author_name").unwrap_or_default(),
        author_email: r.try_get("author_email").ok().flatten(),
        author_url: r.try_get("author_url").ok().flatten(),
        content_md: r.try_get("content_md").unwrap_or_default(),
        content_html: r.try_get("content_html").unwrap_or_default(),
        status: comment_status_from_str(
            r.try_get::<String, _>("status")
                .unwrap_or_else(|_| "pending".to_string())
                .as_str(),
        ),
        mastodon_url: r.try_get("mastodon_url").ok().flatten(),
        mastodon_account: r.try_get("mastodon_account").ok().flatten(),
        ip_hash: r.try_get("ip_hash").ok().flatten(),
        user_agent: r.try_get("user_agent").ok().flatten(),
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
    }
}

fn map_db_error(e: sqlx::Error) -> AppError {
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().map(|c| c == "2067").unwrap_or(false)
            || (msg.contains("UNIQUE") && msg.contains("comments"));
        if is_unique {
            return AppError::Conflict("duplicado".to_string());
        }
    }
    AppError::Database(e)
}

/// Payload para creación de comentario.
#[derive(Debug, Clone)]
pub struct NewComment {
    pub episode_id: i64,
    pub parent_id: Option<i64>,
    pub author_name: String,
    pub author_email: Option<String>,
    pub author_url: Option<String>,
    pub content_md: String,
    pub content_html: String,
    pub status: CommentStatus,
    pub mastodon_url: Option<String>,
    pub mastodon_account: Option<String>,
    pub ip_hash: Option<String>,
    pub user_agent: Option<String>,
}

/// Crea un comentario nuevo.
pub async fn create(pool: &SqlitePool, input: &NewComment) -> AppResult<Comment> {
    if input.author_name.trim().is_empty() {
        return Err(AppError::Validation("author_name es requerido".to_string()));
    }
    if input.content_md.trim().is_empty() && input.content_html.trim().is_empty() {
        return Err(AppError::Validation(
            "content_md o content_html es requerido".to_string(),
        ));
    }

    if let Some(parent_id) = input.parent_id {
        let parent = get_by_id(pool, &parent_id.to_string())
            .await
            .map_err(|e| match e {
                AppError::NotFound(_) => {
                    AppError::Validation(format!("parent_id {parent_id} no existe"))
                }
                other => other,
            })?;
        if parent.episode_id != input.episode_id {
            return Err(AppError::Validation(
                "parent_id pertenece a otro episodio (cross-episode reply no permitido)"
                    .to_string(),
            ));
        }
    }

    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let result = sqlx::query(
        "INSERT INTO comments (episode_id, parent_id, author_name, author_email,
            author_url, content_md, content_html, status, mastodon_url,
            mastodon_account, ip_hash, user_agent, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(input.episode_id)
    .bind(input.parent_id)
    .bind(&input.author_name)
    .bind(&input.author_email)
    .bind(&input.author_url)
    .bind(&input.content_md)
    .bind(&input.content_html)
    .bind(comment_status_to_str(input.status))
    .bind(&input.mastodon_url)
    .bind(&input.mastodon_account)
    .bind(&input.ip_hash)
    .bind(&input.user_agent)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(map_db_error)?;

    let id = result.last_insert_rowid();
    get_by_id(pool, &id.to_string()).await
}

/// Obtiene un comentario por ID.
pub async fn get_by_id(pool: &SqlitePool, id: &str) -> AppResult<Comment> {
    let sql = format!("SELECT {COMMENT_COLUMNS} FROM comments WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(row_to_comment(&r)),
        None => Err(AppError::NotFound(format!("comentario {id} no encontrado"))),
    }
}

/// Lista comentarios de un episodio, con filtro de status opcional.
pub async fn list_by_episode(
    pool: &SqlitePool,
    episode_id: i64,
    status_filter: Option<CommentStatus>,
) -> AppResult<Vec<Comment>> {
    let (sql, bind_status): (String, Option<String>) = if let Some(status) = status_filter {
        (
            format!(
                "SELECT {COMMENT_COLUMNS} FROM comments WHERE episode_id = ? AND status = ? ORDER BY created_at DESC"
            ),
            Some(comment_status_to_str(status).to_string()),
        )
    } else {
        (
            format!(
                "SELECT {COMMENT_COLUMNS} FROM comments WHERE episode_id = ? ORDER BY created_at DESC"
            ),
            None,
        )
    };

    let mut q = sqlx::query(&sql).bind(episode_id);
    if let Some(s) = bind_status {
        q = q.bind(s);
    }
    let rows = q.fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.iter().map(row_to_comment).collect())
}

/// Aproba un comentario (cambia status a Approved).
pub async fn approve(pool: &SqlitePool, id: &str) -> AppResult<Comment> {
    set_status(pool, id, CommentStatus::Approved).await
}

/// Cambia el status de un comentario.
pub async fn set_status(pool: &SqlitePool, id: &str, status: CommentStatus) -> AppResult<Comment> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let id_num: i64 = id
        .parse()
        .map_err(|_| AppError::NotFound(format!("comentario {id} no encontrado")))?;

    let _ = sqlx::query("UPDATE comments SET status = ?, updated_at = ? WHERE id = ?")
        .bind(comment_status_to_str(status))
        .bind(&now)
        .bind(id_num)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

    get_by_id(pool, id).await
}

/// Elimina un comentario.
pub async fn delete(pool: &SqlitePool, id: &str) -> AppResult<()> {
    let _ = get_by_id(pool, id).await?;
    let id_num: i64 = id
        .parse()
        .map_err(|_| AppError::NotFound(format!("comentario {id} no encontrado")))?;

    sqlx::query("DELETE FROM comments WHERE id = ?")
        .bind(id_num)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

    Ok(())
}

/// Obtiene el hilo de comentarios para un episodio usando CTE recursivo.
/// Devuelve un Vec<CommentThread> con el árbol anidado ordenado por created_at.
pub async fn get_thread(pool: &SqlitePool, episode_id: i64) -> AppResult<Vec<CommentThread>> {
    // CTE recursivo para obtener el árbol de comentarios
    let sql = "WITH RECURSIVE comment_tree AS (
            SELECT id, episode_id, parent_id, author_name, author_email, author_url,
                   content_md, content_html, status, mastodon_url, mastodon_account,
                   ip_hash, user_agent, created_at, updated_at, 0 as depth
            FROM comments
            WHERE episode_id = ? AND parent_id IS NULL

            UNION ALL

            SELECT c.id, c.episode_id, c.parent_id, c.author_name, c.author_email, c.author_url,
                   c.content_md, c.content_html, c.status, c.mastodon_url, c.mastodon_account,
                   c.ip_hash, c.user_agent, c.created_at, c.updated_at, ct.depth + 1
            FROM comments c
            INNER JOIN comment_tree ct ON c.parent_id = ct.id
            WHERE c.episode_id = ? AND ct.depth < 50
        )
        SELECT id, episode_id, parent_id, author_name, author_email, author_url,
               content_md, content_html, status, mastodon_url, mastodon_account,
               ip_hash, user_agent, created_at, updated_at, depth
        FROM comment_tree
        ORDER BY depth ASC, created_at ASC, id ASC";

    let rows = sqlx::query(sql)
        .bind(episode_id)
        .bind(episode_id)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

    // Build flat list with depth
    let mut flat: Vec<(Comment, i32)> = Vec::new();
    for r in &rows {
        let comment = row_to_comment(r);
        let depth: i32 = r.try_get("depth").unwrap_or(0);
        flat.push((comment, depth));
    }

    // Build tree: index nodes by id
    use std::collections::HashMap;
    let mut nodes: HashMap<i64, CommentThread> = HashMap::new();
    let mut root_ids: Vec<i64> = Vec::new();
    let mut children_map: HashMap<i64, Vec<i64>> = HashMap::new();

    for (comment, depth) in &flat {
        nodes.insert(
            comment.id,
            CommentThread {
                comment: comment.clone(),
                children: Vec::new(),
                depth: *depth,
            },
        );
        if let Some(pid) = comment.parent_id {
            children_map.entry(pid).or_default().push(comment.id);
        } else {
            root_ids.push(comment.id);
        }
    }

    fn build_node(
        id: i64,
        nodes: &HashMap<i64, CommentThread>,
        children_map: &HashMap<i64, Vec<i64>>,
    ) -> Option<CommentThread> {
        let mut node = nodes.get(&id)?.clone();
        if let Some(child_ids) = children_map.get(&id) {
            let mut kids: Vec<CommentThread> = child_ids
                .iter()
                .filter_map(|cid| build_node(*cid, nodes, children_map))
                .collect();
            kids.sort_by(|a, b| {
                a.comment
                    .created_at
                    .cmp(&b.comment.created_at)
                    .then(a.comment.id.cmp(&b.comment.id))
            });
            node.children = kids;
        }
        Some(node)
    }

    let mut roots: Vec<CommentThread> = root_ids
        .iter()
        .filter_map(|id| build_node(*id, &nodes, &children_map))
        .collect();
    roots.sort_by(|a, b| {
        a.comment
            .created_at
            .cmp(&b.comment.created_at)
            .then(a.comment.id.cmp(&b.comment.id))
    });

    Ok(roots)
}
