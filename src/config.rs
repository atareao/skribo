use clap::Parser;
use std::path::PathBuf;

#[derive(Debug, Clone, Parser)]
#[command(
    name = "skribo",
    version,
    about = "CMS monousuario, binario único Rust"
)]
pub struct BootstrapConfig {
    #[arg(long, env = "SKRIBO_HOST", default_value = "0.0.0.0")]
    pub host: String,

    #[arg(long, env = "SKRIBO_PORT", default_value = "8080")]
    pub port: u16,

    #[arg(long, env = "SKRIBO_DB_PATH", default_value = "/data/skribo.db")]
    pub db_path: PathBuf,

    #[arg(long, env = "SKRIBO_MEDIA_DIR", default_value = "/data/media")]
    pub media_dir: PathBuf,

    #[arg(long, env = "SKRIBO_LOG_LEVEL", default_value = "info")]
    pub log_level: String,

    #[arg(long, env = "SKRIBO_LOG_FORMAT", default_value = "text")]
    pub log_format: String,

    #[arg(long, env = "SKRIBO_TRUST_PROXY", default_value = "true")]
    pub trust_proxy: bool,
}

impl BootstrapConfig {
    pub fn socket_addr(&self) -> std::net::SocketAddr {
        format!("{}:{}", self.host, self.port)
            .parse()
            .expect("Invalid host/port")
    }
}
