//! Migration tests for template cascade (issue #116).
//! Tests the migration 20261226000000_template_cascade which:
//! - Renames episodes.template_name → episodes.template (nullable, no default)
//! - Converts 'episode.html' values to NULL
//! - Adds series.template and series.episode_template columns
//! - Preserves indexes and FTS triggers

use sqlx::Pool;
use tempfile::tempdir;

async fn apply_migrations(pool: &Pool<sqlx::Sqlite>, names: &[&str]) {
    for name in names {
        let sql = std::fs::read_to_string(format!("migrations/{name}"))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        sqlx::raw_sql(&sql)
            .execute(pool)
            .await
            .unwrap_or_else(|e| panic!("apply {name}: {e}"));
    }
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

async fn index_exists(pool: &Pool<sqlx::Sqlite>, name: &str) -> bool {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT name FROM sqlite_master WHERE type='index' AND name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("query sqlite_master");
    row.is_some()
}

async fn trigger_exists(pool: &Pool<sqlx::Sqlite>, name: &str) -> bool {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT name FROM sqlite_master WHERE type='trigger' AND name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("query sqlite_master");
    row.is_some()
}

async fn column_exists(pool: &Pool<sqlx::Sqlite>, table: &str, column: &str) -> bool {
    let rows: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as(&format!("PRAGMA table_info({table})"))
            .fetch_all(pool)
            .await
            .expect("PRAGMA table_info");
    rows.iter().any(|r| r.1 == column)
}

async fn column_is_nullable(pool: &Pool<sqlx::Sqlite>, table: &str, column: &str) -> bool {
    let rows: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as(&format!("PRAGMA table_info({table})"))
            .fetch_all(pool)
            .await
            .expect("PRAGMA table_info");
    rows.iter()
        .find(|r| r.1 == column)
        .map(|r| r.3 == 0) // notnull == 0 means nullable
        .unwrap_or(false)
}

async fn column_has_no_default(pool: &Pool<sqlx::Sqlite>, table: &str, column: &str) -> bool {
    let rows: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as(&format!("PRAGMA table_info({table})"))
            .fetch_all(pool)
            .await
            .expect("PRAGMA table_info");
    rows.iter()
        .find(|r| r.1 == column)
        .map(|r| r.4.is_none()) // dflt_value is None
        .unwrap_or(false)
}

#[tokio::test]
async fn migration_template_cascade_renames_column_and_converts_defaults() {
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

    // Apply base migrations up to episode_template
    apply_migrations(
        &pool,
        &[
            "0001_init.sql",
            "0002_media.sql",
            "0003_featured_media.sql",
            "0004_post_external_id.sql",
            "0005_post_seo.sql",
            "0006_templates.sql",
            "0007_post_template.sql",
            "0008_css_versions.sql",
            "20261216000000_series_episodes_refactor.up.sql",
            "20261222000000_redirects_hits.up.sql",
            "20261223000000_episode_template.up.sql",
            "20261223000001_episode_extra_fields.up.sql",
            "20261224000000_episodes_nullable_series_id.up.sql",
        ],
    )
    .await;

    // Seed episodes with different template_name values
    sqlx::query(
        "INSERT OR IGNORE INTO series (slug, type, title, status) VALUES ('blog', 'post', 'Blog', 'published'), ('podcast', 'podcast', 'Podcast', 'published')",
    )
    .execute(&pool)
    .await
    .expect("insert series");
    let blog_id: i64 = sqlx::query_scalar("SELECT id FROM series WHERE slug = 'blog'")
        .fetch_one(&pool)
        .await
        .expect("blog id");
    let podcast_id: i64 = sqlx::query_scalar("SELECT id FROM series WHERE slug = 'podcast'")
        .fetch_one(&pool)
        .await
        .expect("podcast id");

    sqlx::query(&format!(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, template_name, created_at, updated_at)
         VALUES 
         (1, {}, 1, 2024, 'ep1', 'Episode 1', '# Ep1', '<p>Ep1</p>', 'published', 'episode.html', '2024-01-01 10:00:00', '2024-01-01 10:00:00'),
         (2, {}, 2, 2024, 'ep2', 'Episode 2', '# Ep2', '<p>Ep2</p>', 'published', 'detail.html', '2024-01-02 10:00:00', '2024-01-02 10:00:00'),
         (3, {}, 1, 1, 'pod-ep1', 'Podcast Ep 1', '# Pod1', '<p>Pod1</p>', 'published', 'custom-template.html', '2024-01-03 10:00:00', '2024-01-03 10:00:00')",
        blog_id, blog_id, podcast_id
    ))
    .execute(&pool)
    .await
    .expect("insert episodes");

    // Verify pre-migration state
    assert!(column_exists(&pool, "episodes", "template_name").await);
    assert!(!column_exists(&pool, "episodes", "template").await);

    let count_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM episodes")
        .fetch_one(&pool)
        .await
        .expect("count episodes");
    assert_eq!(count_before, 3);

    // Apply template cascade migration
    apply_migrations(&pool, &["20261226000000_template_cascade.up.sql"]).await;

    // Verify column rename
    assert!(
        !column_exists(&pool, "episodes", "template_name").await,
        "template_name should not exist after migration"
    );
    assert!(
        column_exists(&pool, "episodes", "template").await,
        "template column should exist after migration"
    );

    // Verify template is nullable and has no default
    assert!(
        column_is_nullable(&pool, "episodes", "template").await,
        "template should be nullable"
    );
    assert!(
        column_has_no_default(&pool, "episodes", "template").await,
        "template should have no default"
    );

    // Verify 'episode.html' converted to NULL
    let ep1_template: Option<String> =
        sqlx::query_scalar("SELECT template FROM episodes WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("get ep1 template");
    assert_eq!(ep1_template, None, "episode.html should become NULL");

    // Verify 'detail.html' preserved
    let ep2_template: Option<String> =
        sqlx::query_scalar("SELECT template FROM episodes WHERE id = 2")
            .fetch_one(&pool)
            .await
            .expect("get ep2 template");
    assert_eq!(ep2_template, Some("detail.html".to_string()));

    // Verify ad-hoc template preserved
    let ep3_template: Option<String> =
        sqlx::query_scalar("SELECT template FROM episodes WHERE id = 3")
            .fetch_one(&pool)
            .await
            .expect("get ep3 template");
    assert_eq!(ep3_template, Some("custom-template.html".to_string()));

    // Verify row count unchanged
    let count_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM episodes")
        .fetch_one(&pool)
        .await
        .expect("count after");
    assert_eq!(count_before, count_after);

    println!("PASS: migration_template_cascade_renames_column_and_converts_defaults");
}

#[tokio::test]
async fn migration_template_cascade_adds_series_columns() {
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

    apply_migrations(
        &pool,
        &[
            "0001_init.sql",
            "0002_media.sql",
            "0003_featured_media.sql",
            "0004_post_external_id.sql",
            "0005_post_seo.sql",
            "0006_templates.sql",
            "0007_post_template.sql",
            "0008_css_versions.sql",
            "20261216000000_series_episodes_refactor.up.sql",
            "20261222000000_redirects_hits.up.sql",
            "20261223000000_episode_template.up.sql",
            "20261223000001_episode_extra_fields.up.sql",
            "20261224000000_episodes_nullable_series_id.up.sql",
        ],
    )
    .await;

    // Verify columns don't exist before migration
    assert!(!column_exists(&pool, "series", "template").await);
    assert!(!column_exists(&pool, "series", "episode_template").await);

    apply_migrations(&pool, &["20261226000000_template_cascade.up.sql"]).await;

    // Verify columns exist after migration
    assert!(
        column_exists(&pool, "series", "template").await,
        "series.template should exist"
    );
    assert!(
        column_exists(&pool, "series", "episode_template").await,
        "series.episode_template should exist"
    );

    // Verify series.template has default 'series.html' and is NOT nullable
    let rows: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as("PRAGMA table_info(series)")
            .fetch_all(&pool)
            .await
            .expect("PRAGMA table_info");

    let template_col = rows
        .iter()
        .find(|r| r.1 == "template")
        .expect("template column");
    assert_eq!(template_col.3, 1, "series.template should be NOT NULL");
    assert_eq!(
        template_col.4,
        Some("'series.html'".to_string()),
        "series.template default should be 'series.html'"
    );

    // Verify series.episode_template is nullable with no default
    let ep_template_col = rows
        .iter()
        .find(|r| r.1 == "episode_template")
        .expect("episode_template column");
    assert_eq!(
        ep_template_col.3, 0,
        "series.episode_template should be nullable"
    );
    assert_eq!(
        ep_template_col.4, None,
        "series.episode_template should have no default"
    );

    println!("PASS: migration_template_cascade_adds_series_columns");
}

#[tokio::test]
async fn migration_template_cascade_preserves_data_and_indexes() {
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

    apply_migrations(
        &pool,
        &[
            "0001_init.sql",
            "0002_media.sql",
            "0003_featured_media.sql",
            "0004_post_external_id.sql",
            "0005_post_seo.sql",
            "0006_templates.sql",
            "0007_post_template.sql",
            "0008_css_versions.sql",
            "20261216000000_series_episodes_refactor.up.sql",
            "20261222000000_redirects_hits.up.sql",
            "20261223000000_episode_template.up.sql",
            "20261223000001_episode_extra_fields.up.sql",
            "20261224000000_episodes_nullable_series_id.up.sql",
        ],
    )
    .await;

    // Seed data
    sqlx::query(
        "INSERT OR IGNORE INTO series (slug, type, title, status) VALUES ('blog', 'post', 'Blog', 'published')",
    )
    .execute(&pool)
    .await
    .expect("insert series");
    let blog_id: i64 = sqlx::query_scalar("SELECT id FROM series WHERE slug = 'blog'")
        .fetch_one(&pool)
        .await
        .expect("blog id");

    sqlx::query(&format!(

        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, template_name, meta, created_at, updated_at)
         VALUES 
         (1, {}, 1, 2024, 'ep1', 'Episode 1', '# Ep1', '<p>Ep1</p>', 'published', 'detail.html', '{{}}', '2024-01-01 10:00:00', '2024-01-01 10:00:00')",
        blog_id
    ))
    .execute(&pool)
    .await
    .expect("insert episode");

    // Capture pre-migration state
    let pre_ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM episodes ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("get ids");
    let pre_slugs: Vec<String> = sqlx::query_scalar("SELECT slug FROM episodes ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("get slugs");

    apply_migrations(&pool, &["20261226000000_template_cascade.up.sql"]).await;

    // Verify data preserved
    let post_ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM episodes ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("get ids after");
    let post_slugs: Vec<String> = sqlx::query_scalar("SELECT slug FROM episodes ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("get slugs after");

    assert_eq!(pre_ids, post_ids, "episode IDs should be preserved");
    assert_eq!(pre_slugs, post_slugs, "episode slugs should be preserved");

    // Verify indexes exist
    assert!(
        index_exists(&pool, "idx_episodes_series_status_pub").await,
        "index idx_episodes_series_status_pub should exist"
    );
    assert!(
        index_exists(&pool, "idx_episodes_season").await,
        "index idx_episodes_season should exist"
    );

    // Verify FTS triggers exist
    assert!(
        trigger_exists(&pool, "episodes_fts_insert").await,
        "trigger episodes_fts_insert should exist"
    );
    assert!(
        trigger_exists(&pool, "episodes_fts_delete").await,
        "trigger episodes_fts_delete should exist"
    );
    assert!(
        trigger_exists(&pool, "episodes_fts_update").await,
        "trigger episodes_fts_update should exist"
    );

    // Verify FTS sync works
    sqlx::query(&format!(

        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, template, created_at, updated_at)
         VALUES (2, {}, 2, 2024, 'ep2', 'Episode 2', '# Ep2', '<p>Ep2</p>', 'published', NULL, '2024-01-02 10:00:00', '2024-01-02 10:00:00')",
        blog_id
    ))
    .execute(&pool)
    .await
    .expect("insert ep2");

    let fts_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM episodes_fts")
        .fetch_one(&pool)
        .await
        .expect("count fts");
    assert_eq!(fts_count, 2, "FTS should have 2 entries after insert");

    println!("PASS: migration_template_cascade_preserves_data_and_indexes");
}

#[tokio::test]
async fn migration_template_cascade_down_reverses_changes() {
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

    apply_migrations(
        &pool,
        &[
            "0001_init.sql",
            "0002_media.sql",
            "0003_featured_media.sql",
            "0004_post_external_id.sql",
            "0005_post_seo.sql",
            "0006_templates.sql",
            "0007_post_template.sql",
            "0008_css_versions.sql",
            "20261216000000_series_episodes_refactor.up.sql",
            "20261222000000_redirects_hits.up.sql",
            "20261223000000_episode_template.up.sql",
            "20261223000001_episode_extra_fields.up.sql",
            "20261224000000_episodes_nullable_series_id.up.sql",
        ],
    )
    .await;

    // Seed data
    sqlx::query(
        "INSERT OR IGNORE INTO series (slug, type, title, status) VALUES ('blog', 'post', 'Blog', 'published')",
    )
    .execute(&pool)
    .await
    .expect("insert series");
    let blog_id: i64 = sqlx::query_scalar("SELECT id FROM series WHERE slug = 'blog'")
        .fetch_one(&pool)
        .await
        .expect("blog id");

    sqlx::query(&format!(

        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, template_name, created_at, updated_at)
         VALUES 
         (1, {}, 1, 2024, 'ep1', 'Episode 1', '# Ep1', '<p>Ep1</p>', 'published', 'episode.html', '2024-01-01 10:00:00', '2024-01-01 10:00:00'),
         (2, {}, 2, 2024, 'ep2', 'Episode 2', '# Ep2', '<p>Ep2</p>', 'published', 'detail.html', '2024-01-02 10:00:00', '2024-01-02 10:00:00')",
        blog_id, blog_id
    ))
    .execute(&pool)
    .await
    .expect("insert episodes");

    // Apply UP migration
    apply_migrations(&pool, &["20261226000000_template_cascade.up.sql"]).await;

    // Verify UP state
    assert!(column_exists(&pool, "episodes", "template").await);
    assert!(!column_exists(&pool, "episodes", "template_name").await);

    // Apply DOWN migration
    let down_sql = std::fs::read_to_string("migrations/20261226000000_template_cascade.down.sql")
        .expect("read down migration");
    sqlx::raw_sql(&down_sql)
        .execute(&pool)
        .await
        .expect("apply down migration");

    // Verify column rename reversed
    assert!(
        column_exists(&pool, "episodes", "template_name").await,
        "template_name should exist after DOWN"
    );
    assert!(
        !column_exists(&pool, "episodes", "template").await,
        "template should not exist after DOWN"
    );

    // Verify NULL converted back to 'episode.html'
    let ep1_template: String =
        sqlx::query_scalar("SELECT template_name FROM episodes WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("get ep1 template");
    assert_eq!(
        ep1_template, "episode.html",
        "NULL should become 'episode.html'"
    );

    // Verify overrides preserved
    let ep2_template: String =
        sqlx::query_scalar("SELECT template_name FROM episodes WHERE id = 2")
            .fetch_one(&pool)
            .await
            .expect("get ep2 template");
    assert_eq!(
        ep2_template, "detail.html",
        "detail.html should be preserved"
    );

    // Verify series columns removed
    assert!(
        !column_exists(&pool, "series", "template").await,
        "series.template should not exist after DOWN"
    );
    assert!(
        !column_exists(&pool, "series", "episode_template").await,
        "series.episode_template should not exist after DOWN"
    );

    println!("PASS: migration_template_cascade_down_reverses_changes");
}
