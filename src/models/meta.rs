//! Model helpers: AudioMeta, VideoMeta, SoftwareMeta, TocEntry, EpisodeMeta.
//! Re-exports y serde helpers para los nuevos modelos.

use serde::{Deserialize, Serialize};

/// Metadatos de audio de episodio.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioMeta {
    pub url: String,
    pub duration: Option<i32>,      // Segundos
    pub guid: Option<String>,
    pub size_bytes: Option<i64>,
    pub mime: Option<String>,
}

/// Metadatos de video de episodio.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMeta {
    pub url: String,
    pub platform: VideoPlatform,
    pub embed_id: Option<String>,
    pub duration: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VideoPlatform {
    #[default]
    Youtube,
    PeerTube,
    Direct,
}

/// Metadatos de software de episodio.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SoftwareMeta {
    pub repo_url: Option<String>,
    pub license: Option<String>,
    pub category: Option<String>,
    pub stars: Option<i32>,
    pub language: Option<String>,
}

/// Entrada de TOC.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TocEntry {
    pub level: i32,
    pub title: String,
    pub id: String,
}

/// Metadatos completos de episodio.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EpisodeMeta {
    pub audio: Option<AudioMeta>,
    pub video: Option<VideoMeta>,
    pub software: Option<SoftwareMeta>,
    pub gist_id: Option<String>,
    pub toc: Vec<TocEntry>,
    pub custom: serde_json::Value,
}


