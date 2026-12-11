//! Tests de integración para endpoints "Probar conexión" por categoría.

use axum_test::TestServer;
use serde_json::json;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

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
        ])
        .await
        .unwrap();
    let session =
        skribo::api::auth::session_cookie_value("admin@example.com", TEST_SESSION_SECRET).unwrap();
    let router = create_router(db, config, settings).await.unwrap();
    let mut server = TestServer::new(router);
    server.add_cookie(cookie::Cookie::new("skribo_session", session));

    (server, dir)
}

#[tokio::test]
async fn test_post_test_matrix_returns_json_response() {
    let (server, _dir) = create_test_server().await;

    // Credenciales inválidas (homeserver no es URL válida)
    let payload = json!({
        "homeserver": "not-a-url",
        "room_id": "!room:example.com",
        "access_token": "invalid_token"
    });

    let response = server
        .post("/api/admin/settings/test/matrix")
        .json(&payload)
        .await;
    // El endpoint debe existir y devolver JSON
    assert_eq!(response.status_code(), 200);
    let json_resp: serde_json::Value = response.json();
    assert!(json_resp.get("ok").is_some());
    assert_eq!(json_resp["ok"], false);
    assert!(json_resp.get("error").is_some());
}

#[tokio::test]
async fn test_post_test_valet_returns_json_response() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "endpoint": "https://valet.example.com",
        "api_key": "invalid_key"
    });

    let response = server
        .post("/api/admin/settings/test/valet")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json_resp: serde_json::Value = response.json();
    assert!(json_resp.get("ok").is_some());
}

#[tokio::test]
async fn test_post_test_mastodon_returns_json_response() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "instance_url": "https://mastodon.example.com",
        "client_id": "invalid_id",
        "client_secret": "invalid_secret",
        "access_token": "invalid_token"
    });

    let response = server
        .post("/api/admin/settings/test/mastodon")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json_resp: serde_json::Value = response.json();
    assert!(json_resp.get("ok").is_some());
}

#[tokio::test]
async fn test_post_test_opengist_returns_json_response() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "instance_url": "https://opengist.example.com",
        "api_token": "invalid_token"
    });

    let response = server
        .post("/api/admin/settings/test/opengist")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json_resp: serde_json::Value = response.json();
    assert!(json_resp.get("ok").is_some());
}

#[tokio::test]
async fn test_post_test_umami_returns_json_response() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "script_url": "https://umami.example.com/script.js",
        "website_id": "invalid_id"
    });

    let response = server
        .post("/api/admin/settings/test/umami")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json_resp: serde_json::Value = response.json();
    assert!(json_resp.get("ok").is_some());
}

#[tokio::test]
async fn test_post_test_smtp_returns_json_response() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "host": "smtp.example.com",
        "port": 587,
        "username": "user@example.com",
        "password": "invalid_pass",
        "from_email": "from@example.com",
        "from_name": "Test",
        "use_tls": false,
        "use_starttls": true
    });

    let response = server
        .post("/api/admin/settings/test/smtp")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json_resp: serde_json::Value = response.json();
    assert!(json_resp.get("ok").is_some());
}
