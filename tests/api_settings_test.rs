//! Tests de integración para endpoints de settings admin.

use axum_test::TestServer;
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
async fn test_get_settings_returns_grouped_by_category() {
    let (server, _dir) = create_test_server().await;

    let response = server.get("/api/admin/settings").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    assert!(json.is_object());
    assert!(json.get("categories").is_some());

    let categories = json["categories"].as_object().unwrap();
    // Verifica que existen las categorías esperadas
    assert!(categories.contains_key("general"));
    assert!(categories.contains_key("auth"));
    assert!(categories.contains_key("mcp"));
    assert!(categories.contains_key("matrix"));
    assert!(categories.contains_key("valet"));
    assert!(categories.contains_key("mastodon"));
    assert!(categories.contains_key("opengist"));
    assert!(categories.contains_key("umami"));
    assert!(categories.contains_key("mail"));
}

#[tokio::test]
async fn test_get_settings_non_secret_in_clear() {
    let (server, _dir) = create_test_server().await;

    let response = server.get("/api/admin/settings").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    let general = &json["categories"]["general"];
    assert!(general.is_array());

    // Busca site_title que no es secreto
    let site_title = general
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "general.site_title")
        .unwrap();
    assert_eq!(site_title["is_secret"], false);
    assert!(site_title["value"].is_string());
    assert_eq!(site_title["value"], "Mi sitio Skribo");
}

#[tokio::test]
async fn test_get_settings_secret_masked() {
    let (server, _dir) = create_test_server().await;

    let response = server.get("/api/admin/settings").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    let auth = &json["categories"]["auth"];
    assert!(auth.is_array());

    // Busca oidc_client_secret que es secreto
    let client_secret = auth
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "auth.oidc_client_secret")
        .unwrap();
    assert_eq!(client_secret["is_secret"], true);
    assert!(
        client_secret["value"].is_null(),
        "Secreto no debe tener value"
    );
    // La respuesta incluye has_value y masked para secretos
    let has_value = client_secret.get("has_value");
    let masked = client_secret.get("masked");
    if let Some(hv) = has_value {
        assert!(hv.is_boolean());
    }
    if let Some(m) = masked {
        assert!(m.is_string() || m.is_null());
    }
}

#[tokio::test]
async fn test_put_settings_updates_and_reloads() {
    let (server, _dir) = create_test_server().await;

    // Actualiza un setting no secreto
    let payload = serde_json::json!({
        "general.site_title": "Nuevo Título desde API"
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    response.assert_status_ok();

    // Verifica que el cambio se refleja en GET
    let get_response = server.get("/api/admin/settings").await;
    get_response.assert_status_ok();

    let json: serde_json::Value = get_response.json();
    let general = &json["categories"]["general"];
    let site_title = general
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "general.site_title")
        .unwrap();
    assert_eq!(site_title["value"], "Nuevo Título desde API");
}

#[tokio::test]
async fn test_put_settings_rejects_oversized_robots_txt() {
    let (server, _dir) = create_test_server().await;

    let too_big = "A".repeat(16 * 1024 + 1);
    let payload = serde_json::json!({
        "seo.robots_txt": too_big
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    response.assert_status_bad_request();

    let json: serde_json::Value = response.json();
    let msg = json["error"].as_str().unwrap_or_default();
    assert!(msg.contains("robots.txt"), "error inesperado: {msg}");
}
