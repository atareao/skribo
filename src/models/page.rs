//! Page model: pages → 1:1 from legacy `posts` WHERE post_type='page'.
//! Definido por el OpenSpec `series-episodes-refactor` / specs/database.md.

use chrono::DateTime;
use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Página completa (fila `pages`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub content_md: String,
    pub content_html: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub seo_json_ld: Option<String>,
    pub status: PageStatus,
    pub template: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub canonical_url: Option<String>,
    pub og_title: Option<String>,
    pub og_description: Option<String>,
    pub robots_noindex: i32,
    pub focus_keyword: Option<String>,
}

/// Estado de página (mismo enum que series por simplicidad en esta Fase 1;
/// luego T1.13 creará PageStatus propio si el spec así lo exige).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageStatus {
    Draft,
    Published,
    Archived,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            id: 0,
            slug: String::new(),
            title: String::new(),
            content_md: String::new(),
            content_html: String::new(),
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            status: PageStatus::Draft,
            template: String::from("page.html"),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            canonical_url: None,
            og_title: None,
            og_description: None,
            robots_noindex: 0,
            focus_keyword: None,
        }
    }
}
