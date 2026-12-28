//! Series model: series → podcasts/show/blog containers.
//! Definido por el OpenSpec `series-episodes-refactor` / specs/database.md.

use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Tipo de serie/blog/podcast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeriesType {
    #[default]
    Post,
    Podcast,
    Show,
}

impl ::std::fmt::Display for SeriesType {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            SeriesType::Post => write!(f, "post"),
            SeriesType::Podcast => write!(f, "podcast"),
            SeriesType::Show => write!(f, "show"),
        }
    }
}

impl FromStr for SeriesType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.to_lowercase().as_str() {
            "post" => SeriesType::Post,
            "podcast" => SeriesType::Podcast,
            "show" => SeriesType::Show,
            _ => SeriesType::Post,
        })
    }
}

/// Estado de la serie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeriesStatus {
    #[default]
    Draft,
    Published,
    Archived,
}

impl ::std::fmt::Display for SeriesStatus {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            SeriesStatus::Draft => write!(f, "draft"),
            SeriesStatus::Published => write!(f, "published"),
            SeriesStatus::Archived => write!(f, "archived"),
        }
    }
}

impl FromStr for SeriesStatus {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.to_lowercase().as_str() {
            "draft" => SeriesStatus::Draft,
            "published" => SeriesStatus::Published,
            "archived" => SeriesStatus::Archived,
            _ => SeriesStatus::Draft,
        })
    }
}

/// Serie completa (fila `series`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Series {
    pub id: i64,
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
    pub sort_order: i32,
    pub status: SeriesStatus,
    pub created_at: String,
    pub updated_at: String,
    pub canonical_url: Option<String>,
    pub og_title: Option<String>,
    pub og_description: Option<String>,
    pub robots_noindex: i32,
    pub focus_keyword: Option<String>,
    /// Plantilla de la landing de la serie (default `'series.html'`).
    pub template: String,
    /// Plantilla por defecto de los episodios de la serie; `None` = automático.
    pub episode_template: Option<String>,
    /// Número de episodios de la serie. Solo se rellena en el listado de
    /// admin (`GET /api/admin/series`); `None` en el resto de consultas y no
    /// se serializa cuando es `None`.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub episodes_count: Option<i64>,
    /// Fecha del último episodio: `MAX(COALESCE(published_at, created_at))`.
    /// Solo se rellena en el listado de admin; `None` si la serie no tiene
    /// episodios o la consulta no lo proyecta.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub last_episode_at: Option<String>,
}
