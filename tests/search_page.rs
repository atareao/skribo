//! Integration tests for the public SSR search page (series/episodes refactor).
//! T2.4-T2.6: /search/ uses EpisodeRepo::search_fts and renders unified results.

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

async fn ensure_series(db: &Database, slug: &str, series_type: &str, title: &str) -> i64 {
    let existing: Option<i64> =
        sqlx::query_scalar(&format!("SELECT id FROM series WHERE slug = '{}'", slug))
            .fetch_optional(&db.write_pool)
            .await
            .unwrap();
    if let Some(id) = existing {
        return id;
    }
    sqlx::query(&format!(
        "INSERT INTO series (slug, type, title, status) VALUES ('{}', '{}', '{}', 'published')",
        slug, series_type, title
    ))
    .execute(&db.write_pool)
    .await
    .unwrap();
    sqlx::query_scalar(&format!("SELECT last_insert_rowid()"))
        .fetch_one(&db.write_pool)
        .await
        .unwrap()
}

async fn seed_episode_raw(
    db: &Database,
    series_id: i64,
    number: i32,
    slug: &str,
    title: &str,
    content_md: &str,
    status: &str,
) {
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at) \
         VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(series_id)
    .bind(number)
    .bind(slug)
    .bind(title)
    .bind(content_md)
    .bind(format!("<p>{}</p>", title))
    .bind(format!("Excerpt about {}", title))
    .bind(status)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn search_page_returns_unified_results_with_links_and_highlight() {
    let (server, _dir, db) = create_test_server().await;

    let series_id = ensure_series(&db, "test-blog-search", "post", "Blog Search").await;
    seed_episode_raw(
        &db,
        series_id,
        1,
        "rust-ep-1",
        "Rust Episodio 1",
        "# contenido 1",
        "published",
    )
    .await;
    seed_episode_raw(
        &db,
        series_id,
        2,
        "rust-ep-2",
        "Rust Episodio 2",
        "# contenido 2",
        "published",
    )
    .await;
    seed_episode_raw(
        &db,
        series_id,
        3,
        "rust-ep-draft",
        "Rust Episodio Draft",
        "# contenido draft",
        "draft",
    )
    .await;

    let res = server.get("/search/?q=rust").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();

    // Published episodes appear
    assert!(body.contains("Rust Episodio 1"), "published result: {body}");
    assert!(body.contains("Rust Episodio 2"), "second published: {body}");
    // Draft excluded
    assert!(
        !body.contains("Rust Episodio Draft"),
        "draft excluded: {body}"
    );

    // URL pattern for post type: /<series_slug>/<episode_slug>/ (HTML-escaped in attrs)
    assert!(
        body.contains("/test-blog-search/rust-ep-1/")
            || body.contains("&#x2f;test-blog-search&#x2f;rust-ep-1&#x2f;"),
        "post series url pattern: {body}"
    );

    // Highlighting
    assert!(body.contains("<mark>"), "highlight mark: {body}");
    assert!(body.contains("</mark>"), "highlight close: {body}");
}

#[tokio::test]
async fn search_page_paginates_results() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "blog-pagin-search", "post", "Blog Pagin Search").await;

    for i in 1..=12 {
        seed_episode_raw(
            &db,
            series_id,
            i,
            &format!("rust-ep-{i}"),
            &format!("Rust episodio {i}"),
            "Contenido rust paginacion",
            "published",
        )
        .await;
    }

    let res1 = server.get("/search/?q=rust").await;
    assert_eq!(res1.status_code(), 200, "body: {}", res1.text());
    let body1 = res1.text();
    // Page 1 should have 10 results and a next link
    assert!(body1.contains("Siguiente"), "next link: {body1}");
    assert!(!body1.contains("Anterior"), "no prev on page 1: {body1}");
    assert!(body1.contains("Página 1"), "page indicator: {body1}");

    let res2 = server.get("/search/?q=rust&page=2").await;
    assert_eq!(res2.status_code(), 200, "body: {}", res2.text());
    let body2 = res2.text();
    assert!(body2.contains("Anterior"), "prev link on page 2: {body2}");
    assert!(
        !body2.contains("Siguiente"),
        "no next on last page: {body2}"
    );
    assert!(body2.contains("Página 2"), "page 2 indicator: {body2}");

    let count1 = body1.matches("class=\"search-result\"").count();
    let count2 = body2.matches("class=\"search-result\"").count();
    assert_eq!(count1, 10, "page 1 has 10 results: {body1}");
    assert_eq!(count2, 2, "page 2 has remaining 2 results: {body2}");
}

#[tokio::test]
async fn search_page_empty_query_shows_form() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/search/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("<form"), "form present: {body}");
    assert!(body.contains("name=\"q\""), "q input: {body}");
    assert!(
        !body.contains("Sin resultados"),
        "no empty-result message: {body}"
    );
}
