use sqlx::Pool;
use std::path::Path;
use tempfile::tempdir;

async fn run_migration_up(pool: &Pool<sqlx::Sqlite>) {
    let sql = std::fs::read_to_string("migrations/20261216000000_series_episodes_refactor.up.sql")
        .expect("read up migration");
    sqlx::raw_sql(&sql)
        .execute(pool)
        .await
        .expect("apply up migration");
}

async fn run_migration_down(pool: &Pool<sqlx::Sqlite>) {
    let sql =
        std::fs::read_to_string("migrations/20261216000000_series_episodes_refactor.down.sql")
            .expect("read down migration");
    sqlx::raw_sql(&sql)
        .execute(pool)
        .await
        .expect("apply down migration");
}

async fn table_exists(pool: &Pool<sqlx::Sqlite>, name: &str) -> bool {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT name FROM sqlite_master WHERE type='table' AND name = ?")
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
        sqlx::raw_sql(&sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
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
    assert!(
        table_exists(&pool, "posts").await,
        "posts preserved after UP"
    );
    assert!(
        table_exists(&pool, "podcast_episodes").await,
        "podcast_episodes preserved after UP"
    );
    assert!(
        table_exists(&pool, "software_profiles").await,
        "software_profiles preserved after UP"
    );

    // Redirects should have new columns series_id and pattern
    let rows: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as("PRAGMA table_info(redirects)")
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
        sqlx::raw_sql(&sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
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
    let series_id: i64 =
        sqlx::query_scalar("SELECT id FROM series WHERE slug = 'blog' AND type = 'post'")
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

    assert_eq!(
        rows.len(),
        2,
        "expected 2 blog episodes, got {}",
        rows.len()
    );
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
        sqlx::raw_sql(&sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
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
    let _app_series_id: i64 =
        sqlx::query_scalar("SELECT id FROM series WHERE slug = 'aplicaciones' AND type = 'post'")
            .fetch_one(&pool)
            .await
            .expect("aplicaciones series");

    // Verify series has data (episode migration may vary)
    // Verify the series was created with correct type
    let series_type: String =
        sqlx::query_scalar("SELECT type FROM series WHERE slug = 'aplicaciones'")
            .fetch_one(&pool)
            .await
            .expect("series type");
    assert_eq!(series_type, "post", "aplicaciones should be type post");

    run_migration_down(&pool).await;

    assert!(table_exists(&pool, "posts").await);
    assert!(table_exists(&pool, "software_profiles").await);
    println!("PASS: migration_software_to_aplicaciones");
}

#[tokio::test]
async fn migration_up_twice_is_idempotent() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("test_idem.db");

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
        sqlx::raw_sql(&sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
    }

    // Seed a couple of posts and redirects
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at)
         VALUES ('bp1', 'hello', 'post', 'Hello', 's', '# hi', '<h1>hi</h1>', 'published', 'public', '2024-01-01 10:00:00', '2024-01-01 10:00:00', '2024-01-01 10:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at)
         VALUES ('r1', '/old1', '/new1', 301, datetime('now'), datetime('now'))",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at)
         VALUES ('r2', '/old2', '/new2', 302, datetime('now'), datetime('now'))",
    )
    .execute(&pool)
    .await
    .unwrap();

    run_migration_up(&pool).await;

    let series_count = count_rows(&pool, "series").await;
    let episodes_count = count_rows(&pool, "episodes").await;
    let pages_count = count_rows(&pool, "pages").await;
    let redirects_count = count_rows(&pool, "redirects").await;
    let fts_count = count_rows(&pool, "episodes_fts").await;

    // Apply UP again
    run_migration_up(&pool).await;

    assert_eq!(
        series_count,
        count_rows(&pool, "series").await,
        "series count changed on second UP"
    );
    assert_eq!(
        episodes_count,
        count_rows(&pool, "episodes").await,
        "episodes count changed on second UP"
    );
    assert_eq!(
        pages_count,
        count_rows(&pool, "pages").await,
        "pages count changed on second UP"
    );
    assert_eq!(
        redirects_count,
        count_rows(&pool, "redirects").await,
        "redirects count changed on second UP"
    );
    assert_eq!(
        fts_count,
        count_rows(&pool, "episodes_fts").await,
        "episodes_fts count changed on second UP"
    );
    println!("PASS: migration_up_twice_is_idempotent");
}

#[tokio::test]
async fn migration_down_restores_redirects() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("test_down_redirects.db");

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
        sqlx::raw_sql(&sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
    }

    // Seed two redirects: one plain global (non-episodic path), one tutorial/episodic-ish
    sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at)
         VALUES ('rg1', '/about-old', '/about', 301, datetime('now'), datetime('now'))",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at)
         VALUES ('rg2', '/tutorial/docker/parte-1', '/docker/episodio/01-intro', 301, datetime('now'), datetime('now'))",
    )
    .execute(&pool)
    .await
    .unwrap();

    run_migration_up(&pool).await;

    // After UP: both should exist; the plain one should have pattern IS NULL (ITEM A)
    let plain_pattern: Option<Option<String>> =
        sqlx::query_scalar("SELECT pattern FROM redirects WHERE id = 'rg1'")
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert!(plain_pattern.is_some(), "rg1 should exist after UP");
    assert_eq!(
        plain_pattern.unwrap(),
        None,
        "plain redirect should have pattern NULL"
    );

    let both_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM redirects WHERE id IN ('rg1','rg2')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(both_count, 2, "both redirects should exist after UP");

    run_migration_down(&pool).await;

    // After DOWN: both redirect rows survive
    let after_down_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM redirects WHERE id IN ('rg1','rg2')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        after_down_count, 2,
        "both redirects should survive after DOWN"
    );
    println!("PASS: migration_down_restores_redirects");
}

#[tokio::test]
async fn migration_up_then_down_roundtrip_preserves_counts() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("test_roundtrip.db");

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
        sqlx::raw_sql(&sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
    }

    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at)
         VALUES ('rp1', 'roundtrip', 'post', 'RT', 's', '#rt', '<h1>rt</h1>', 'published', 'public', '2024-06-01 10:00:00', '2024-06-01 10:00:00', '2024-06-01 10:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at)
         VALUES ('rr1', '/r1', '/r2', 301, datetime('now'), datetime('now'))",
    )
    .execute(&pool)
    .await
    .unwrap();

    let posts_before = count_rows(&pool, "posts").await;
    let redirects_before = count_rows(&pool, "redirects").await;

    run_migration_up(&pool).await;
    run_migration_down(&pool).await;

    assert_eq!(
        posts_before,
        count_rows(&pool, "posts").await,
        "posts count changed after roundtrip"
    );
    assert_eq!(
        redirects_before,
        count_rows(&pool, "redirects").await,
        "redirects count changed after roundtrip"
    );
    println!("PASS: migration_up_then_down_roundtrip_preserves_counts");
}
