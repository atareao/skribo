//! Tests de handlers de comentarios (públicos + admin).

use axum_test::TestServer;
use skribo::{
    api::auth,
    config::{settings::SettingsStore, AppConfig},
    db::Database,
    web::create_router,
};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

fn ip_hash(ip: &str, site_url: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(format!("{ip}:{site_url}").as_bytes());
    format!("{:x}", hasher.finalize())
}

async fn setup() -> (TestServer, Database, SettingsStore, Arc<TempDir>) {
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

    // Clean seeded data for deterministic tests
    sqlx::query("DELETE FROM comments")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM episodes")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&db.write_pool)
        .await
        .unwrap();

    let settings = SettingsStore::new(&db).await.unwrap();
    settings
        .set_many(&[
            (
                "auth.session_secret",
                TEST_SESSION_SECRET,
                true,
                "auth",
                None,
            ),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
            (
                "general.site_url",
                "http://localhost:8080",
                false,
                "general",
                None,
            ),
        ])
        .await
        .unwrap();

    // Seed published series + episode
    sqlx::query(
        "INSERT INTO series (id, slug, type, title, status) VALUES (1, 'mi-serie', 'podcast', 'Mi Serie', 'published')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, meta, sort_order, created_at, updated_at)
         VALUES (1, 1, 1, 1, 'ep-1', 'Episodio 1', '# hola', '<p>hola</p>', 'published', '{}', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let session = auth::session_cookie_value("admin@example.com", TEST_SESSION_SECRET).unwrap();
    let router = create_router(db.clone(), config, settings.clone())
        .await
        .unwrap();
    let mut server = TestServer::new(router);
    server.add_cookie(cookie::Cookie::new("skribo_session", session));

    (server, db, settings, dir)
}

#[tokio::test]
async fn public_comment_submit_valid_returns_303_and_persists_pending_sanitized() {
    let (server, db, _settings, _dir) = setup().await;

    let resp = server
        .post("/mi-serie/ep-1/comments/")
        .form(&[
            ("author_name", "Alice"),
            ("content_md", "Hola <script>alert(1)</script> mundo"),
        ])
        .await;

    assert_eq!(resp.status_code().as_u16(), 303);
    let location = resp
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert_eq!(location, "/mi-serie/ep-1/#comments");

    let row = sqlx::query_as::<_, (String, String, Option<String>)>(
        "SELECT status, content_html, ip_hash FROM comments WHERE episode_id = 1",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.0, "pending");
    assert!(!row.1.contains("<script>"));
    assert!(row.1.contains("Hola"));
    let ip_hash_val = row.2.unwrap_or_default();
    assert!(!ip_hash_val.is_empty());
}

#[tokio::test]
async fn public_comment_submit_nonexistent_or_unpublished_returns_404() {
    let (server, db, _settings, _dir) = setup().await;

    let resp = server
        .post("/mi-serie/no-existe/comments/")
        .form(&[("author_name", "Alice"), ("content_md", "hola")])
        .await;
    assert_eq!(resp.status_code().as_u16(), 404);

    sqlx::query("UPDATE episodes SET status = 'draft' WHERE id = 1")
        .execute(&db.write_pool)
        .await
        .unwrap();
    let resp2 = server
        .post("/mi-serie/ep-1/comments/")
        .form(&[("author_name", "Alice"), ("content_md", "hola")])
        .await;
    assert_eq!(resp2.status_code().as_u16(), 404);
}

#[tokio::test]
async fn public_comment_rate_limit_429_after_10() {
    let (server, db, _settings, _dir) = setup().await;
    let hash = ip_hash("0.0.0.0", "http://localhost:8080");

    for _ in 0..10 {
        sqlx::query(
            "INSERT INTO comments (episode_id, author_name, content_md, content_html, status, ip_hash, created_at, updated_at)
             VALUES (1, 'Bot', 'x', '<p>x</p>', 'pending', ?, datetime('now'), datetime('now'))",
        )
        .bind(&hash)
        .execute(&db.write_pool)
        .await
        .unwrap();
    }

    let resp = server
        .post("/mi-serie/ep-1/comments/")
        .form(&[("author_name", "Alice"), ("content_md", "hola")])
        .await;
    assert_eq!(resp.status_code().as_u16(), 429);

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM comments WHERE episode_id = 1")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(count, 10);
}

#[tokio::test]
async fn admin_list_filters_by_status_and_episode_and_paginates() {
    let (server, db, _settings, _dir) = setup().await;

    sqlx::query(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, meta, sort_order, created_at, updated_at)
         VALUES (2, 1, 2, 1, 'ep-2', 'Episodio 2', '# hola', '<p>hola</p>', 'published', '{}', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    for _ in 0..2 {
        sqlx::query(
            "INSERT INTO comments (episode_id, author_name, content_md, content_html, status, created_at, updated_at)
             VALUES (1, 'A', 'x', '<p>x</p>', 'pending', datetime('now'), datetime('now'))",
        )
        .execute(&db.write_pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO comments (episode_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (2, 'B', 'y', '<p>y</p>', 'approved', datetime('now'), datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let resp = server
        .get("/api/admin/comments?status=pending&episode_id=1&page=1&per_page=1")
        .await;
    resp.assert_status_ok();
    let json: serde_json::Value = resp.json();
    assert_eq!(json["total"], 2);
    assert_eq!(json["items"].as_array().unwrap().len(), 1);
    assert_eq!(json["items"][0]["status"], "pending");
    assert_eq!(json["items"][0]["episode_id"], 1);
}

#[tokio::test]
async fn admin_approve_and_spam_and_reply_and_delete() {
    let (server, db, _settings, _dir) = setup().await;

    sqlx::query(
        "INSERT INTO comments (id, episode_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (10, 1, 'Alice', 'hola', '<p>hola</p>', 'pending', datetime('now'), datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let resp = server.put("/api/admin/comments/10/approve").await;
    resp.assert_status_ok();
    let approved: serde_json::Value = resp.json();
    assert_eq!(approved["status"], "approved");

    sqlx::query(
        "INSERT INTO comments (id, episode_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (11, 1, 'Bob', 'spam', '<p>spam</p>', 'pending', datetime('now'), datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    let resp = server.put("/api/admin/comments/11/spam").await;
    resp.assert_status_ok();
    let spammed: serde_json::Value = resp.json();
    assert_eq!(spammed["status"], "spam");

    let resp = server
        .post("/api/admin/comments/10/reply")
        .json(&serde_json::json!({"content_md": "gracias", "author_name": "Admin"}))
        .await;
    assert_eq!(resp.status_code().as_u16(), 201);
    let reply: serde_json::Value = resp.json();
    assert_eq!(reply["status"], "approved");
    assert_eq!(reply["parent_id"], 10);
    assert_eq!(reply["episode_id"], 1);

    let resp = server.delete("/api/admin/comments/11").await;
    resp.assert_status_ok();
    let gone = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM comments WHERE id = 11")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(gone, 0);
}

#[tokio::test]
async fn federate_comment_to_mastodon_persists_url_and_handles_500() {
    use httptest::{matchers::*, responders::*, Expectation, Server};

    let (_server, db, settings, _dir) = setup().await;

    sqlx::query(
        "INSERT INTO comments (id, episode_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (20, 1, 'Alice', 'hola', '<p>hola</p>', 'approved', datetime('now'), datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let masto = Server::run();
    masto.expect(
        Expectation::matching(request::method_path("POST", "/api/v1/statuses")).respond_with(
            json_encoded(serde_json::json!({
                "url": "https://mastodon.social/@u/1"
            })),
        ),
    );

    let masto_url = masto.url("").to_string();
    settings
        .set_many(&[
            ("mastodon.enabled", "true", false, "mastodon", None),
            (
                "mastodon.instance_url",
                masto_url.as_str(),
                false,
                "mastodon",
                None,
            ),
            ("mastodon.access_token", "token", true, "mastodon", None),
        ])
        .await
        .unwrap();

    let result =
        skribo::integrations::mastodon::federate_comment_to_mastodon(&db, &settings, 20, 1).await;
    assert!(result.is_ok());

    let url: Option<String> = sqlx::query_scalar("SELECT mastodon_url FROM comments WHERE id = 20")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(url.as_deref(), Some("https://mastodon.social/@u/1"));

    let masto500 = Server::run();
    masto500.expect(
        Expectation::matching(request::method_path("POST", "/api/v1/statuses"))
            .respond_with(status_code(500)),
    );

    sqlx::query(
        "INSERT INTO comments (id, episode_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (21, 1, 'Bob', 'hola', '<p>hola</p>', 'approved', datetime('now'), datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let masto500_url = masto500.url("").to_string();
    settings
        .set_many(&[(
            "mastodon.instance_url",
            masto500_url.as_str(),
            false,
            "mastodon",
            None,
        )])
        .await
        .unwrap();

    let result =
        skribo::integrations::mastodon::federate_comment_to_mastodon(&db, &settings, 21, 1).await;
    assert!(result.is_ok(), "500 must not propagate error");
}

// ── issue #115: slug "podcast" debe resolverse por el resolutor genérico ────
// (fix-podcast-reserved-slug): POST de comentario sobre la serie publicada con
// slug "podcast" NO puede quedar bloqueada por is_reserved_slug. RED hasta que
// se retire "podcast" de la lista de slugs reservados.

/// Serie publicada con slug "podcast" + episodio publicado → POST de comentario
/// válido devuelve 303 con Location /podcast/episodio-1/#comments y persiste el
/// comentario en estado pending.
#[tokio::test]
async fn public_comment_submit_podcast_slug_returns_303_and_persists_pending() {
    let (server, db, _settings, _dir) = setup().await;

    // Serie publicada con slug reservado "podcast" y episodio publicado.
    sqlx::query(
        "INSERT INTO series (id, slug, type, title, status) VALUES (2, 'podcast', 'podcast', 'Podcast Principal', 'published')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, meta, sort_order, created_at, updated_at)
         VALUES (2, 2, 1, 1, 'episodio-1', 'Episodio Uno', '# hola', '<p>hola</p>', 'published', '{}', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let resp = server
        .post("/podcast/episodio-1/comments/")
        .form(&[
            ("author_name", "Alice"),
            ("content_md", "Hola mundo desde el podcast"),
        ])
        .await;

    assert_eq!(resp.status_code().as_u16(), 303, "body: {}", resp.text());
    let location = resp
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert_eq!(location, "/podcast/episodio-1/#comments");

    let row = sqlx::query_as::<_, (String, String)>(
        "SELECT status, content_html FROM comments WHERE episode_id = 2",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.0, "pending");
    assert!(row.1.contains("Hola mundo desde el podcast"));
}
