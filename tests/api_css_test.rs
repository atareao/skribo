//! Tests de integración para la API de temas CSS versionados (modelo espejo de plantillas).
//!
//! Modelo: css_themes (tema actual) + css_theme_versions (historial).
//! Endpoints admin: GET /api/admin/css?limit&offset, POST /api/admin/css,
//! GET /api/admin/css/{name}, PUT /api/admin/css/{name}, DELETE /api/admin/css/{name},
//! GET /api/admin/css/{name}/versions, POST /api/admin/css/{name}/versions/{version}/restore,
//! POST /api/admin/css/{name}/reset, POST /api/admin/css/{name}/activate.
//! Públicos: GET /api/css/active, GET /api/css/{name}.

use axum::http::StatusCode;
use axum_test::TestServer;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server() -> (TestServer, Arc<TempDir>, Database) {
    create_test_server_with_email("admin@example.com").await
}

async fn create_test_server_with_email(admin_email: &str) -> (TestServer, Arc<TempDir>, Database) {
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
            ("auth.admin_email", admin_email, false, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
        ])
        .await
        .unwrap();
    let session =
        skribo::api::auth::session_cookie_value(admin_email, TEST_SESSION_SECRET).unwrap();
    let db_clone = db.clone();
    let router = create_router(db, config, settings).await.unwrap();
    let mut server = TestServer::new(router);
    server.add_cookie(cookie::Cookie::new("skribo_session", session));

    (server, dir, db_clone)
}

async fn create_test_server_no_auth() -> (TestServer, Arc<TempDir>, Database) {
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

    let db_for_router = db.clone();
    let router = create_router(db_for_router, config, settings)
        .await
        .unwrap();
    let server = TestServer::new(router);

    (server, dir, db)
}

// ── Validación CSS ────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_css_validate_rejects_empty() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/css")
        .json(&serde_json::json!({
            "name": "test",
            "css_content": "",
        }))
        .await;
    assert_eq!(
        response.status_code(),
        400,
        "CSS vacío debe ser 400: {}",
        response.text()
    );
}

#[tokio::test]
async fn test_css_validate_rejects_whitespace_only() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/css")
        .json(&serde_json::json!({
            "name": "test",
            "css_content": "   \n\t  ",
        }))
        .await;
    assert_eq!(
        response.status_code(),
        400,
        "Solo espacios debe ser 400: {}",
        response.text()
    );
}

#[tokio::test]
async fn test_css_validate_rejects_over_1mb() {
    let (server, _dir, _db) = create_test_server().await;

    let big_css = "a".repeat(1024 * 1024 + 1);
    let response = server
        .post("/api/admin/css")
        .json(&serde_json::json!({
            "name": "big",
            "css_content": big_css,
        }))
        .await;
    assert_eq!(
        response.status_code(),
        400,
        ">1MiB debe ser 400: {}",
        response.text()
    );
}

#[tokio::test]
async fn test_css_validate_rejects_unbalanced_braces() {
    let (server, _dir, _db) = create_test_server().await;

    for bad in ["{", "}", "{{{", "{}}", "}{", "{{color:red}"] {
        let response = server
            .post("/api/admin/css")
            .json(&serde_json::json!({
                "name": "test",
                "css_content": bad,
            }))
            .await;
        assert_eq!(
            response.status_code(),
            400,
            "Llaves no balanceadas '{}' debe ser 400: {}",
            bad,
            response.text()
        );
    }
}

#[tokio::test]
async fn test_css_validate_accepts_balanced() {
    let (server, _dir, _db) = create_test_server().await;

    let good = ".foo{color:red}.bar{background:#fff}";
    let response = server
        .post("/api/admin/css")
        .json(&serde_json::json!({
            "name": "test",
            "css_content": good,
        }))
        .await;
    assert_eq!(
        response.status_code(),
        201,
        "CSS válido debe ser 201: {}",
        response.text()
    );
}

// ── Endpoints admin ──────────────────────────────────────────────────────────

#[tokio::test]
async fn test_admin_list_css_paginated() {
    let (server, _dir, _db) = create_test_server().await;

    // Seed: solo 'global' embebido activo.
    let response = server.get("/api/admin/css?limit=10&offset=0").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert!(json["items"].is_array());
    assert_eq!(json["limit"], 10);
    assert_eq!(json["offset"], 0);
    assert_eq!(json["total"], 1, "Solo global en seed: {json}");
    let item = &json["items"][0];
    assert_eq!(item["name"], "global");
    assert_eq!(item["is_embedded"], true);
    assert_eq!(item["is_active"], true);
    assert!(item["version"].is_number());
    assert!(item["description"].is_string());
    assert!(item["updated_at"].is_string());
}

#[tokio::test]
async fn test_admin_list_css_limit_echo_is_clamped() {
    let (server, _dir, _db) = create_test_server().await;

    // limit enorme: la respuesta ecoa lo realmente servido (100), no 5000.
    let response = server.get("/api/admin/css?limit=5000&offset=0").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["limit"], 100, "limit ecoado acotado a 100: {json}");
    assert_eq!(json["total"], 1, "Solo global en seed: {json}");
    assert_eq!(json["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_admin_create_css_returns_201() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/css")
        .json(&serde_json::json!({
            "name": "mytheme",
            "css_content": ".foo{color:red}",
            "note": "Tema de prueba"
        }))
        .await;

    assert_eq!(
        response.status_code(),
        201,
        "Debe devolver 201: {}",
        response.text()
    );
    let json: serde_json::Value = response.json();
    assert_eq!(json["theme_name"], "mytheme");
    assert_eq!(json["version"], 1);
    assert_eq!(json["css_content"], ".foo{color:red}");
    assert_eq!(json["note"], "Tema de prueba");
    assert_eq!(json["created_by"], "admin@example.com");

    // El listado ahora tiene 2 items.
    let list = server.get("/api/admin/css").await;
    list.assert_status_ok();
    let list_json: serde_json::Value = list.json();
    assert_eq!(list_json["total"], 2);
}

#[tokio::test]
async fn test_admin_create_css_duplicate_is_409() {
    let (server, _dir, _db) = create_test_server().await;

    // 'global' ya existe por seed.
    let response = server
        .post("/api/admin/css")
        .json(&serde_json::json!({
            "name": "global",
            "css_content": "body{}"
        }))
        .await;
    assert_eq!(
        response.status_code(),
        409,
        "Duplicado debe ser 409: {}",
        response.text()
    );
}

#[tokio::test]
async fn test_admin_create_css_invalid_name_is_400() {
    let (server, _dir, _db) = create_test_server().await;

    for invalid in [
        "",
        " ",
        "my theme",
        "my/theme",
        "../evil",
        "UPPERCASE",
        "active",
        "foo.css",
        "a-b-",
    ] {
        let response = server
            .post("/api/admin/css")
            .json(&serde_json::json!({
                "name": invalid,
                "css_content": ".x{}"
            }))
            .await;
        assert_eq!(
            response.status_code(),
            400,
            "Nombre inválido {invalid:?} debe ser 400: {}",
            response.text()
        );
    }
}

#[tokio::test]
async fn test_admin_get_css_detail() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/admin/css/global").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["name"], "global");
    assert_eq!(json["version"], 1);
    assert_eq!(json["is_embedded"], true);
    assert_eq!(json["is_active"], true);
    assert!(json["css_content"].is_string());
    assert!(json["css_content"].as_str().unwrap().contains(":root{"));
    assert!(json["description"].is_string());
    assert!(json["updated_at"].is_string());
}

#[tokio::test]
async fn test_admin_get_css_not_found() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/admin/css/nonexistent").await;
    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_admin_put_css_bumps_version() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({
            "css_content": ".new{color:blue}",
            "note": "Actualizado"
        }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["theme_name"], "global");
    assert_eq!(json["version"], 2, "Version debe ser 2: {json}");
    assert_eq!(json["css_content"], ".new{color:blue}");
    assert_eq!(json["note"], "Actualizado");
    assert_eq!(json["created_by"], "admin@example.com");

    // Detalle refleja la v2.
    let detail = server.get("/api/admin/css/global").await;
    detail.assert_status_ok();
    let detail_json: serde_json::Value = detail.json();
    assert_eq!(detail_json["version"], 2);
    assert!(detail_json["css_content"]
        .as_str()
        .unwrap()
        .contains("color:blue"));
}

#[tokio::test]
async fn test_admin_put_css_not_found() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .put("/api/admin/css/nonexistent")
        .json(&serde_json::json!({"css_content": ".x{}"}))
        .await;
    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_admin_put_css_invalid_content_is_400() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({"css_content": "{"})) // no balanceado
        .await;
    assert_eq!(response.status_code(), 400);
}

#[tokio::test]
async fn test_admin_delete_css_embedded_is_400() {
    let (server, _dir, _db) = create_test_server().await;

    // 'global' es embebido → no se puede borrar.
    let response = server.delete("/api/admin/css/global").await;
    assert_eq!(
        response.status_code(),
        400,
        "Embedded debe ser 400: {}",
        response.text()
    );
    let json: serde_json::Value = response.json();
    assert!(json["error"].as_str().unwrap().contains("embebid"));
}

#[tokio::test]
async fn test_admin_delete_css_adhoc_ok() {
    let (server, _dir, _db) = create_test_server().await;

    // Crear ad-hoc.
    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "deleteme", "css_content": ".x{}"}))
        .await
        .assert_status(StatusCode::CREATED);

    // Borrar.
    let response = server.delete("/api/admin/css/deleteme").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], true);

    // Ya no existe.
    let get = server.get("/api/admin/css/deleteme").await;
    assert_eq!(get.status_code(), 404);
}

#[tokio::test]
async fn test_admin_delete_css_not_found() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.delete("/api/admin/css/nonexistent").await;
    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_admin_list_versions() {
    let (server, _dir, _db) = create_test_server().await;

    // v1 original, v2 via PUT.
    server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({"css_content": ".v2{color:green}", "note": "v2"}))
        .await
        .assert_status_ok();

    let response = server.get("/api/admin/css/global/versions").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    let items = json["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "Debe haber 2 versiones: {json}");
    // Orden DESC (más reciente primero).
    assert_eq!(items[0]["version"], 2);
    assert_eq!(items[0]["note"], "v2");
    assert_eq!(items[1]["version"], 1);
    assert_eq!(items[1]["note"], "original embebido");
    for item in items {
        assert!(item["id"].is_number());
        assert_eq!(item["theme_name"], "global");
        assert!(item["css_content"].is_string());
        assert!(item["created_by"].is_string());
        assert!(item["created_at"].is_string());
    }
}

#[tokio::test]
async fn test_admin_restore_version() {
    let (server, _dir, _db) = create_test_server().await;

    // v1 original, v2 via PUT.
    server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({"css_content": ".v2{color:green}", "note": "v2"}))
        .await
        .assert_status_ok();

    // Restaurar v1 → crea v3 con contenido de v1.
    let response = server
        .post("/api/admin/css/global/versions/1/restore")
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["version"], 3);
    assert_eq!(json["note"], "restaurada desde v1");
    assert!(json["css_content"].as_str().unwrap().contains(":root{"));

    // Historial ahora tiene 3 versiones.
    let hist = server.get("/api/admin/css/global/versions").await;
    let hist_json: serde_json::Value = hist.json();
    assert_eq!(hist_json["items"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn test_admin_restore_invalid_version_404() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/css/global/versions/999/restore")
        .await;
    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_admin_reset_embedded() {
    let (server, _dir, _db) = create_test_server().await;

    // Modificar global (v2).
    server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({"css_content": ".mod{color:red}"}))
        .await
        .assert_status_ok();

    // Reset → publica el original como v3.
    let response = server.post("/api/admin/css/global/reset").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["version"], 3);
    assert_eq!(json["note"], "reset al original");
    assert!(json["css_content"].as_str().unwrap().contains(":root{"));
}

#[tokio::test]
async fn test_admin_reset_adhoc_is_400() {
    let (server, _dir, _db) = create_test_server().await;

    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "adhoc", "css_content": ".x{}"}))
        .await
        .assert_status(StatusCode::CREATED);

    let response = server.post("/api/admin/css/adhoc/reset").await;
    assert_eq!(
        response.status_code(),
        400,
        "Ad-hoc reset debe ser 400: {}",
        response.text()
    );
    let json: serde_json::Value = response.json();
    assert!(json["error"]
        .as_str()
        .unwrap()
        .contains("original embebido"));
}

#[tokio::test]
async fn test_admin_activate_theme() {
    let (server, _dir, _db) = create_test_server().await;

    // Crear 'dark'.
    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "dark", "css_content": ".dark{color:#fff}"}))
        .await
        .assert_status(StatusCode::CREATED);

    // Activar 'dark'.
    let response = server.post("/api/admin/css/dark/activate").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], true);
    assert_eq!(json["name"], "dark");

    // Listado: dark activo, global inactivo.
    let list = server.get("/api/admin/css").await;
    list.assert_status_ok();
    let list_json: serde_json::Value = list.json();
    let items = list_json["items"].as_array().unwrap();
    let dark = items.iter().find(|i| i["name"] == "dark").unwrap();
    let global = items.iter().find(|i| i["name"] == "global").unwrap();
    assert_eq!(dark["is_active"], true);
    assert_eq!(global["is_active"], false);

    // Endpoint público sirve 'dark'.
    let active = server.get("/api/css/active").await;
    active.assert_status_ok();
    assert!(active.text().contains("color:#fff"));
}

#[tokio::test]
async fn test_admin_activate_not_found() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.post("/api/admin/css/nonexistent/activate").await;
    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_admin_css_requires_auth() {
    let (server, _dir, _db) = create_test_server_no_auth().await;

    let response = server.get("/api/admin/css").await;
    assert_eq!(response.status_code(), 401);
}

// ── Endpoints públicos ────────────────────────────────────────────────────────

#[tokio::test]
async fn test_public_home_uses_versioned_css_href() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/").await;
    response.assert_status_ok();

    let body = response.text();
    assert!(
        body.contains(r#"href="/api/css/active?v=1&n=global""#),
        "href versionado seed: {body:.300}"
    );
    assert!(
        !body.contains(r#"href="/static/css/main.css""#),
        "No debe enlazar CSS estático antiguo"
    );
}

#[tokio::test]
async fn test_public_css_href_changes_when_activating_other_theme() {
    let (server, _dir, _db) = create_test_server().await;

    // Seed: global v1 activo.
    let before = server.get("/").await;
    before.assert_status_ok();
    assert!(
        before
            .text()
            .contains(r#"href="/api/css/active?v=1&n=global""#),
        "href inicial global: {}",
        before.text()
    );

    // Crear y activar 'dark' v1.
    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "dark", "css_content": ".dark{}"}))
        .await
        .assert_status(StatusCode::CREATED);
    server
        .post("/api/admin/css/dark/activate")
        .await
        .assert_status_ok();

    let after = server.get("/").await;
    after.assert_status_ok();
    assert!(
        after
            .text()
            .contains(r#"href="/api/css/active?v=1&n=dark""#),
        "href cambia a dark (misma versión): {}",
        after.text()
    );
}

#[tokio::test]
async fn test_get_active_css_returns_css_with_headers() {
    let (server, _dir, _db) = create_test_server().await;

    // Con query versionada (?v=) → immutable.
    let response = server.get("/api/css/active?v=1&n=global").await;
    response.assert_status_ok();

    let headers = response.headers();
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(ct.contains("text/css"));

    let cc = headers
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(cc.contains("public"));
    assert!(cc.contains("max-age=31536000"));
    assert!(cc.contains("immutable"));

    let etag = headers.get("etag").and_then(|v| v.to_str().ok()).unwrap();
    assert!(!etag.is_empty());
    assert!(etag.starts_with("\"css-global-v1\"") || etag.starts_with("\"css-global-v"));

    let lm = headers
        .get("last-modified")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(!lm.is_empty());
    assert!(
        httpdate::parse_http_date(lm).is_ok(),
        "Last-Modified IMF-fixdate: {lm}"
    );
    assert!(lm.ends_with("GMT"));

    let body = response.text();
    assert!(
        body.contains(":root{"),
        "CSS activo contiene :root{{: {body:.50}..."
    );

    // Sin query versionada → no-cache (evita stale al cambiar tema activo).
    let no_q = server.get("/api/css/active").await;
    no_q.assert_status_ok();
    let cc2 = no_q
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert_eq!(cc2, "no-cache");
}

#[tokio::test]
async fn test_get_active_css_304_on_if_none_match() {
    let (server, _dir, _db) = create_test_server().await;

    let first = server.get("/api/css/active").await;
    first.assert_status_ok();
    let etag = first
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();

    let response = server
        .get("/api/css/active")
        .add_header("If-None-Match", etag.as_str())
        .await;
    assert_eq!(response.status_code(), 304);
    assert!(response.text().is_empty());
}

#[tokio::test]
async fn test_get_active_css_fallback_when_no_active() {
    let (server, _dir, db) = create_test_server().await;

    // Desactiva todos.
    sqlx::query("UPDATE css_themes SET is_active = 0 WHERE 1=1")
        .execute(&db.write_pool)
        .await
        .unwrap();

    let response = server.get("/api/css/active").await;
    response.assert_status_ok();

    let cc = response
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(cc.contains("max-age=300"));
    assert!(!cc.contains("immutable"));

    let body = response.text();
    assert!(body.contains(":root{"), "Fallback embebido");
}

#[tokio::test]
async fn test_get_css_by_name_returns_css() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/css/global").await;
    response.assert_status_ok();

    let headers = response.headers();
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(ct.contains("text/css"));

    let body = response.text();
    assert!(body.contains(":root{"));
}

#[tokio::test]
async fn test_get_css_by_name_not_found() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/css/nonexistent").await;
    assert_eq!(response.status_code(), 404);
    let json: serde_json::Value = response.json();
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("tema CSS no encontrado: nonexistent"),
        "404 unificado vía AppError::NotFound: {json}"
    );
}

#[tokio::test]
async fn test_get_css_active_not_shadowed_by_param() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/css/active").await;
    response.assert_status_ok();
    let body = response.text();
    assert!(
        body.contains(":root{"),
        "GET /api/css/active resuelve ruta estática"
    );
}

#[tokio::test]
async fn test_css_last_modified_is_http_date() {
    let (server, _dir, _db) = create_test_server().await;

    for path in ["/api/css/active", "/api/css/global"] {
        let response = server.get(path).await;
        response.assert_status_ok();
        let lm = response
            .headers()
            .get("last-modified")
            .and_then(|v| v.to_str().ok())
            .unwrap();
        assert!(
            httpdate::parse_http_date(lm).is_ok(),
            "IMF-fixdate en {path}: {lm}"
        );
        assert!(lm.ends_with("GMT"));
    }
}

#[tokio::test]
async fn test_etag_rotates_after_put() {
    let (server, _dir, _db) = create_test_server().await;

    let first = server.get("/api/css/active").await;
    first.assert_status_ok();
    let old_etag = first
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();

    server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({"css_content": ".new{color:purple}"}))
        .await
        .assert_status_ok();

    let reval = server
        .get("/api/css/active")
        .add_header("If-None-Match", old_etag.as_str())
        .await;
    assert_eq!(reval.status_code(), 200, "ETag antiguo no valida tras PUT");
    assert!(reval.text().contains("color:purple"));

    let new_etag = reval
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    let fresh = server
        .get("/api/css/active")
        .add_header("If-None-Match", new_etag.as_str())
        .await;
    assert_eq!(fresh.status_code(), 304);
}

#[tokio::test]
async fn test_seed_global_matches_fallback_css() {
    let (_server, _dir, db) = create_test_server().await;

    let seed: String = sqlx::query_scalar(
        "SELECT css_content FROM css_theme_versions WHERE theme_name = 'global' AND version = 1",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    // FALLBACK_CSS incluye el newline final del fichero; el seed no.
    assert_eq!(
        seed.trim_end_matches('\n'),
        skribo::css::FALLBACK_CSS.trim_end_matches('\n'),
        "Seed v1 == FALLBACK_CSS (static/css/main.css)"
    );
}

#[tokio::test]
async fn test_db_enforces_single_active_css_row() {
    let (_server, _dir, db) = create_test_server().await;

    // Crear 'dark'.
    sqlx::query("INSERT INTO css_theme_versions (theme_name, version, css_content, note, created_by) VALUES ('dark', 1, '.x{}', 't', 'u')")
        .execute(&db.write_pool).await.unwrap();
    sqlx::query("INSERT INTO css_themes (name, current_version_id, is_active, is_embedded) SELECT 'dark', id, 0, 0 FROM css_theme_versions WHERE theme_name='dark' AND version=1")
        .execute(&db.write_pool).await.unwrap();

    // Intentar activar 'dark' a mano → índice único parcial debe fallar.
    let result = sqlx::query("UPDATE css_themes SET is_active = 1 WHERE name = 'dark'")
        .execute(&db.write_pool)
        .await;
    assert!(result.is_err(), "Índice único parcial impide dos activos");
}

// ── Auditoría: created_by real, atomicidad de activate/delete/publish ────────

#[tokio::test]
async fn test_created_by_uses_session_email_not_hardcoded() {
    let (server, _dir, _db) = create_test_server_with_email("boss@skribo.test").await;

    let created = server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "branded", "css_content": ".b{}"}))
        .await;
    created.assert_status(StatusCode::CREATED);
    let json: serde_json::Value = created.json();
    assert_eq!(json["created_by"], "boss@skribo.test", "create: {json}");

    let put = server
        .put("/api/admin/css/branded")
        .json(&serde_json::json!({"css_content": ".b2{}"}))
        .await;
    put.assert_status_ok();
    let json: serde_json::Value = put.json();
    assert_eq!(json["created_by"], "boss@skribo.test", "put: {json}");

    let restore = server
        .post("/api/admin/css/branded/versions/1/restore")
        .await;
    restore.assert_status_ok();
    let json: serde_json::Value = restore.json();
    assert_eq!(json["created_by"], "boss@skribo.test", "restore: {json}");

    let reset = server.post("/api/admin/css/global/reset").await;
    reset.assert_status_ok();
    let json: serde_json::Value = reset.json();
    assert_eq!(json["created_by"], "boss@skribo.test", "reset: {json}");
}

#[tokio::test]
async fn test_activate_missing_row_in_tx_does_not_leave_zero_active() {
    let (server, _dir, db) = create_test_server().await;

    // 'dark' activo (global inactivo).
    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "dark", "css_content": ".dark{}"}))
        .await
        .assert_status(StatusCode::CREATED);
    server
        .post("/api/admin/css/dark/activate")
        .await
        .assert_status_ok();

    // La fila de 'global' desaparece (p. ej. borrada entre el check externo
    // y la tx de activación): activar 'global' debe ser 404 y NO commitear
    // la desactivación de 'dark'.
    sqlx::query("DELETE FROM css_themes WHERE name = 'global'")
        .execute(&db.write_pool)
        .await
        .unwrap();

    let response = server.post("/api/admin/css/global/activate").await;
    assert_eq!(
        response.status_code(),
        404,
        "Activar un tema sin fila en BD debe ser 404: {}",
        response.text()
    );

    // 'dark' sigue siendo el único activo (rollback, no 0 activos).
    let list = server.get("/api/admin/css").await;
    list.assert_status_ok();
    let list_json: serde_json::Value = list.json();
    let items = list_json["items"].as_array().unwrap();
    let dark = items.iter().find(|i| i["name"] == "dark").unwrap();
    assert_eq!(dark["is_active"], true, "dark sigue activo: {list_json}");
}

#[tokio::test]
async fn test_admin_delete_active_theme_is_rejected() {
    let (server, _dir, _db) = create_test_server().await;

    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "dark", "css_content": ".dark{}"}))
        .await
        .assert_status(StatusCode::CREATED);
    server
        .post("/api/admin/css/dark/activate")
        .await
        .assert_status_ok();

    let response = server.delete("/api/admin/css/dark").await;
    assert_eq!(
        response.status_code(),
        409,
        "Borrar el tema activo debe ser 409: {}",
        response.text()
    );
    let json: serde_json::Value = response.json();
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("activa otro tema"),
        "Mensaje claro: {json}"
    );

    // Sigue existiendo y activo.
    let detail = server.get("/api/admin/css/dark").await;
    detail.assert_status_ok();
    let detail_json: serde_json::Value = detail.json();
    assert_eq!(detail_json["is_active"], true);
}

#[tokio::test]
async fn test_publish_version_recreates_global_as_embedded() {
    let (server, _dir, db) = create_test_server().await;

    // La fila de 'global' falta y se "repara" por PUT: debe recrearse con
    // is_embedded=1, nunca degradada a custom (is_embedded=0).
    sqlx::query("DELETE FROM css_themes WHERE name = 'global'")
        .execute(&db.write_pool)
        .await
        .unwrap();

    let response = server
        .put("/api/admin/css/global")
        .json(&serde_json::json!({"css_content": ".repair{}"}))
        .await;
    response.assert_status_ok();

    let is_embedded: i64 =
        sqlx::query_scalar("SELECT is_embedded FROM css_themes WHERE name = 'global'")
            .fetch_one(&db.write_pool)
            .await
            .unwrap();
    assert_eq!(is_embedded, 1, "global recreado como embebido");
}

#[tokio::test]
async fn test_publish_after_delete_does_not_resurrect_theme() {
    let (server, _dir, _db) = create_test_server().await;

    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "ghost", "css_content": ".g{}"}))
        .await
        .assert_status(StatusCode::CREATED);
    server
        .delete("/api/admin/css/ghost")
        .await
        .assert_status_ok();

    let response = server
        .put("/api/admin/css/ghost")
        .json(&serde_json::json!({"css_content": ".zombie{}"}))
        .await;
    assert_eq!(response.status_code(), 404, "PUT sobre borrado: 404");

    let detail = server.get("/api/admin/css/ghost").await;
    assert_eq!(detail.status_code(), 404, "No resucita tras DELETE");

    let list = server.get("/api/admin/css").await;
    list.assert_status_ok();
    let list_json: serde_json::Value = list.json();
    assert_eq!(list_json["total"], 1, "Solo queda global: {list_json}");
}

#[tokio::test]
async fn test_list_themes_clamps_limit_to_max() {
    let (_server, _dir, db) = create_test_server().await;

    // 105 temas ad-hoc insertados directamente (global ya existe por seed).
    for i in 0..105 {
        let name = format!("theme-{i:03}");
        sqlx::query(
            "INSERT INTO css_theme_versions (theme_name, version, css_content) VALUES (?, 1, '.x{}')",
        )
        .bind(&name)
        .execute(&db.write_pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO css_themes (name, current_version_id, is_active, is_embedded) \
             SELECT ?, id, 0, 0 FROM css_theme_versions WHERE theme_name = ? AND version = 1",
        )
        .bind(&name)
        .bind(&name)
        .execute(&db.write_pool)
        .await
        .unwrap();
    }

    let (items, total) = skribo::css::list_themes(&db.read_pool, 5000, 0)
        .await
        .unwrap();
    assert_eq!(total, 106);
    assert_eq!(items.len(), 100, "limit se acota a MAX_LIMIT=100, no 5000");
}

#[tokio::test]
async fn test_admin_get_css_detail_includes_embedded_source() {
    let (server, _dir, _db) = create_test_server().await;

    // Tema embebido: embedded_source == FALLBACK_CSS (original en binario).
    let response = server.get("/api/admin/css/global").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(
        json["embedded_source"].as_str(),
        Some(skribo::css::FALLBACK_CSS),
        "global expone su original embebido: {json}"
    );

    // Tema ad-hoc: sin original → null.
    server
        .post("/api/admin/css")
        .json(&serde_json::json!({"name": "plain", "css_content": ".p{}"}))
        .await
        .assert_status(StatusCode::CREATED);
    let response = server.get("/api/admin/css/plain").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert!(
        json["embedded_source"].is_null(),
        "ad-hoc sin original embebido: {json}"
    );
}
