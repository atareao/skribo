//! Skribo - CMS monousuario, binario único en Rust, despliegue inmutable.

mod api;
mod config;
mod content;
mod db;
mod error;
mod integrations;
mod markdown;
mod mcp;
mod migrate;
mod notifications;
mod public;
mod web;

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
async fn main() -> Result<()> {
    // Inicializa logging
    fmt().with_env_filter(EnvFilter::from_default_env()).init();

    let cli = Cli::parse();
    let config = AppConfig::load()?;

    match cli.command {
        Commands::Serve => {
            let db = Database::new(&config.database_path).await?;
            db.migrate().await?;
            let settings = SettingsStore::new(&db).await?;
            let listener =
                tokio::net::TcpListener::bind((config.host.as_str(), config.port)).await?;
            let router = create_router(db, config, settings).await?;
            tracing::info!("Servidor escuchando en http://{}", listener.local_addr()?);
            axum::serve(listener, router)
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
            tracing::info!("MCP stdio no implementado aún");
        }
        Commands::SyncMastodon => {
            tracing::info!("Sync Mastodon no implementado aún");
        }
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
