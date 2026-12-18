//! Comentario model: comments + hilos + federación Mastodon.
//! Definido por el OpenSpec `series-episodes-refactor` / specs/database.md T1.8, T1.14, T5.

use chrono::DateTime;
use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Estado de comentario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommentStatus {
    Pending,
    Approved,
    Spam,
}

/// Comentario completo (fila `comments`).
/// FK → episodes.id (no posts), soporta hilos y campos federados Mastodon.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: i64,
    pub episode_id: i64,        // FK → episodes.id, CASCADE
    pub parent_id: Option<i64>, // FK → comments.id, CASCADE (hilos)
    pub author_name: String,    // NOT NULL
    pub author_email: Option<String>,
    pub author_url: Option<String>,
    pub content_md: String,               // NOT NULL
    pub content_html: String,             // Sanitizado ammonia, NOT NULL
    pub status: CommentStatus,            // 'pending' | 'approved' | 'spam'
    pub mastodon_url: Option<String>,     // URL original si federado
    pub mastodon_account: Option<String>, // @usuario@instancia
    pub ip_hash: Option<String>,          // Hash IP para rate-limit
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Hilos de comentarios (recursivo CTE helper).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentThread {
    pub comment: Comment,
    pub children: Vec<CommentThread>,
    pub depth: i32,
}

/// Resultado de crear un comentario (con autorialeves).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewCommentResult {
    pub comment_id: i64,
    pub author_identity: String,
}

/// Nota ActivityPub entrante (Mastodon → Skribo).
/// Se usa para deserializar payloads de federación y deduplicar por `id` (URL).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityPubNote {
    pub id: String,
    #[serde(rename = "type", default)]
    pub note_type: Option<String>,
    #[serde(default)]
    pub attributed_to: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub in_reply_to: Option<String>,
}
