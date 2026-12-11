use clap::Parser;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

mod api;
mod config;
mod db;
mod error;
mod integrations;
mod markdown;
mod mcp;
mod migrate;
mod notifications;
mod web;

use crate::config::BootstrapConfig;
use crate::error::SkriboError;

#[derive(Parser, Debug)]
#[command(
    name = "skribo",
    version,
    about = "CMS monousuario, binario único Rust"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Parser, Debug)]
enum Command {
    /// Arranca el servidor web público, panel /admin, endpoint MCP /mcp y workers
    Serve(BootstrapConfig),
    /// Ejecuta servidor MCP en modo stdio para agentes locales
    McpStdio,
    /// Importación completa desde MariaDB/MySQL de WordPress
    Migrate {
        #[arg(long)]
        mysql_url: String,
        #[arg(long)]
        uploads_dir: String,
        #[arg(long)]
        tutorial_cpt: String,
        #[arg(long)]
        chapter_cpt: String,
        #[arg(long)]
        podcast_cpt: String,
        #[arg(long)]
        application_cpt: String,
        #[arg(long)]
        software_cpt: String,
        #[arg(long)]
        convert_to_markdown: bool,
    },
    /// Sincroniza hilos de Mastodon manualmente
    SyncMastodon,
    /// Reconstruye índice FTS5, TOCs, caché OpenGist y HTML precompilado
    Reindex,
    /// Copia de seguridad consistente en caliente (VACUUM INTO)
    Backup {
        #[arg(long)]
        output: String,
    },
    /// Auditoría post-migración de URLs, metadatos SEO e imágenes
    Check,
    /// Rescate local de acceso (reactiva el Setup Wizard de Pocket ID en /admin/setup)
    ResetAuth,
}

#[tokio::main]
async fn main() -> Result<(), SkriboError> {
    let cli = Cli::parse();

    match cli.command {
        Command::Serve(config) => {
            init_logging(&config)?;
            run_serve(config).await
        }
        Command::McpStdio => {
            println!("mcp-stdio: TODO");
            Ok(())
        }
        Command::Migrate { .. } => {
            println!("migrate: TODO");
            Ok(())
        }
        Command::SyncMastodon => {
            println!("sync-mastodon: TODO");
            Ok(())
        }
        Command::Reindex => {
            println!("reindex: TODO");
            Ok(())
        }
        Command::Backup { .. } => {
            println!("backup: TODO");
            Ok(())
        }
        Command::Check => {
            println!("check: TODO");
            Ok(())
        }
        Command::ResetAuth => {
            println!("reset-auth: TODO");
            Ok(())
        }
    }
}

fn init_logging(config: &BootstrapConfig) -> Result<(), SkriboError> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(&config.log_level))
        .map_err(|e| SkriboError::Config(e.to_string()))?;

    let fmt_layer = fmt::layer()
        .with_target(true)
        .with_thread_ids(true)
        .with_thread_names(true);

    if config.log_format == "json" {
        tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer.json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer)
            .init();
    }

    Ok(())
}

async fn run_serve(config: BootstrapConfig) -> Result<(), SkriboError> {
    // Abrir pool de escritura para migraciones
    let write_pool = db::create_write_pool(&config.db_path).await?;
    db::run_migrations(&write_pool).await?;
    tracing::info!("Migraciones aplicadas");

    // Arrancar servidor HTTP
    let addr = config.socket_addr();
    web::serve(addr).await
}
