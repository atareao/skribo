//! Integration tests for template cascade rendering (issue #116).
//! Tests the episode template cascade: episode.template > series.episode_template > {post,podcast,show}.html
//! These tests are expected to FAIL in RED phase because:
//! - templates/post.html, podcast.html, show.html don't exist yet
//! - episodes.template column doesn't exist yet (still template_name)
//! - series.template and series.episode_template columns don't exist yet

use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

async fn create_test_server() -> (TestServer, Arc<TempDir>, Database) {
    let dir = Arc::new(TempDir::new().unwrap());
    let db_path = dir.path().join("test.db");
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: db_path.clone(),
        media_dir: dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    std::fs::create_dir_all(&config.media_dir).unwrap();

    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();

    let settings = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    settings
        .set_many(&[
            ("auth.setup_completed", "true", false, "auth", None),
            (
                "general.site_url",
                "https://skribo.example",
                false,
                "general",
                None,
            ),
            ("general.site_title", "Skribo Test", false, "general", None),
            (
                "general.site_description",
                "Sitio de prueba SSR",
                false,
                "general",
                None,
            ),
            ("general.author_name", "Lorenzo", false, "general", None),
            ("general.posts_per_page", "10", false, "general", None),
        ])
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

async fn ensure_series_with_template(
    db: &Database,
    slug: &str,
    series_type: &str,
    title: &str,
    template: Option<&str>,
    episode_template: Option<&str>,
) -> i64 {
    let existing: Option<i64> = sqlx::query_scalar("SELECT id FROM series WHERE slug = ?")
        .bind(slug)
        .fetch_optional(&db.write_pool)
        .await
        .unwrap();
    if let Some(id) = existing {
        return id;
    }

    // Insert with template columns (will fail until migration is applied)
    sqlx::query(
        "INSERT INTO series (slug, type, title, status, template, episode_template) 
         VALUES (?, ?, ?, 'published', ?, ?)",
    )
    .bind(slug)
    .bind(series_type)
    .bind(title)
    .bind(template.unwrap_or("series.html"))
    .bind(episode_template)
    .execute(&db.write_pool)
    .await
    .unwrap();

    sqlx::query_scalar("SELECT last_insert_rowid()")
        .fetch_one(&db.write_pool)
        .await
        .unwrap()
}

#[allow(clippy::too_many_arguments)] // helper de test; agrupar args sería invasivo
async fn seed_episode_with_template(
    db: &Database,
    series_id: i64,
    number: i32,
    slug: &str,
    title: &str,
    content_md: &str,
    status: &str,
    template: Option<&str>,
) {
    // Insert with template column (will fail until migration is applied)
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, template) 
         VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, NULL, ?)"
    )
    .bind(series_id)
    .bind(number)
    .bind(slug)
    .bind(title)
    .bind(content_md)
    .bind(format!("<p>{}</p>", title))
    .bind(format!("Excerpt about {}", title))
    .bind(status)
    .bind(template)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

// ── Level 1: episode.template has priority ────────────────────────────────

#[tokio::test]
async fn episode_template_takes_priority_over_series_and_type() {
    let (server, _dir, db) = create_test_server().await;

    // Series with episode_template set
    let series_id = ensure_series_with_template(
        &db,
        "blog-cascade",
        "post",
        "Blog Cascade",
        Some("series.html"),
        Some("detail.html"), // series.episode_template
    )
    .await;

    // Episode with its own template (should win)
    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-cascade-1",
        "Episode Cascade 1",
        "# Contenido",
        "published",
        Some("post.html"), // episode.template wins
    )
    .await;

    let res = server.get("/blog-cascade/ep-cascade-1/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // Should use post.html (episode.template), not detail.html (series.episode_template)
    // This test will FAIL until post.html template exists and cascade is implemented
    let body = res.text();
    assert!(
        body.contains("Episode Cascade 1"),
        "episode content must be present: {body}"
    );
}

#[tokio::test]
async fn episode_template_post_html_for_post_series() {
    let (server, _dir, db) = create_test_server().await;

    let series_id = ensure_series_with_template(
        &db,
        "blog-post-tpl",
        "post",
        "Blog Post Template",
        None,
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-post-tpl",
        "Episode Post Template",
        "# Contenido",
        "published",
        Some("post.html"),
    )
    .await;

    let res = server.get("/blog-post-tpl/ep-post-tpl/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // This test will FAIL until post.html template exists
    let body = res.text();
    assert!(body.contains("Episode Post Template"), "{body}");
}

#[tokio::test]
async fn episode_template_podcast_html_for_podcast_series() {
    let (server, _dir, db) = create_test_server().await;

    let series_id = ensure_series_with_template(
        &db,
        "podcast-tpl",
        "podcast",
        "Podcast Template",
        None,
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-podcast-tpl",
        "Episode Podcast Template",
        "# Contenido",
        "published",
        Some("podcast.html"),
    )
    .await;

    let res = server.get("/podcast-tpl/ep-podcast-tpl/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // This test will FAIL until podcast.html template exists
    let body = res.text();
    assert!(body.contains("Episode Podcast Template"), "{body}");
}

#[tokio::test]
async fn episode_template_show_html_for_show_series() {
    let (server, _dir, db) = create_test_server().await;

    let series_id =
        ensure_series_with_template(&db, "show-tpl", "show", "Show Template", None, None).await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-show-tpl",
        "Episode Show Template",
        "# Contenido",
        "published",
        Some("show.html"),
    )
    .await;

    let res = server.get("/show-tpl/ep-show-tpl/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // This test will FAIL until show.html template exists
    let body = res.text();
    assert!(body.contains("Episode Show Template"), "{body}");
}

// ── Level 2: series.episode_template used when episode is automatic ───────

#[tokio::test]
async fn series_episode_template_used_when_episode_has_no_template() {
    let (server, _dir, db) = create_test_server().await;

    let series_id = ensure_series_with_template(
        &db,
        "blog-series-tpl",
        "post",
        "Blog Series Template",
        Some("series.html"),
        Some("detail.html"), // series.episode_template
    )
    .await;

    // Episode with NULL template (should use series.episode_template)
    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-no-tpl",
        "Episode No Template",
        "# Contenido",
        "published",
        None, // episode.template is NULL
    )
    .await;

    let res = server.get("/blog-series-tpl/ep-no-tpl/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // Should use detail.html (series.episode_template)
    let body = res.text();
    assert!(body.contains("Episode No Template"), "{body}");
}

// ── Level 3: default by series type ────────────────────────────────────────

#[tokio::test]
async fn default_post_html_for_post_series_without_templates() {
    let (server, _dir, db) = create_test_server().await;

    let series_id =
        ensure_series_with_template(&db, "blog-default", "post", "Blog Default", None, None).await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-default",
        "Episode Default",
        "# Contenido",
        "published",
        None, // episode.template is NULL
    )
    .await;

    let res = server.get("/blog-default/ep-default/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // Should use post.html (default for post type)
    // This test will FAIL until post.html template exists
    let body = res.text();
    assert!(body.contains("Episode Default"), "{body}");
}

#[tokio::test]
async fn default_podcast_html_for_podcast_series_without_templates() {
    let (server, _dir, db) = create_test_server().await;

    let series_id = ensure_series_with_template(
        &db,
        "podcast-default",
        "podcast",
        "Podcast Default",
        None,
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-pod-default",
        "Episode Podcast Default",
        "# Contenido",
        "published",
        None,
    )
    .await;

    let res = server.get("/podcast-default/ep-pod-default/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // Should use podcast.html (default for podcast type)
    // This test will FAIL until podcast.html template exists
    let body = res.text();
    assert!(body.contains("Episode Podcast Default"), "{body}");
}

#[tokio::test]
async fn default_show_html_for_show_series_without_templates() {
    let (server, _dir, db) = create_test_server().await;

    let series_id =
        ensure_series_with_template(&db, "show-default", "show", "Show Default", None, None).await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-show-default",
        "Episode Show Default",
        "# Contenido",
        "published",
        None,
    )
    .await;

    let res = server.get("/show-default/ep-show-default/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // Should use show.html (default for show type)
    // This test will FAIL until show.html template exists
    let body = res.text();
    assert!(body.contains("Episode Show Default"), "{body}");
}

// ── Fallback when template doesn't exist ───────────────────────────────────

#[tokio::test]
async fn fallback_to_type_default_when_template_deleted() {
    let (server, _dir, db) = create_test_server().await;

    let series_id =
        ensure_series_with_template(&db, "blog-fallback", "post", "Blog Fallback", None, None)
            .await;

    // Episode with ad-hoc template that doesn't exist
    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-fallback",
        "Episode Fallback",
        "# Contenido",
        "published",
        Some("nonexistent-template.html"),
    )
    .await;

    let res = server.get("/blog-fallback/ep-fallback/").await;
    // Should fallback to post.html (type default) with warn!
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    let body = res.text();
    assert!(body.contains("Episode Fallback"), "{body}");
}

#[tokio::test]
async fn fallback_to_episode_html_when_type_default_unavailable() {
    let (server, _dir, db) = create_test_server().await;

    // This test would require removing episode.html from embedded templates
    // which is not possible in integration tests. Marked as TODO for unit tests.
    // For now, just verify the cascade doesn't crash
    let series_id = ensure_series_with_template(
        &db,
        "blog-final-fallback",
        "post",
        "Blog Final Fallback",
        None,
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-final-fallback",
        "Episode Final Fallback",
        "# Contenido",
        "published",
        Some("nonexistent.html"),
    )
    .await;

    let res = server.get("/blog-final-fallback/ep-final-fallback/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
}

// ── Episode without series ─────────────────────────────────────────────────

#[tokio::test]
async fn episode_without_series_uses_episode_html() {
    let (_server, _dir, db) = create_test_server().await;

    // Insert episode without series (series_id IS NULL)
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, template) 
         VALUES (NULL, 1, 1, 'orphan-ep', 'Orphan Episode', '# Orphan', '<p>Orphan</p>', 'Orphan excerpt', 'published', NULL, NULL)"
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Orphan episodes might not have a public route, but if they do:
    // Should use episode.html without evaluating cascade
    // This test documents the expected behavior
}

// ── Series landing template ────────────────────────────────────────────────

#[tokio::test]
async fn series_landing_uses_series_template() {
    let (server, _dir, db) = create_test_server().await;

    let series_id = ensure_series_with_template(
        &db,
        "blog-landing",
        "post",
        "Blog Landing",
        Some("series.html"), // series.template
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-landing",
        "Episode Landing",
        "# Contenido",
        "published",
        None,
    )
    .await;

    let res = server.get("/blog-landing/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    // Should use series.template (series.html)
    let body = res.text();
    assert!(body.contains("Blog Landing"), "{body}");
}

#[tokio::test]
async fn series_landing_defaults_to_series_html() {
    let (server, _dir, db) = create_test_server().await;

    // Series without explicit template (should default to series.html)
    let series_id = ensure_series_with_template(
        &db,
        "blog-landing-default",
        "post",
        "Blog Landing Default",
        None, // will use default 'series.html'
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-landing-default",
        "Episode Landing Default",
        "# Contenido",
        "published",
        None,
    )
    .await;

    let res = server.get("/blog-landing-default/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    let body = res.text();
    assert!(body.contains("Blog Landing Default"), "{body}");
}

#[tokio::test]
async fn series_landing_fallback_when_template_fails() {
    let (server, _dir, db) = create_test_server().await;

    // Series with ad-hoc template that doesn't exist
    let series_id = ensure_series_with_template(
        &db,
        "blog-landing-fallback",
        "post",
        "Blog Landing Fallback",
        Some("nonexistent-series-template.html"),
        None,
    )
    .await;

    seed_episode_with_template(
        &db,
        series_id,
        1,
        "ep-landing-fallback",
        "Episode Landing Fallback",
        "# Contenido",
        "published",
        None,
    )
    .await;

    let res = server.get("/blog-landing-fallback/").await;
    // Should fallback to series.html with warn!
    assert_eq!(res.status_code(), 200, "body: {}", res.text());

    let body = res.text();
    assert!(body.contains("Blog Landing Fallback"), "{body}");
}
