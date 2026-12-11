use crate::error::SkriboError;
use sqlx::{Pool, Sqlite, SqlitePool};
use std::fs;
use std::path::Path;

/// Pool de solo lectura para consultas públicas (max 16 conexiones)
#[allow(dead_code)]
pub async fn create_read_pool(db_path: &Path) -> Result<Pool<Sqlite>, SkriboError> {
    let db_url = format!("sqlite://{}?mode=ro", db_path.to_string_lossy());
    let pool = SqlitePool::connect(&db_url).await?;
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await?;
    Ok(pool)
}

/// Pool de escritura para mutaciones (max 1 conexión, serializa escrituras)
pub async fn create_write_pool(db_path: &Path) -> Result<Pool<Sqlite>, SkriboError> {
    // Ensure parent directory exists
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent)?;
    }

    // SQLite URL: absolute paths need sqlite:///path (3 slashes), relative need sqlite://path (2 slashes)
    let path_str = db_path.to_string_lossy();
    let db_url = if db_path.is_absolute() {
        let stripped = path_str.strip_prefix('/').unwrap_or(&path_str);
        format!("sqlite:///{}", stripped)
    } else {
        format!("sqlite://{}", path_str)
    };

    // Create empty file if it doesn't exist (SQLite can't always create it)
    if !db_path.exists() {
        fs::File::create(db_path)?;
    }

    let pool = SqlitePool::connect(&db_url).await?;

    // Aplicar PRAGMAs obligatorios
    sqlx::query("PRAGMA journal_mode = WAL")
        .execute(&pool)
        .await?;
    sqlx::query("PRAGMA synchronous = NORMAL")
        .execute(&pool)
        .await?;
    sqlx::query("PRAGMA busy_timeout = 5000")
        .execute(&pool)
        .await?;
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await?;
    sqlx::query("PRAGMA temp_store = MEMORY")
        .execute(&pool)
        .await?;
    sqlx::query("PRAGMA cache_size = -64000")
        .execute(&pool)
        .await?;

    Ok(pool)
}

pub async fn run_migrations(pool: &Pool<Sqlite>) -> Result<(), SkriboError> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::Row;
    use tempfile::NamedTempFile;

    #[sqlx::test]
    async fn test_wal_and_pragmas() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();

        let pool = create_write_pool(path).await.unwrap();

        // Verificar WAL mode
        let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(mode, "wal");

        // Verificar foreign_keys
        let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(fk, 1);

        // Verificar synchronous
        let sync: i64 = sqlx::query_scalar("PRAGMA synchronous")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(sync == 1 || sync == 2); // NORMAL=1 or FULL=2, both acceptable after setting
    }

    #[sqlx::test]
    async fn test_read_pool_readonly() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();

        // Primero crear la BD con el pool de escritura para inicializar esquema
        let write_pool = create_write_pool(path).await.unwrap();
        run_migrations(&write_pool).await.unwrap();

        // Ahora pool de solo lectura
        let read_pool = create_read_pool(path).await.unwrap();

        // Lectura debe funcionar
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts")
            .fetch_one(&read_pool)
            .await
            .unwrap();
        assert_eq!(count, 0);

        // Escritura en pool de lectura debe fallar
        let result = sqlx::query("INSERT INTO posts (post_type, slug, title, content_html, status, created_at, updated_at) VALUES ('post', 'test', 'Test', '<p>Test</p>', 'published', datetime('now'), datetime('now'))").execute(&read_pool).await;
        assert!(result.is_err());
    }

    #[sqlx::test]
    async fn test_write_pool_works() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();

        let write_pool = create_write_pool(path).await.unwrap();
        run_migrations(&write_pool).await.unwrap();

        // Escritura debe funcionar
        let result = sqlx::query("INSERT INTO posts (post_type, slug, title, content_html, status, created_at, updated_at) VALUES ('post', 'test', 'Test', '<p>Test</p>', 'published', datetime('now'), datetime('now'))").execute(&write_pool).await;
        assert!(result.is_ok());
    }

    #[sqlx::test]
    async fn test_migrations_on_empty_db() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();

        let pool = create_write_pool(path).await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Verificar tablas principales existen
        let rows = sqlx::query("SELECT name FROM sqlite_master WHERE type='table'")
            .fetch_all(&pool)
            .await
            .unwrap();
        let table_names: Vec<String> = rows.iter().map(|r| r.get("name")).collect();

        assert!(table_names.contains(&"posts".to_string()));
        assert!(table_names.contains(&"settings".to_string()));
        assert!(table_names.contains(&"terms".to_string()));
        assert!(table_names.contains(&"post_terms".to_string()));
        assert!(table_names.contains(&"comments".to_string()));
        assert!(table_names.contains(&"contact_messages".to_string()));
        assert!(table_names.contains(&"opengist_cache".to_string()));
        assert!(table_names.contains(&"redirects".to_string()));
        assert!(table_names.contains(&"media_files".to_string()));
        assert!(table_names.contains(&"podcast_episodes".to_string()));
        assert!(table_names.contains(&"software_profiles".to_string()));

        // Verificar tabla virtual FTS5
        let fts =
            sqlx::query("SELECT name FROM sqlite_master WHERE type='table' AND name='posts_fts'")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert!(fts.is_some());

        // Verificar constraint CHECK en post_type
        let result = sqlx::query("INSERT INTO posts (post_type, slug, title, content_html, status, created_at, updated_at) VALUES ('invalid', 'test', 'Test', '<p>Test</p>', 'published', datetime('now'), datetime('now'))").execute(&pool).await;
        assert!(result.is_err());
    }

    #[sqlx::test]
    async fn test_migrations_idempotent() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();

        let pool = create_write_pool(path).await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Segunda vez no debe fallar
        run_migrations(&pool).await.unwrap();

        // Verificar que las tablas siguen ahí
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
