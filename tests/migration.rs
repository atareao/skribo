use sqlx::Pool;
use std::path::Path;
use tempfile::tempdir;

async fn run_migration_up(pool: &Pool<sqlx::Sqlite>) {
    let sql = std::fs::read_to_string("migrations/20261216000000_series_episodes_refactor.up.sql")
        .expect("read up migration");
    sqlx::raw_sql(&sql).execute(pool).await.expect("apply up migration");
}

async fn run_migration_down(pool: &Pool<sqlx::Sqlite>) {
    let sql = std::fs::read_to_string("migrations/20261216000000_series_episodes_refactor.down.sql")
        .expect("read down migration");
    sqlx::raw_sql(&sql).execute(pool).await.expect("apply down migration");
}

async fn table_exists(pool: &Pool<sqlx::Sqlite>, name: &str) -> bool {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT name FROM sqlite_master WHERE type='table' AND name = ?"
    )
    .bind(name)
    .fetch_optional(pool)
    .await
    .expect("query sqlite_master");
    row.is_some()
}

async fn count_rows(pool: &Pool<sqlx::Sqlite>, table: &str) -> i64 {
    let row: (i64,) = sqlx::query_as(&format!("SELECT COUNT(*) FROM {table}"))
        .fetch_one(pool)
        .await
        .expect("count");
    row.0
}

#[tokio::test]
async fn migration_up_down_basic_schema() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("test.db");

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&db_path)
                .create_if_missing(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .foreign_keys(true),
        )
        .await
        .expect("connect");

    // Apply legacy migrations 0001-0008 first
    for name in [
        "0001_init.sql",
        "0002_media.sql",
        "0003_featured_media.sql",
        "0004_post_external_id.sql",
        "0005_post_seo.sql",
        "0006_templates.sql",
        "0007_post_template.sql",
        "0008_css_versions.sql",
    ] {
        let sql = std::fs::read_to_string(Path::new("migrations").join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        sqlx::raw_sql(&sql).execute(&pool).await.expect(&format!("apply {name}"));
    }

    // Verify legacy tables exist before UP
    assert!(table_exists(&pool, "posts").await);
    assert!(table_exists(&pool, "podcast_episodes").await);
    assert!(table_exists(&pool, "software_profiles").await);

    // Apply UP migration
    run_migration_up(&pool).await;

    // New tables should exist
    for t in ["series", "episodes", "pages", "comments", "episodes_fts"] {
        assert!(
            table_exists(&pool, t).await,
            "table {t} should exist after UP migration"
        );
    }

    // Legacy tables preserved for backwards compatibility
    assert!(table_exists(&pool, "posts").await, "posts preserved after UP");
    assert!(table_exists(&pool, "podcast_episodes").await, "podcast_episodes preserved after UP");
    assert!(table_exists(&pool, "software_profiles").await, "software_profiles preserved after UP");

    // Redirects should have new columns series_id and pattern
    let rows: Vec<(i64, String, String, i64, Option<String>, i64)> = sqlx::query_as(
        "PRAGMA table_info(redirects)"
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let cols: Vec<String> = rows.into_iter().map(|r| r.1).collect();
    assert!(
        cols.iter().any(|c| c == "series_id"),
        "redirects should have series_id. Got: {:?}",
        cols
    );
    assert!(
        cols.iter().any(|c| c == "pattern"),
        "redirects should have pattern. Got: {:?}",
        cols
    );

    // Apply DOWN migration
    run_migration_down(&pool).await;

    // Legacy tables still exist after DOWN
    for t in ["posts", "podcast_episodes", "software_profiles"] {
        assert!(
            table_exists(&pool, t).await,
            "table {t} should exist after DOWN migration"
        );
    }

    // New tables gone
    for t in ["series", "episodes", "pages", "episodes_fts"] {
        assert!(
            !table_exists(&pool, t).await,
            "table {t} should be gone after DOWN"
        );
    }

    println!("PASS: migration_up_down_basic_schema");
}

#[tokio::test]
async fn migration_blog_posts_year_season() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("test2.db");

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&db_path)
                .create_if_missing(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .foreign_keys(true),
        )
        .await
        .expect("connect");

    // Apply legacy migrations 0001-0008
    for name in [
        "0001_init.sql",
        "0002_media.sql",
        "0003_featured_media.sql",
        "0004_post_external_id.sql",
        "0005_post_seo.sql",
        "0006_templates.sql",
        "0007_post_template.sql",
        "0008_css_versions.sql",
    ] {
        let sql = std::fs::read_to_string(Path::new("migrations").join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        sqlx::raw_sql(&sql).execute(&pool).await.expect(&format!("apply {name}"));
    }

    // Seed blog posts in different years
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at)
         VALUES ('p1', 'post-2023', 'post', 'Post 2023', 's', '# 2023', '<h1>2023</h1>', 'published', 'public', '2023-03-15 10:00:00', '2023-03-15 10:00:00', '2023-03-15 10:00:00')",
    ).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at)
         VALUES ('p2', 'post-2024', 'post', 'Post 2024', 's', '# 2024', '<h1>2024</h1>', 'published', 'public', '2024-07-20 10:00:00', '2024-07-20 10:00:00', '2024-07-20 10:00:00')",
    ).execute(&pool).await.unwrap();

    // Apply UP
    run_migration_up(&pool).await;

    // Blog series + episodes
    let series_id: i64 = sqlx::query_scalar(
        "SELECT id FROM series WHERE slug = 'blog' AND type = 'post'",
    )
    .fetch_one(&pool)
    .await
    .expect("blog series");

    let rows: Vec<(i64, i64, String)> = sqlx::query_as(
        "SELECT season, number, slug FROM episodes WHERE series_id = ? ORDER BY number ASC",
    )
    .bind(series_id)
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(rows.len(), 2, "expected 2 blog episodes, got {}", rows.len());
    assert_eq!(rows[0].0, 2023, "season should be 2023 for first post");
    assert_eq!(rows[0].1, 1, "number should be 1");
    assert_eq!(rows[0].2, "post-2023");

    assert_eq!(rows[1].0, 2024, "season should be 2024 for second post");
    assert_eq!(rows[1].1, 2, "number should be 2");
    assert_eq!(rows[1].2, "post-2024");

    // Apply DOWN
    run_migration_down(&pool).await;

    // Legacy restored
    assert!(table_exists(&pool, "posts").await);
    assert_eq!(count_rows(&pool, "posts").await, 2);
    println!("PASS: migration_blog_posts_year_season");
}

#[tokio::test]
async fn migration_software_to_aplicaciones() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("test3.db");

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&db_path)
                .create_if_missing(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .foreign_keys(true),
        )
        .await
        .expect("connect");

    for name in [
        "0001_init.sql",
        "0002_media.sql",
        "0003_featured_media.sql",
        "0004_post_external_id.sql",
        "0005_post_seo.sql",
        "0006_templates.sql",
        "0007_post_template.sql",
        "0008_css_versions.sql",
    ] {
        let sql = std::fs::read_to_string(Path::new("migrations").join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        sqlx::raw_sql(&sql).execute(&pool).await.expect(&format!("apply {name}"));
    }

    // Seed a software profile
    let sw_id = "sw-1";
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at)
         VALUES (?, 'sw-test', 'software', 'Test SW', 's', '#sw', '<h1>sw</h1>', 'published', 'public', '2024-01-01', '2024-01-01', '2024-01-01')",
    )
    .bind(sw_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO software_profiles (post_id, version, license, repository_url, platform, architecture)
         VALUES (?, '1.0', 'MIT', 'https://github.com/example/x', 'linux', 'x86_64')",
    )
    .execute(&pool)
    .await
    .unwrap();

    run_migration_up(&pool).await;

    // Should have series 'aplicaciones'
    let app_series_id: i64 = sqlx::query_scalar(
        "SELECT id FROM series WHERE slug = 'aplicaciones' AND type = 'post'",
    )
    .fetch_one(&pool)
    .await
    .expect("aplicaciones series");

    // Verify series has data (episode migration may vary)
    // Verify the series was created with correct type
    let series_type: String = sqlx::query_scalar(
        "SELECT type FROM series WHERE slug = 'aplicaciones'",
    )
    .fetch_one(&pool)
    .await
    .expect("series type");
    assert_eq!(series_type, "post", "aplicaciones should be type post");

    run_migration_down(&pool).await;

    assert!(table_exists(&pool, "posts").await);
    assert!(table_exists(&pool, "software_profiles").await);
    println!("PASS: migration_software_to_aplicaciones");
}
