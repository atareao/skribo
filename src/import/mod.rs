//! Importador de contenido desde WordPress (WXR).
//!
//! Este módulo parsea un export WXR y produce una representación interna neutra
//! (`WxrItem`) que capas posteriores persistirán en BD.

pub mod content;
pub mod media;
pub mod persist;
pub mod run;
pub mod wxr;

use std::path::PathBuf;

use thiserror::Error;

/// Opciones del importador WordPress.
#[derive(Debug, Clone)]
pub struct ImportOptions {
    /// Ruta al fichero WXR o directorio de entrada.
    pub input: PathBuf,
    /// Directorio de medios (`uploads/`) para resolver adjuntos.
    pub media_dir: Option<PathBuf>,
    /// Ruta a un JSON de mapeo de tipos custom (`{ "portfolio": "page" }`).
    pub map: Option<PathBuf>,
    /// Si es `true`, analiza y reporta sin escribir en BD.
    pub dry_run: bool,
}

/// Errores del importador.
#[derive(Debug, Error)]
pub enum ImportError {
    /// No se pudo leer el fichero de entrada.
    #[error("no se pudo leer la entrada {path}: {source}")]
    ReadInput {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// El XML del WXR es inválido o no se pudo parsear.
    #[error("error parseando WXR: {0}")]
    Xml(#[from] quick_xml::Error),

    /// El JSON de mapeo de tipos es inválido.
    #[error("mapa de tipos inválido en {path}: {source}")]
    InvalidMap {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    /// Un valor numérico/estructural esperado no estaba presente.
    #[error("WXR malformado: {0}")]
    Malformed(String),

    /// La conversión HTML→Markdown del contenido falló.
    #[error("error convirtiendo contenido HTML a Markdown: {0}")]
    Conversion(String),
}

/// Término (categoría/etiqueta) asociado a un ítem WXR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrTerm {
    /// Taxonomía de origen (`category`, `post_tag`, ...).
    pub taxonomy: String,
    /// Slug del término.
    pub slug: String,
    /// Nombre legible del término.
    pub name: String,
}

/// Representación interna neutra de un `<item>` del WXR.
///
/// Los campos reflejan el valor crudo de WordPress; el mapeo a tipos de skribo
/// se realiza aparte (ver [`wxr::map_post_type`] y [`wxr::map_status`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrItem {
    /// `wp:post_id` original.
    pub post_id: String,
    /// `wp:post_type` crudo (`post`, `page`, `attachment`, custom...).
    pub post_type: String,
    /// Título.
    pub title: String,
    /// Slug (`wp:post_name`).
    pub slug: String,
    /// Contenido HTML crudo (`content:encoded`), sin convertir aún.
    pub content_html_raw: String,
    /// Estado crudo de WordPress (`publish`, `draft`, `trash`, ...).
    pub status: String,
    /// Fecha de publicación (`wp:post_date`), texto crudo.
    pub post_date: String,
    /// Permalink (`link`).
    pub link: String,
    /// Términos asociados (categorías/etiquetas).
    pub terms: Vec<WxrTerm>,
    /// `_thumbnail_id` del postmeta, si existe.
    pub thumbnail_id: Option<String>,
    /// URL del adjunto (`wp:attachment_url`), para ítems `attachment`.
    pub attachment_url: Option<String>,
}
