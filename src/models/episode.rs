//! Episodio model: episodes → series + metadata.
//! Definido por el OpenSpec `series-episodes-refactor` / specs/database.md.

use crate::models::meta::EpisodeMeta;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Estado de episodio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EpisodeStatus {
    #[default]
    Draft,
    Published,
    Scheduled,
    Archived,
}

impl ::std::fmt::Display for EpisodeStatus {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            EpisodeStatus::Draft => write!(f, "draft"),
            EpisodeStatus::Published => write!(f, "published"),
            EpisodeStatus::Scheduled => write!(f, "scheduled"),
            EpisodeStatus::Archived => write!(f, "archived"),
        }
    }
}

impl FromStr for EpisodeStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.to_lowercase().as_str() {
            "draft" => EpisodeStatus::Draft,
            "published" => EpisodeStatus::Published,
            "scheduled" => EpisodeStatus::Scheduled,
            "archived" => EpisodeStatus::Archived,
            _ => EpisodeStatus::Draft,
        })
    }
}

/// Episodio completo (fila `episodes`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Episode {
    pub id: i64,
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
    pub created_at: String,
    pub updated_at: String,
    pub canonical_url: Option<String>,
    pub og_title: Option<String>,
    pub og_description: Option<String>,
    pub robots_noindex: i32,
    pub focus_keyword: Option<String>,
    /// Plantilla del episodio (cascada #116): `None` = automático
    /// (`series.episode_template` → default por tipo de serie).
    pub template: Option<String>,
    /// Imagen destacada legacy (`/wp-content/uploads/...`), fijada por el
    /// import WXR o el backfill desde la BD de WordPress. `None` → sin figura.
    pub featured_image_url: Option<String>,
}
