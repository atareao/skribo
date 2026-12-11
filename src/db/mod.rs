//! Capa de persistencia SQLite: WAL, pools read/write, migraciones embebidas.

use sqlx::{sqlite::SqlitePoolOptions, Pool, Sqlite};
use std::path::Path;

pub type ReadPool = Pool<Sqlite>;
pub type WritePool = Pool<Sqlite>;

#[derive(Clone)]
pub struct Database {
    pub read_pool: ReadPool,
    pub write_pool: WritePool,
}

impl Database {
    /// Crea una nueva conexión a la base de datos con pools separados
    /// read_pool: read-only, 16 conexiones
    /// write_pool: lectura/escritura, 1 conexión (serializado)
    pub async fn new(db_path: &Path) -> anyhow::Result<Self> {
        // Asegura que el directorio existe
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Pool de escritura (máx 1 conexión para serializar escrituras)
        let write_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(db_path)
                    .create_if_missing(true)
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                    .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
                    .busy_timeout(std::time::Duration::from_millis(5000))
                    .foreign_keys(true)
                    .pragma("temp_store", "MEMORY"),
            )
            .await?;

        // Pool de lectura (read-only, 16 conexiones)
        let read_pool = SqlitePoolOptions::new()
            .max_connections(16)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(db_path)
                    .create_if_missing(false)
                    .read_only(true)
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                    .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
                    .busy_timeout(std::time::Duration::from_millis(5000))
                    .foreign_keys(true)
                    .pragma("temp_store", "MEMORY"),
            )
            .await?;

        Ok(Self {
            read_pool,
            write_pool,
        })
    }

    /// Aplica migraciones embebidas de forma idempotente
    pub async fn migrate(&self) -> anyhow::Result<()> {
        sqlx::migrate!("./migrations").run(&self.write_pool).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_database_creation_wal_mode() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        let db = Database::new(&db_path).await.unwrap();

        // Verifica WAL mode
        let row: (String,) = sqlx::query_as("PRAGMA journal_mode")
            .fetch_one(&db.write_pool)
            .await
            .unwrap();
        assert_eq!(row.0, "wal");

        // Verifica foreign_keys = ON
        let row: (i64,) = sqlx::query_as("PRAGMA foreign_keys")
            .fetch_one(&db.write_pool)
            .await
            .unwrap();
        assert_eq!(row.0, 1);
    }

    #[tokio::test]
    async fn test_read_pool_is_readonly() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        let db = Database::new(&db_path).await.unwrap();

        // Intenta escribir en el pool de lectura -> debe fallar
        let result = sqlx::query("CREATE TABLE IF NOT EXISTS test (id INTEGER)")
            .execute(&db.read_pool)
            .await;
        assert!(
            result.is_err(),
            "El pool de lectura debe rechazar escrituras"
        );
    }

    #[tokio::test]
    async fn test_write_pool_allows_writes() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        let db = Database::new(&db_path).await.unwrap();

        // Escribe en el pool de escritura -> debe funcionar
        let result = sqlx::query("CREATE TABLE IF NOT EXISTS test (id INTEGER)")
            .execute(&db.write_pool)
            .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_migrate_creates_tables() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();

        // Verifica que las tablas del esquema existen
        let tables: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '_sqlx_%'"
        )
        .fetch_all(&db.read_pool)
        .await
        .unwrap();

        let table_names: Vec<String> = tables.into_iter().map(|t| t.0).collect();
        let expected_tables = vec![
            "settings",
            "posts",
            "podcast_episodes",
            "software_profiles",
            "terms",
            "post_terms",
            "comments",
            "contact_messages",
            "opengist_cache",
            "redirects",
            "media_files",
        ];

        for expected in expected_tables {
            assert!(
                table_names.contains(&expected.to_string()),
                "Falta tabla: {}",
                expected
            );
        }
    }

    #[tokio::test]
    async fn test_migrate_idempotent() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap(); // Primera vez
        db.migrate().await.unwrap(); // Segunda vez - no debe fallar
    }
}
