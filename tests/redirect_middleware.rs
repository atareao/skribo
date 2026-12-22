#!/usr/bin/env rust
//! Tests de middleware de redirects (Fase 4).
//! Cubre escenarios BDD de openspec/changes/series-episodes-refactor/specs/redirects_middleware.md

use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::content::redirect_repo::{create as create_redirect, NewRedirectEntry};
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

async fn seed_series_and_episodes(db: &Database) {
    // Series 1: atareao (podcast)
    sqlx::query(
        "INSERT INTO series (slug, type, title, default_season, status, created_at, updated_at)
         VALUES ('atareao', 'podcast', 'Atareao', 1, 'published', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Series 2: docker (tutorial/show)
    sqlx::query(
        "INSERT INTO series (slug, type, title, default_season, status, created_at, updated_at)
         VALUES ('docker', 'show', 'Docker', 1, 'published', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Episode number=42 in series 1, slug=episodio-42-docker
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, status, published_at, created_at, updated_at)
         VALUES (1, 42, 1, 'episodio-42-docker', 'Episodio 42', '', '', 'published', '2024-01-15 00:00:00', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Episode season=1, number=3 in series 2, slug=03-volumenes
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, status, published_at, created_at, updated_at)
         VALUES (2, 3, 1, '03-volumenes', 'Volumenes', '', '', 'published', '2024-01-15 00:00:00', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
}

async fn seed_redirects(db: &Database) {
    // Global redirect (legacy)
    create_redirect(
        &db.write_pool,
        &NewRedirectEntry {
            from_path: "/viejo-post/".to_string(),
            to_path: "/blog/nuevo-post/".to_string(),
            status_code: 301,
            series_id: None,
            pattern: None,
        },
    )
    .await
    .unwrap();

    // Global redirect conflicting with series-specific (for priority test)
    // from="/episodio/1/" -> /blog/primero/ (global)
    create_redirect(
        &db.write_pool,
        &NewRedirectEntry {
            from_path: "/episodio/1/".to_string(),
            to_path: "/blog/primero/".to_string(),
            status_code: 301,
            series_id: None,
            pattern: None,
        },
    )
    .await
    .unwrap();

    // Series-specific redirect: from="/podcast/atareao/episodio/1/" -> /podcast/atareao/episodio/1-nuevo/
    // This tests series-specific takes priority
    create_redirect(
        &db.write_pool,
        &NewRedirectEntry {
            from_path: "/podcast/atareao/episodio/1/".to_string(),
            to_path: "/podcast/atareao/episodio/1-nuevo/".to_string(),
            status_code: 301,
            series_id: Some(1),
            pattern: None,
        },
    )
    .await
    .unwrap();

    // Pattern number -> slug (series 1): from="/podcast/atareao/episodio/{number}/" -> /blog/{slug}/
    // Episode 42 in series 1 has slug "episodio-42-docker"
    create_redirect(
        &db.write_pool,
        &NewRedirectEntry {
            from_path: "/podcast/atareao/episodio/{number}/".to_string(),
            to_path: "/blog/{slug}/".to_string(),
            status_code: 301,
            series_id: Some(1),
            pattern: Some("episodio/{number}".to_string()),
        },
    )
    .await
    .unwrap();

    // Pattern slug -> number (series 1): from="/podcast/atareao/episodio/{slug}/" -> /podcast/atareao/episodio/{number}/
    create_redirect(
        &db.write_pool,
        &NewRedirectEntry {
            from_path: "/podcast/atareao/episodio/{slug}/".to_string(),
            to_path: "/podcast/atareao/episodio/{number}/".to_string(),
            status_code: 301,
            series_id: Some(1),
            pattern: Some("episodio/{slug}".to_string()),
        },
    )
    .await
    .unwrap();

    // Pattern with season (series 2): from="/tutorial/docker/temporada/{season}/episodio/{number}/" -> /blog/{slug}/
    // Episode with season=1, number=3, slug="03-volumenes"
    create_redirect(
        &db.write_pool,
        &NewRedirectEntry {
            from_path: "/tutorial/docker/temporada/{season}/episodio/{number}/".to_string(),
            to_path: "/blog/{slug}/".to_string(),
            status_code: 301,
            series_id: Some(2),
            pattern: Some("temporada/{season}/episodio/{number}".to_string()),
        },
    )
    .await
    .unwrap();
}

async fn create_test_server() -> (TestServer, Arc<TempDir>) {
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
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();
    settings.reload().await.unwrap();

    seed_series_and_episodes(&db).await;
    seed_redirects(&db).await;

    let router = create_router(db, config, settings.clone()).await.unwrap();
    let server = TestServer::new(router);
    (server, dir)
}

fn location(res: &axum_test::TestResponse) -> String {
    res.headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn test_global_redirect_works() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/viejo-post/").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/blog/nuevo-post/");
}

#[tokio::test]
async fn test_series_specific_redirect_takes_priority() {
    let (server, _dir) = create_test_server().await;
    // Series-specific redirect for series 1 should take priority over global redirect
    // Request /podcast/atareao/episodio/1/ matches series 1 specific redirect
    let res = server.get("/podcast/atareao/episodio/1/").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/podcast/atareao/episodio/1-nuevo/");
}

#[tokio::test]
async fn test_pattern_number_to_slug() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/podcast/atareao/episodio/42/").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/blog/episodio-42-docker/");
}

#[tokio::test]
async fn test_pattern_slug_to_number() {
    let (server, _dir) = create_test_server().await;
    let res = server
        .get("/podcast/atareao/episodio/episodio-42-docker/")
        .await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/podcast/atareao/episodio/42/");
}

#[tokio::test]
async fn test_pattern_with_season() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/tutorial/docker/temporada/1/episodio/3/").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/blog/03-volumenes/");
}

#[tokio::test]
async fn test_trailing_slash_normalization_before_404() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/blog/post-sin-slash").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/blog/post-sin-slash/");
}

#[tokio::test]
async fn test_no_redirect_returns_404() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/inexistente/").await;
    assert_eq!(res.status_code().as_u16(), 404, "body: {}", res.text());
}

#[tokio::test]
async fn test_redirect_excludes_api_paths() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/api/admin/series").await;
    assert_ne!(
        res.status_code().as_u16(),
        301,
        "API paths should be exempt from redirect middleware"
    );
}

#[tokio::test]
async fn test_redirect_excludes_admin_paths() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/admin/series").await;
    assert_ne!(
        res.status_code().as_u16(),
        301,
        "Admin paths should be exempt from redirect middleware"
    );
}

#[tokio::test]
async fn test_pattern_resolution_fails_gracefully() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/podcast/atareao/episodio/999/").await;
    // Must not be a redirect loop; should fall through to 404.
    assert_ne!(res.status_code().as_u16(), 301, "no redirect loop");
    assert_ne!(res.status_code().as_u16(), 302, "no redirect loop");
    assert_ne!(res.status_code().as_u16(), 307, "no redirect loop");
    assert_ne!(res.status_code().as_u16(), 308, "no redirect loop");
    assert_eq!(res.status_code().as_u16(), 404, "body: {}", res.text());
}

#[tokio::test]
async fn test_redirect_excludes_mcp_and_health() {
    let (server, _dir) = create_test_server().await;
    let mcp = server.get("/mcp").await;
    assert_ne!(mcp.status_code().as_u16(), 301);
    let health = server.get("/health").await;
    assert_ne!(health.status_code().as_u16(), 301);
}

#[tokio::test]
async fn test_redirect_excludes_files_with_extension() {
    let (server, _dir) = create_test_server().await;
    let res = server.get("/sitemap.xml").await;
    assert_ne!(res.status_code().as_u16(), 301);
}

// --- RED tests for issue #90 (redirects-hits-pagination) ---

async fn create_test_server_with_db() -> (TestServer, Arc<TempDir>, Database) {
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
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();
    settings.reload().await.unwrap();

    seed_series_and_episodes(&db).await;
    seed_redirects(&db).await;

    let router = create_router(db.clone(), config, settings.clone())
        .await
        .unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

async fn read_hits(pool: &sqlx::SqlitePool, id: &str) -> i64 {
    sqlx::query_scalar("SELECT hits FROM redirects WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn redirect_middleware_public_resolution_increments_hits_exact() {
    let (server, _dir, db) = create_test_server_with_db().await;

    // Use an existing global redirect seeded by helper: /viejo-post/ -> /blog/nuevo-post/
    let id: String =
        sqlx::query_scalar("SELECT id FROM redirects WHERE from_path = '/viejo-post/'")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
    let before = read_hits(&db.read_pool, &id).await;
    assert_eq!(before, 0);

    let res = server.get("/viejo-post/").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/blog/nuevo-post/");

    let after = read_hits(&db.read_pool, &id).await;
    assert_eq!(after, 1, "exact public redirect should increment hits");
}

#[tokio::test]
async fn redirect_middleware_public_resolution_increments_hits_pattern() {
    let (server, _dir, db) = create_test_server_with_db().await;

    // Pattern redirect seeded: series 1, pattern episodio/{number} -> /blog/{slug}/
    let id: String = sqlx::query_scalar(
        "SELECT id FROM redirects WHERE pattern = 'episodio/{number}' AND series_id = 1",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    let before = read_hits(&db.read_pool, &id).await;
    assert_eq!(before, 0);

    let res = server.get("/podcast/atareao/episodio/42/").await;
    assert_eq!(res.status_code().as_u16(), 301, "body: {}", res.text());
    assert_eq!(location(&res), "/blog/episodio-42-docker/");

    let after = read_hits(&db.read_pool, &id).await;
    assert_eq!(after, 1, "pattern public redirect should increment hits");
}

#[tokio::test]
async fn redirect_middleware_admin_reads_do_not_increment_hits() {
    let (_server, _dir, db) = create_test_server_with_db().await;

    let id: String =
        sqlx::query_scalar("SELECT id FROM redirects WHERE from_path = '/viejo-post/'")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();

    // Admin reads use the repo read path (no public redirect serving) and must not increment.
    let _ = skribo::content::redirect_repo::get_by_id(&db.read_pool, &id)
        .await
        .unwrap();
    let _ = skribo::content::redirect_repo::list(&db.read_pool, None)
        .await
        .unwrap();

    let after = read_hits(&db.read_pool, &id).await;
    assert_eq!(after, 0, "admin reads must not increment hits");
}
