use thiserror::Error;

#[derive(Error, Debug)]
#[allow(dead_code)]
pub enum SkriboError {
    #[error("Config error: {0}")]
    Config(String),
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Template error: {0}")]
    Template(String),
    #[error("Markdown error: {0}")]
    Markdown(String),
    #[error("Auth error: {0}")]
    Auth(String),
    #[error("Integration error: {0}")]
    Integration(String),
    #[error("MCP error: {0}")]
    Mcp(String),
}
