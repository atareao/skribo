//! Tests para el contrato de settings (has_value/masked, validación, transaccionalidad).

use axum_test::TestServer;
use serde_json::json;
use skribo::{config::AppConfig, db::Database, web::create_router};
use sqlx::Row;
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
async fn test_get_settings_secret_has_value_and_masked() {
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
    // Sin valor en BD: has_value=false, masked=null
    assert_eq!(client_secret["has_value"], false);
    assert!(client_secret["masked"].is_null());
    // value no debe estar presente para secretos
    assert!(client_secret.get("value").is_none() || client_secret["value"].is_null());
}

#[tokio::test]
async fn test_get_settings_secret_with_value_has_value_true_and_masked() {
    let (server, _dir) = create_test_server().await;

    // Primero establece un secreto real via PUT
    let payload = json!({
        "auth.oidc_client_secret": "secreto-real-123"
    });
    let response = server.put("/api/admin/settings").json(&payload).await;
    response.assert_status_ok();

    // Ahora GET debe devolver has_value=true y masked con 12 bullets
    let get_response = server.get("/api/admin/settings").await;
    get_response.assert_status_ok();

    let json: serde_json::Value = get_response.json();
    let auth = &json["categories"]["auth"];
    let client_secret = auth
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "auth.oidc_client_secret")
        .unwrap();

    assert_eq!(client_secret["is_secret"], true);
    assert_eq!(client_secret["has_value"], true);
    assert_eq!(client_secret["masked"], "••••••••••••");
}

#[tokio::test]
async fn test_put_settings_unknown_key_returns_400() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "general.unknown_key": "valor"
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    assert_eq!(response.status_code(), 400);
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"].as_str().unwrap().contains("desconocida"));
}

#[tokio::test]
async fn test_put_settings_invalid_log_level_returns_400() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "general.log_level": "invalid_level"
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    assert_eq!(response.status_code(), 400);
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"].as_str().unwrap().contains("log_level"));
}

#[tokio::test]
async fn test_put_settings_valid_log_level_accepted() {
    let (server, _dir) = create_test_server().await;

    for level in ["trace", "debug", "info", "warn", "error"] {
        let payload = json!({
            "general.log_level": level
        });
        let response = server.put("/api/admin/settings").json(&payload).await;
        assert_eq!(
            response.status_code(),
            200,
            "log_level '{}' should be accepted",
            level
        );
    }
}

#[tokio::test]
async fn test_put_settings_invalid_numeric_returns_400() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "general.posts_per_page": "no_es_numero"
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    assert_eq!(response.status_code(), 400);
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
}

#[tokio::test]
async fn test_put_settings_invalid_url_returns_400() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "auth.oidc_issuer": "no_es_url_valida"
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    assert_eq!(response.status_code(), 400);
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
}

#[tokio::test]
async fn test_put_settings_new_secret_value_persists() {
    let (server, _dir) = create_test_server().await;

    // PUT con valor real (no máscara)
    let payload = json!({
        "auth.session_secret": "nuevo-secreto-456"
    });
    let response = server.put("/api/admin/settings").json(&payload).await;
    response.assert_status_ok();

    // Verifica en BD directamente que se guardó el valor real
    let db = Database::new(&_dir.path().join("test.db")).await.unwrap();
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.session_secret")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let value: String = row.get("value");
    assert_eq!(value, "nuevo-secreto-456");
}

#[tokio::test]
async fn test_put_settings_secret_preserved_when_masked_asserts_db() {
    let (server, _dir) = create_test_server().await;

    // Primero establece un secreto real via PUT
    let payload1 = json!({
        "mail.api_key": "secreto-real-123"
    });
    let response1 = server.put("/api/admin/settings").json(&payload1).await;
    response1.assert_status_ok();

    // Verifica en BD que se guardó
    let db = Database::new(&_dir.path().join("test.db")).await.unwrap();
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("mail.api_key")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let value: String = row.get("value");
    assert_eq!(value, "secreto-real-123");

    // Ahora envía la máscara exacta (12 bullets)
    let payload2 = json!({
        "mail.api_key": "••••••••••••"
    });
    let response2 = server.put("/api/admin/settings").json(&payload2).await;
    response2.assert_status_ok();

    // Verifica en BD que el valor real se conservó (NO se sobrescribió con la máscara)
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("mail.api_key")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let value: String = row.get("value");
    assert_eq!(
        value, "secreto-real-123",
        "El valor real debe conservarse, no la máscara"
    );
}

#[tokio::test]
async fn test_put_settings_transactional_all_or_nothing() {
    let (server, _dir) = create_test_server().await;

    // Payload con un setting válido y uno inválido
    let payload = json!({
        "general.site_title": "Título Válido",
        "general.posts_per_page": "no_es_numero"  // inválido
    });

    let response = server.put("/api/admin/settings").json(&payload).await;
    assert_eq!(response.status_code(), 400);

    // Verifica que NINGÚN cambio se persistió (transacción rollback)
    let db = Database::new(&_dir.path().join("test.db")).await.unwrap();
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("general.site_title")
        .fetch_optional(&db.read_pool)
        .await
        .unwrap();

    // Como la BD estaba vacía, no debe haber fila O debe tener valor por defecto
    // (depende de si populate_config inserta defaults). Lo importante es que
    // "Título Válido" NO esté en la BD.
    if let Some(row) = row {
        let value: String = row.get("value");
        assert_ne!(value, "Título Válido");
    }
}

#[tokio::test]
async fn test_test_endpoints_do_not_persist() {
    let (server, _dir) = create_test_server().await;

    // Test Matrix con credenciales de prueba
    let payload = json!({
        "homeserver": "https://matrix.example.com",
        "room_id": "!room:example.com",
        "access_token": "test_token"
    });

    let response = server
        .post("/api/admin/settings/test/matrix")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);

    // Verifica que NO se persistió nada en settings de la categoría probada
    let db = Database::new(&_dir.path().join("test.db")).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM settings WHERE category = 'matrix'")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(
        count, 0,
        "Los endpoints de test no deben persistir settings"
    );
}

#[tokio::test]
async fn test_test_matrix_real_call_structure() {
    let (server, _dir) = create_test_server().await;

    // Credenciales vacías deben fallar validación básica
    let payload = json!({
        "homeserver": "",
        "room_id": "",
        "access_token": ""
    });

    let response = server
        .post("/api/admin/settings/test/matrix")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"].is_string());
}

#[tokio::test]
async fn test_test_mail_real_call_structure() {
    let (server, _dir) = create_test_server().await;

    let payload = json!({
        "api_url": "",
        "api_key": ""
    });

    let response = server
        .post("/api/admin/settings/test/mail")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 200);
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"].is_string());
}

#[tokio::test]
async fn settings_media_rejects_zero_max_and_garbage_thumbnail_widths() {
    let (server, _dir) = create_test_server().await;

    // max_size_mb = 0  -> 400, not persisted
    let r = server
        .put("/api/admin/settings")
        .json(&serde_json::json!({"media.max_size_mb": "0"}))
        .await;
    r.assert_status(axum::http::StatusCode::BAD_REQUEST);

    // thumbnail_widths = "abc,-1,0" -> 400
    let r = server
        .put("/api/admin/settings")
        .json(&serde_json::json!({"media.thumbnail_widths": "abc,-1,0"}))
        .await;
    r.assert_status(axum::http::StatusCode::BAD_REQUEST);

    // verify values unchanged (still defaults)
    let r = server.get("/api/admin/settings").await;
    r.assert_status_ok();
    let body: serde_json::Value = r.json();
    let media = &body["categories"]["media"];
    let get_val = |k: &str| -> String {
        media
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == k)
            .and_then(|s| s["value"].as_str().map(|v| v.to_string()))
            .unwrap_or_default()
    };
    assert_eq!(
        get_val("media.max_size_mb"),
        "25",
        "must not persist 0: {body}"
    );
    assert_eq!(
        get_val("media.thumbnail_widths"),
        "320,768,1280",
        "must not persist garbage: {body}"
    );

    // valid values still accepted
    let r = server
        .put("/api/admin/settings")
        .json(&serde_json::json!({"media.max_size_mb": "7"}))
        .await;
    r.assert_status_ok();
}
