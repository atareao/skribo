//! Tipos de dominio del contenido.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Tipo de contenido (7 valores, CHECK en BD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PostType {
    Post,
    Page,
    Tutorial,
    Chapter,
    Podcast,
    Software,
    Note,
}

impl PostType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PostType::Post => "post",
            PostType::Page => "page",
            PostType::Tutorial => "tutorial",
            PostType::Chapter => "chapter",
            PostType::Podcast => "podcast",
            PostType::Software => "software",
            PostType::Note => "note",
        }
    }
}

impl fmt::Display for PostType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for PostType {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "post" => Ok(PostType::Post),
            "page" => Ok(PostType::Page),
            "tutorial" => Ok(PostType::Tutorial),
            "chapter" => Ok(PostType::Chapter),
            "podcast" => Ok(PostType::Podcast),
            "software" => Ok(PostType::Software),
            "note" => Ok(PostType::Note),
            _ => Err(()),
        }
    }
}

/// Estado de publicación.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PostStatus {
    #[default]
    Draft,
    Published,
    Archived,
}

impl PostStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PostStatus::Draft => "draft",
            PostStatus::Published => "published",
            PostStatus::Archived => "archived",
        }
    }
}

impl fmt::Display for PostStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for PostStatus {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "draft" => Ok(PostStatus::Draft),
            "published" => Ok(PostStatus::Published),
            "archived" => Ok(PostStatus::Archived),
            _ => Err(()),
        }
    }
}

/// Visibilidad.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Public,
    Private,
    Password,
}

impl Visibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
            Visibility::Password => "password",
        }
    }
}

impl fmt::Display for Visibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Visibility {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "public" => Ok(Visibility::Public),
            "private" => Ok(Visibility::Private),
            "password" => Ok(Visibility::Password),
            _ => Err(()),
        }
    }
}

/// Post completo (fila de `posts`).
#[derive(Debug, Clone, Serialize)]
pub struct Post {
    pub id: String,
    pub slug: String,
    pub post_type: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub content_md: String,
    pub content_html: String,
    pub status: String,
    pub visibility: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tutorial_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub featured_media_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    pub chapter_order: i64,

    // ── Campos SEO (override opcional; si no se definen, se derivan en render) ──
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub og_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub og_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub og_image_id: Option<String>,
    #[serde(default)]
    pub robots_noindex: i64,
    /// Reservado para futuras integraciones (p. ej. SEO scoring, análisis semántico).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus_keyword: Option<String>,
    /// Nombre de plantilla pública (allowlist). NULL = por defecto del tipo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_name: Option<String>,
}

/// Payload de creación/actualización (sin id ni content_html: se deriva).
#[derive(Debug, Clone, Deserialize)]
pub struct NewPost {
    pub slug: String,
    pub post_type: PostType,
    pub title: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub content_md: String,
    #[serde(default)]
    pub status: PostStatus,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub tutorial_id: Option<String>,
    #[serde(default)]
    pub chapter_order: i64,
    #[serde(default)]
    pub password_hash: Option<String>,
    #[serde(default)]
    pub featured_media_id: Option<String>,
    /// Identificador externo (p. ej. `wp:<post_id>`). No lo expone la API admin.
    #[serde(default)]
    pub external_id: Option<String>,

    // ── Campos SEO (override opcional; si no se definen, se derivan en render) ──
    #[serde(default)]
    pub meta_title: Option<String>,
    #[serde(default)]
    pub meta_description: Option<String>,
    #[serde(default)]
    pub canonical_url: Option<String>,
    #[serde(default)]
    pub og_title: Option<String>,
    #[serde(default)]
    pub og_description: Option<String>,
    #[serde(default)]
    pub og_image_id: Option<String>,
    #[serde(default)]
    pub robots_noindex: i64,
    /// Reservado para futuras integraciones (p. ej. SEO scoring, análisis semántico).
    #[serde(default)]
    pub focus_keyword: Option<String>,
    /// Nombre de plantilla pública (allowlist). NULL/vacío = por defecto del tipo.
    #[serde(default)]
    pub template_name: Option<String>,

    // ── Metadatos 1:1 (opcionales en este alcance; se persisten si vienen) ──
    #[serde(default)]
    pub podcast: Option<PodcastMeta>,
    #[serde(default)]
    pub software: Option<SoftwareMeta>,
    /// Slugs de términos a asociar (taxonomías). Gancho: se resuelven si existen.
    #[serde(default)]
    pub term_slugs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PodcastMeta {
    pub audio_url: String,
    #[serde(default = "default_audio_type")]
    pub audio_type: String,
    #[serde(default)]
    pub duration_seconds: i64,
    #[serde(default)]
    pub episode_number: Option<i64>,
    #[serde(default)]
    pub season_number: Option<i64>,
    #[serde(default)]
    pub episode_type: Option<String>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub guid: Option<String>,
}

fn default_audio_type() -> String {
    "audio/mpeg".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SoftwareMeta {
    pub version: String,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub repository_url: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub changelog_md: Option<String>,
    #[serde(default)]
    pub requirements_md: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub architecture: Option<String>,
}

/// Respuesta enriquecida para el panel de admin (incluye Post + metadatos 1:1 + términos).
#[derive(Debug, Clone, Serialize)]
pub struct AdminPostResponse {
    #[serde(flatten)]
    pub post: Post,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub podcast: Option<PodcastMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub software: Option<SoftwareMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub featured_image_url: Option<String>,
    pub term_slugs: Vec<String>,
}
/// Filtros de búsqueda full-text.
#[derive(Debug, Clone)]
pub struct SearchPostsQuery {
    pub query: String,
    pub limit: i64,
    pub offset: i64,
    pub post_type: Option<PostType>,
    pub status: Option<PostStatus>,
}

/// Resultado de búsqueda: post + puntuación BM25 (menor = más relevante).
#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    #[serde(flatten)]
    pub post: Post,
    pub rank: f64,
}

/// Redirect almacenado en BD.
#[derive(Debug, Clone, Serialize)]
pub struct Redirect {
    pub id: String,
    pub from_path: String,
    pub to_path: String,
    pub status_code: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// Payload de creación/actualización de redirect.
#[derive(Debug, Clone, Deserialize)]
pub struct NewRedirect {
    pub from_path: String,
    pub to_path: String,
    #[serde(default = "default_redirect_status_code")]
    pub status_code: i64,
}

fn default_redirect_status_code() -> i64 {
    301
}

/// Re-exports from canonical models for compatibility
#[allow(unused_imports)]
pub use crate::models::meta::EpisodeMeta;
#[allow(unused_imports)]
pub use crate::models::series::SeriesType;
