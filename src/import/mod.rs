//! Importador de contenido desde WordPress (WXR).
//!
//! Este módulo parsea un export WXR y produce una representación interna neutra
//! (`WxrItem`) que capas posteriores persistirán en BD.

pub mod content;
pub mod media;
pub mod persist;
pub mod run;
pub mod wxr;

use std::collections::HashMap;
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
/// se realiza aparte. En Modelo B los posts se mapean a series/episodios/pages,
/// no a la tabla `posts`.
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
    /// `wp:post_parent` del ítem, para tutorials y sus capítulos.
    pub parent_id: Option<String>,
    /// `wp:menu_order`, para ordenar capítulos y episodios de un tutorial.
    pub menu_order: Option<String>,
    /// WordPress postmeta cruda (`wp:postmeta`), preserva claves repetidas si
    /// el mapeo posterior lo necesita.
    pub postmeta: Vec<WxrMeta>,
    /// Términos asociados (categorías/etiquetas).
    pub terms: Vec<WxrTerm>,
    /// `_thumbnail_id` del postmeta, si existe.
    pub thumbnail_id: Option<String>,
    /// URL del adjunto (`wp:attachment_url`), para ítems `attachment`.
    pub attachment_url: Option<String>,
}

/// Meta key/value crudo de un `wp:postmeta` del WXR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WxrMeta {
    pub key: String,
    pub value: String,
}

impl WxrItem {
    pub fn meta(&self, key: &str) -> Option<String> {
        self.postmeta
            .iter()
            .filter(|meta| meta.key == key)
            .map(|meta| meta.value.clone())
            .reduce(|_, last| last)
    }
}

/// Objetivo de persistencia tras mapear un ítem WXR al Modelo B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportTarget {
    /// El ítem se escribe en `pages`.
    Page,
    /// El ítem se escribe en `media_files`.
    Media,
    /// El ítem se omite (trash/auto-draft/inherit o similar).
    Skip { reason: String },
    /// El ítem pertenece a una serie y se escribe en `episodes`.
    Episode {
        series_slug: String,
        series_type: crate::models::SeriesType,
        series_title: Option<String>,
    },
}

/// Mapea el ítem WXR al destino Modelo B (serie/página/media/somitido).
pub fn map_wxr_item_for_model_b(
    item: &WxrItem,
    custom_map: &HashMap<String, String>,
) -> ImportTarget {
    // El mapa custom puede reascribir el post_type (p. ej. {"portfolio":"page"}).
    let effective_type = custom_map
        .get(&item.post_type)
        .map(|v| v.trim().to_lowercase())
        .unwrap_or_else(|| item.post_type.trim().to_lowercase());

    // Attachment → media (antes del skip por status, los adjuntos llevan el
    // status `inherit` y deben mapear a media regardless).
    if effective_type == "attachment" {
        return ImportTarget::Media;
    }

    // Estados que se omiten (tras del mapeo attachment/page).
    let status_lower = item.status.trim().to_lowercase();
    if status_lower == "trash" || status_lower == "auto-draft" || status_lower == "inherit" {
        return ImportTarget::Skip {
            reason: format!("estado {status_lower} no se importa"),
        };
    }

    // Page → pages.
    if effective_type == "page" {
        return ImportTarget::Page;
    }

    // El resto → episode de una serie.
    let post_type_for_map = if effective_type != item.post_type.trim().to_lowercase() {
        effective_type.clone()
    } else {
        item.post_type.clone()
    };

    // Usamos una íitem temporal con el effective post_type para resolver
    // la serie (el mapa custom puede cambiar el tipo).
    let effective_item = WxrItem {
        post_id: item.post_id.clone(),
        post_type: post_type_for_map.clone(),
        title: item.title.clone(),
        slug: item.slug.clone(),
        content_html_raw: item.content_html_raw.clone(),
        status: item.status.clone(),
        post_date: item.post_date.clone(),
        link: item.link.clone(),
        parent_id: item.parent_id.clone(),
        menu_order: item.menu_order.clone(),
        postmeta: item.postmeta.clone(),
        terms: item.terms.clone(),
        thumbnail_id: item.thumbnail_id.clone(),
        attachment_url: item.attachment_url.clone(),
    };

    if let Some((slug, series_type, title)) = wxr::series_for_item(&effective_item) {
        ImportTarget::Episode {
            series_slug: slug,
            series_type,
            series_title: if title.is_empty() { None } else { Some(title) },
        }
    } else {
        // Chapter sin contexto: lo mapeamos a Episode de la serie show
        // (el slug de la serie lo resuelve por parent_id en la capa de
        // persistencia).
        ImportTarget::Episode {
            series_slug: String::new(), // Se resuelve en persistencia.
            series_type: crate::models::SeriesType::Show,
            series_title: None,
        }
    }
}

/// Convierte el estado crudo de WordPress al estado de episodio o página.
///
/// Devuelve `Err` para los estados que se omiten (trash/auto-draft/inherit).
pub fn map_wxr_status_to_model_b(status: &str) -> Result<crate::models::EpisodeStatus, String> {
    use crate::import::wxr::{map_status, mapped_status_to_episode_status, MappedStatus};
    match map_status(status) {
        MappedStatus::Skip => Err(format!("el estado {status} no se importa")),
        other => mapped_status_to_episode_status(other)
            .map(Ok)
            .unwrap_or_else(|| Err(format!("estado {status} sin mapeable"))),
    }
}
