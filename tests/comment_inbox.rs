//! Tests para el inbox ActivityPub (T5.5).

use axum_test::TestServer;
use serde_json::json;
use skribo::config::AppConfig;
use skribo::{db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

async fn create_test_server() -> (TestServer, Database, Arc<TempDir>) {
    let dir = Arc::new(tempfile::TempDir::new().unwrap());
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

    // Seed published series + episode
    sqlx::query(
        "INSERT INTO series (id, slug, type, title, status, allow_comments_on_intro) VALUES (1, 'test-serie', 'post', 'Test Serie', 'published', 0)",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, created_at, updated_at)
         VALUES (1, 1, 1, 1, 'ep-1', 'Episodio 1', '# hola', '<p>hola</p>', 'published', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);

    (server, db, dir)
}

#[tokio::test]
async fn inbox_create_note_with_valid_in_reply_to_creates_approved_comment() {
    let (server, db, _dir) = create_test_server().await;

    let payload = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "type": "Create",
        "actor": "https://mastodon.social/@alice",
        "object": {
            "type": "Note",
            "id": "https://mastodon.social/users/alice/statuses/123",
            "attributedTo": "https://mastodon.social/@alice",
            "content": "<p>Hola desde Mastodon</p>",
            "published": "2026-01-01T00:00:00Z",
            "inReplyTo": ["https://skribo.example/test-serie/ep-1/"]
        }
    });

    let resp = server.post("/inbox").json(&payload).await;
    assert_eq!(resp.status_code(), 200, "body: {}", resp.text());

    let row = sqlx::query_as::<_, (String, String, String, i64)>(
        "SELECT status, COALESCE(mastodon_url,''), COALESCE(mastodon_account,''), episode_id FROM comments WHERE mastodon_url = ?",
    )
    .bind("https://mastodon.social/users/alice/statuses/123")
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.0, "approved");
    assert_eq!(row.1, "https://mastodon.social/users/alice/statuses/123");
    assert_eq!(row.2, "https://mastodon.social/@alice");
    assert_eq!(row.3, 1);
}

#[tokio::test]
async fn inbox_dedupe_repeated_message() {
    let (server, db, _dir) = create_test_server().await;

    let payload = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "type": "Create",
        "actor": "https://mastodon.social/@alice",
        "object": {
            "type": "Note",
            "id": "https://mastodon.social/users/alice/statuses/123",
            "attributedTo": "https://mastodon.social/@alice",
            "content": "<p>Hola desde Mastodon</p>",
            "published": "2026-01-01T00:00:00Z",
            "inReplyTo": ["https://skribo.example/test-serie/ep-1/"]
        }
    });

    // Primera vez: debe crear comentario
    let resp1 = server.post("/inbox").json(&payload).await;
    assert_eq!(resp1.status_code(), 200);

    // Segunda vez: mismo mastodon_url -> debe ser dedupeado, no duplicado
    let resp2 = server.post("/inbox").json(&payload).await;
    assert_eq!(resp2.status_code(), 200);

    // Verificar que solo hay 1 comentario en la BD
    // (usamos sqlx directamente para verificar)
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM comments WHERE mastodon_url = ?")
        .bind("https://mastodon.social/users/alice/statuses/123")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "debe haber un solo comentario por deduplicación");
}

#[tokio::test]
async fn inbox_unknown_in_reply_to_returns_202() {
    let (server, _db, _dir) = create_test_server().await;

    let payload = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "type": "Create",
        "actor": "https://mastodon.social/@alice",
        "object": {
            "type": "Note",
            "id": "https://mastodon.social/users/alice/statuses/999",
            "attributedTo": "https://mastodon.social/@alice",
            "content": "<p>Comentario desconocido</p>",
            "published": "2026-01-01T00:00:00Z",
            "inReplyTo": ["https://unknown.example/episode/"]
        }
    });

    let resp = server.post("/inbox").json(&payload).await;
    // Sin match local -> 202 ACCEPTED (no 404, no 500)
    assert_eq!(resp.status_code(), 202, "body: {}", resp.text());
}

#[tokio::test]
async fn inbox_announce_type_returns_202() {
    let (server, _db, _dir) = create_test_server().await;

    let payload = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "type": "Announce",
        "actor": "https://mastodon.social/@alice",
        "object": {
            "type": "Note",
            "id": "https://mastodon.social/users/alice/statuses/123",
            "attributedTo": "https://mastodon.social/@alice",
            "content": "<p>Boost</p>",
            "published": "2026-01-01T00:00:00Z"
        }
    });

    let resp = server.post("/inbox").json(&payload).await;
    // Announce u otros types no soportados -> 202
    assert_eq!(resp.status_code(), 202, "body: {}", resp.text());
}

#[tokio::test]
async fn inbox_json_invalid_returns_400() {
    let (server, _db, _dir) = create_test_server().await;

    let resp = server
        .post("/inbox")
        .content_type("application/json")
        .bytes(bytes::Bytes::from_static(b"{not valid json"))
        .await;
    // JSON inválido -> 400
    assert_eq!(resp.status_code(), 400, "body: {}", resp.text());
}
