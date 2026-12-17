//! Skribo - CMS monousuario, binario único en Rust, despliegue inmutable.

mod api;
mod config;
mod content;
mod css;
mod db;
mod error;
mod events;
#[allow(dead_code)]
mod import;
mod integrations;
mod json_ld;
mod markdown;
mod mcp;
mod media;
mod migrate;
mod models;
mod notifications;
mod public;
mod web;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::{fmt, EnvFilter};

use crate::config::settings::SettingsStore;
use crate::config::AppConfig;
use crate::db::Database;
use crate::web::create_router;

#[derive(Parser, Debug)]
#[command(
    name = "skribo",
    version,
    about = "CMS monousuario, binario único, despliegue inmutable"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Inicia el servidor HTTP
    Serve,
    /// Reindexa contenido Markdown
    Reindex,
    /// Backup de la base de datos
    Backup {
        #[arg(short, long)]
        output: String,
    },
    /// Migraciones de base de datos
    Migrate {
        #[command(subcommand)]
        action: MigrateAction,
    },
    /// Verifica la configuración
    Check,
    /// Resetea la autenticación (reactiva Setup Wizard)
    ResetAuth,
    /// MCP stdio transport
    McpStdio,
    /// Sincroniza comentarios con Mastodon
    SyncMastodon,
    /// Importa contenido desde fuentes externas
    Import {
        #[command(subcommand)]
        source: ImportSource,
    },
}

#[derive(Subcommand, Debug)]
enum ImportSource {
    /// Importa un export WXR de WordPress
    Wordpress {
        /// Fichero WXR o directorio con exports (.wxr/.xml)
        #[arg(long)]
        input: PathBuf,
        /// Directorio de uploads de WordPress para resolver adjuntos
        #[arg(long)]
        media_dir: Option<PathBuf>,
        /// JSON de mapeo de tipos custom `{ "portfolio": "page" }`
        #[arg(long)]
        map: Option<PathBuf>,
        /// Analiza y reporta sin escribir en la base de datos
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug)]
enum MigrateAction {
    /// Aplica migraciones pendientes
    Up,
    /// Revierte la última migración
    Down,
    /// Estado de migraciones
    Status,
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let cli = Cli::parse();

    // MCP stdio habla JSON-RPC por stdout: los diagnósticos deben ir a stderr.
    let is_mcp_stdio = matches!(cli.command, Commands::McpStdio);
    let subscriber = fmt().with_env_filter(EnvFilter::from_default_env());
    if is_mcp_stdio {
        subscriber.with_writer(std::io::stderr).init();
    } else {
        subscriber.init();
    }

    // El transporte stdio es un servidor distinto (sin puerto TCP): se despacha
    // antes de construir el resto de comandos, como en el binario de referencia.
    if is_mcp_stdio {
        return run_mcp_stdio().await;
    }

    let config = match AppConfig::load() {
        Ok(config) => config,
        Err(error) => {
            tracing::error!("failed to load config: {error:#}");
            return std::process::ExitCode::FAILURE;
        }
    };

    match run_other(cli.command, config).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("skribo failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "mcp")]
async fn run_mcp_stdio() -> std::process::ExitCode {
    let config = match AppConfig::load() {
        Ok(config) => config,
        Err(error) => {
            tracing::error!("failed to load config for MCP stdio: {error:#}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let state = match build_app_state(config).await {
        Ok(state) => state,
        Err(error) => {
            tracing::error!("failed to build state for MCP stdio: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    match crate::mcp::serve_stdio(state).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(kind = error.kind(), "MCP stdio server failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "mcp"))]
async fn run_mcp_stdio() -> std::process::ExitCode {
    eprintln!("error: MCP stdio no esta compilado en este binario (build sin --features mcp)");
    std::process::ExitCode::FAILURE
}

/// Construye el estado compartido para el transporte stdio (misma ruta que `serve`).
#[cfg(feature = "mcp")]
async fn build_app_state(config: AppConfig) -> Result<std::sync::Arc<crate::web::AppState>> {
    let db = Database::new(&config.database_path).await?;
    db.migrate().await?;
    let settings = SettingsStore::new(&db).await?;
    Ok(crate::web::AppState::new(db, config, settings).await?)
}

async fn run_other(command: Commands, config: AppConfig) -> Result<()> {
    match command {
        Commands::Serve => {
            let db = Database::new(&config.database_path).await?;
            db.migrate().await?;
            let settings = SettingsStore::new(&db).await?;
            let listener =
                tokio::net::TcpListener::bind((config.host.as_str(), config.port)).await?;
            let router = create_router(db, config, settings).await?;
            tracing::info!("Servidor escuchando en http://{}", listener.local_addr()?);
            axum::serve(
                listener,
                router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
            )
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        }
        Commands::Reindex => {
            let db = Database::new(&config.database_path).await?;
            db.migrate().await?;
            let count = content::db::reindex_all_posts(&db.write_pool).await?;
            tracing::info!("Reindex completado: {} posts recompilados", count);
            println!("Reindex completado: {} posts recompilados", count);
        }
        Commands::Backup { output } => {
            tracing::info!("Backup no implementado aún: {}", output);
        }
        Commands::Migrate { action } => {
            let db = Database::new(&config.database_path).await?;
            match action {
                MigrateAction::Up => db.migrate().await?,
                MigrateAction::Down => tracing::info!("Migrate down no implementado"),
                MigrateAction::Status => tracing::info!("Migrate status no implementado"),
            }
        }
        Commands::Check => {
            tracing::info!("Config check OK: {:?}", config);
        }
        Commands::ResetAuth => {
            let db = Database::new(&config.database_path).await?;
            db.migrate().await?;
            let settings = SettingsStore::new(&db).await?;
            settings
                .delete_keys(&["auth.setup_completed", "auth.session_secret"])
                .await?;
            tracing::info!("Autenticación reseteada: setup_completed y session_secret eliminados");
        }
        Commands::McpStdio => {
            // Tratado en `main` antes de despachar (devuelve `ExitCode` propio).
        }
        Commands::SyncMastodon => {
            tracing::info!("Sync Mastodon no implementado aún");
        }
        Commands::Import { source } => match source {
            ImportSource::Wordpress {
                input,
                media_dir,
                map,
                dry_run,
            } => {
                let db = Database::new(&config.database_path).await?;
                db.migrate().await?;
                let options = import::ImportOptions {
                    input,
                    media_dir,
                    map,
                    dry_run,
                };
                let report = import::run::run_import(&db, &options, &config.media_dir).await?;
                print!("{}", import::run::format_report(&report));
            }
        },
    }

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("fallo al instalar handler Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("fallo al instalar handler SIGTERM")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Señal de terminación recibida, apagando...");
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn import_wordpress_parsea_argumentos() {
        let cli = Cli::try_parse_from([
            "skribo",
            "import",
            "wordpress",
            "--input",
            "export.xml",
            "--media-dir",
            "uploads",
            "--dry-run",
        ])
        .expect("los argumentos deben parsear");
        assert!(matches!(cli.command, Commands::Import { .. }));
    }

    #[test]
    fn import_wordpress_sin_input_falla() {
        assert!(Cli::try_parse_from(["skribo", "import", "wordpress"]).is_err());
    }
}
