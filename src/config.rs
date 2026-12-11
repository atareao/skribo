//! Configuración de arranque (solo env vars SKRIBO_*).
//!
//! Módulo `settings`: configuración dinámica en caliente con recarga atómica.

pub mod settings;

use anyhow::Result;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct AppConfig {
    /// Interfaz de escucha (default: 0.0.0.0)
    #[serde(default = "default_host")]
    pub host: String,

    /// Puerto de escucha (default: 8080)
    #[serde(default = "default_port")]
    pub port: u16,

    /// Ruta al fichero SQLite (default: ./skribo.db)
    #[serde(default = "default_db_path")]
    pub database_path: PathBuf,

    /// Directorio de medios (default: ./media)
    #[serde(default = "default_media_dir")]
    pub media_dir: PathBuf,

    /// Nivel de log (default: info)
    #[serde(default = "default_log_level")]
    pub log_level: String,

    /// Formato de log: json | pretty (default: json)
    #[serde(default = "default_log_format")]
    pub log_format: String,

    /// Confía en cabeceras X-Forwarded-* (default: false)
    #[serde(default)]
    pub trust_proxy: bool,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}
fn default_port() -> u16 {
    8080
}
fn default_db_path() -> PathBuf {
    "./skribo.db".into()
}
fn default_media_dir() -> PathBuf {
    "./media".into()
}
fn default_log_level() -> String {
    "info".to_string()
}
fn default_log_format() -> String {
    "json".to_string()
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        // Carga desde env vars SKRIBO_*
        let config = Self {
            host: std::env::var("SKRIBO_HOST").unwrap_or_else(|_| default_host()),
            port: std::env::var("SKRIBO_PORT")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(default_port),
            database_path: std::env::var("SKRIBO_DB_PATH")
                .map(PathBuf::from)
                .unwrap_or_else(|_| default_db_path()),
            media_dir: std::env::var("SKRIBO_MEDIA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| default_media_dir()),
            log_level: std::env::var("SKRIBO_LOG_LEVEL").unwrap_or_else(|_| default_log_level()),
            log_format: std::env::var("SKRIBO_LOG_FORMAT").unwrap_or_else(|_| default_log_format()),
            trust_proxy: std::env::var("SKRIBO_TRUST_PROXY")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(false),
        };

        // Asegura directorio de medios
        std::fs::create_dir_all(&config.media_dir)?;

        Ok(config)
    }
}
