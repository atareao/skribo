//! Tests de integración para CRUD de redirects (admin).

use axum_test::TestServer;
use serde_json::json;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn auth_cookie(server: &mut TestServer, settings: &skribo::config::settings::SettingsStore) {
    settings
        .set_many(&[
            ("auth.session_secret", SESSION_SECRET, true, "auth", None),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
        ])
        .await
        .unwrap();
    let value =
        skribo::api::auth::session_cookie_value("admin@example.com", SESSION_SECRET).unwrap();
    server.add_cookie(cookie::Cookie::new("skribo_session", value));
}

async fn create_test_server() -> (
    TestServer,
    Arc<TempDir>,
    skribo::config::settings::SettingsStore,
) {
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
    // Marcar setup completado para que el wizard no interfiera
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db, config, settings.clone()).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, settings)
}

fn sample_redirect(from_path: &str, to_path: &str, status_code: Option<i64>) -> serde_json::Value {
    let mut payload = json!({
        "from_path": from_path,
        "to_path": to_path,
    });
    if let Some(code) = status_code {
        payload["status_code"] = json!(code);
    }
    payload
}

#[tokio::test]
async fn test_create_redirect_returns_201() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old-path/", "/new-path/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());

    let body: serde_json::Value = res.json();
    assert_eq!(body["from_path"], "/old-path/");
    assert_eq!(body["to_path"], "/new-path/");
    assert_eq!(body["status_code"], 301);
    assert!(body["id"].as_str().is_some());
    assert!(body["created_at"].as_str().is_some());
    assert!(body["updated_at"].as_str().is_some());
}

#[tokio::test]
async fn test_create_redirect_defaults_to_301() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old-path-2/", "/new-path-2/", None))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());

    let body: serde_json::Value = res.json();
    assert_eq!(body["status_code"], 301);
}

#[tokio::test]
async fn test_create_redirect_rejects_external_url() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "https://evil.com/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_protocol_relative() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "//evil.com/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_authority_injection_slash() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/\\evil.com/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_authority_injection_percent_encoded() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/%2f%2fevil.com/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_double_encoded() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/%252fevil.com/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_cr_lf() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/new\r\n", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_empty_to_path() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_create_redirect_accepts_relative_same_site() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/foo/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());

    let res2 = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old2/", "/bar", Some(302)))
        .await;
    assert_eq!(res2.status_code(), 201, "body: {}", res2.text());
}

#[tokio::test]
async fn test_create_redirect_rejects_self_loop_exact() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/same/", "/same/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("Self-loop"));
}

#[tokio::test]
async fn test_create_redirect_rejects_self_loop_trailing_slash() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/same/", "/same", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("Self-loop"));
}

#[tokio::test]
async fn test_create_redirect_rejects_self_loop_case_insensitive() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/Same/", "/same/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("Self-loop"));
}

#[tokio::test]
async fn test_create_redirect_rejects_invalid_status_code() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/new/", Some(303)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("status_code inv"));
}

#[tokio::test]
async fn test_create_redirect_rejects_duplicate_from_path() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res1 = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/dup/", "/target1/", Some(301)))
        .await;
    assert_eq!(res1.status_code(), 201);

    let res2 = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/dup/", "/target2/", Some(302)))
        .await;
    assert_eq!(res2.status_code(), 409, "body: {}", res2.text());
    let body: serde_json::Value = res2.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("from_path ya existe"));
}

#[tokio::test]
async fn test_list_redirects_paginated() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    // Create 5 redirects
    for i in 1..=5 {
        server
            .post("/api/admin/redirects")
            .json(&sample_redirect(
                &format!("/old-{}/", i),
                &format!("/new-{}/", i),
                Some(301),
            ))
            .await;
    }

    // List with limit=2
    let res = server
        .get("/api/admin/redirects")
        .add_query_param("limit", "2")
        .add_query_param("offset", "0")
        .await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["total"], 5);
    assert_eq!(body["limit"], 2);
    assert_eq!(body["offset"], 0);

    // Second page
    let res = server
        .get("/api/admin/redirects")
        .add_query_param("limit", "2")
        .add_query_param("offset", "2")
        .await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["offset"], 2);
}

#[tokio::test]
async fn test_get_redirect_by_id() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/get-test/", "/target/", Some(307)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let create_body: serde_json::Value = create_res.json();
    let id = create_body["id"].as_str().unwrap();

    let res = server.get(&format!("/api/admin/redirects/{}", id)).await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["id"], id);
    assert_eq!(body["from_path"], "/get-test/");
    assert_eq!(body["to_path"], "/target/");
    assert_eq!(body["status_code"], 307);
}

#[tokio::test]
async fn test_get_redirect_not_found_returns_404() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server.get("/api/admin/redirects/non-existent-id").await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn test_update_redirect() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/update-test/", "/target1/", Some(301)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let create_body: serde_json::Value = create_res.json();
    let id = create_body["id"].as_str().unwrap();

    let res = server
        .put(&format!("/api/admin/redirects/{}", id))
        .json(&sample_redirect("/update-test/", "/target2/", Some(308)))
        .await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["to_path"], "/target2/");
    assert_eq!(body["status_code"], 308);
}

#[tokio::test]
async fn test_update_redirect_validates_to_path() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/update-test2/", "/target1/", Some(301)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let create_body: serde_json::Value = create_res.json();
    let id = create_body["id"].as_str().unwrap();

    let res = server
        .put(&format!("/api/admin/redirects/{}", id))
        .json(&sample_redirect(
            "/update-test2/",
            "https://evil.com/",
            Some(301),
        ))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));
}

#[tokio::test]
async fn test_update_redirect_validates_self_loop() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/update-test3/", "/target1/", Some(301)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let create_body: serde_json::Value = create_res.json();
    let id = create_body["id"].as_str().unwrap();

    let res = server
        .put(&format!("/api/admin/redirects/{}", id))
        .json(&sample_redirect(
            "/update-test3/",
            "/update-test3/",
            Some(301),
        ))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("Self-loop"));
}

#[tokio::test]
async fn test_update_redirect_validates_status_code() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/update-test4/", "/target1/", Some(301)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let create_body: serde_json::Value = create_res.json();
    let id = create_body["id"].as_str().unwrap();

    let res = server
        .put(&format!("/api/admin/redirects/{}", id))
        .json(&sample_redirect("/update-test4/", "/target2/", Some(999)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("status_code inv"));
}

#[tokio::test]
async fn test_delete_redirect() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/delete-test/", "/target/", Some(301)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let create_body: serde_json::Value = create_res.json();
    let id = create_body["id"].as_str().unwrap();

    let res = server.delete(&format!("/api/admin/redirects/{}", id)).await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["ok"], true);

    // Verify it's gone
    let res = server.get(&format!("/api/admin/redirects/{}", id)).await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn test_delete_redirect_not_found_returns_404() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server.delete("/api/admin/redirects/non-existent-id").await;
    assert_eq!(res.status_code(), 404);
}

// ── Unit tests for validation functions (can be run without server) ──

#[test]
fn is_safe_redirect_target_rejects_external_url() {
    use skribo::public::redirects::is_safe_redirect_target;
    assert!(!is_safe_redirect_target("https://evil.com/"));
    assert!(!is_safe_redirect_target("http://evil.com/path"));
    assert!(!is_safe_redirect_target("ftp://example.com/"));
}

#[test]
fn is_safe_redirect_target_rejects_protocol_relative() {
    use skribo::public::redirects::is_safe_redirect_target;
    assert!(!is_safe_redirect_target("//evil.com/"));
    assert!(!is_safe_redirect_target("//example.com/path"));
}

#[test]
fn is_safe_redirect_target_rejects_authority_injection() {
    use skribo::public::redirects::is_safe_redirect_target;
    assert!(!is_safe_redirect_target("/\\evil.com/"));
    assert!(!is_safe_redirect_target("/%2f%2fevil.com/"));
    assert!(!is_safe_redirect_target("/%5cevil.com/"));
    assert!(!is_safe_redirect_target("/%252fevil.com/")); // double encoded
}

#[test]
fn is_safe_redirect_target_rejects_cr_lf() {
    use skribo::public::redirects::is_safe_redirect_target;
    assert!(!is_safe_redirect_target("/path\r\n"));
    assert!(!is_safe_redirect_target("/path\r"));
    assert!(!is_safe_redirect_target("/path\n"));
    assert!(!is_safe_redirect_target("%0d%0a"));
}

#[test]
fn is_safe_redirect_target_rejects_empty() {
    use skribo::public::redirects::is_safe_redirect_target;
    assert!(!is_safe_redirect_target(""));
    assert!(!is_safe_redirect_target("   "));
}

#[test]
fn is_safe_redirect_target_accepts_relative_paths() {
    use skribo::public::redirects::is_safe_redirect_target;
    assert!(is_safe_redirect_target("/foo/"));
    assert!(is_safe_redirect_target("/bar"));
    assert!(is_safe_redirect_target("/path/to/resource"));
    assert!(is_safe_redirect_target("/"));
}

#[test]
fn is_self_loop_detects_exact_match() {
    use skribo::public::redirects::is_self_loop;
    assert!(is_self_loop("/same/", "/same/"));
    assert!(is_self_loop("/path", "/path"));
}

#[test]
fn is_self_loop_detects_trailing_slash_normalization() {
    use skribo::public::redirects::is_self_loop;
    assert!(is_self_loop("/same/", "/same"));
    assert!(is_self_loop("/same", "/same/"));
}

#[test]
fn is_self_loop_case_insensitive() {
    use skribo::public::redirects::is_self_loop;
    assert!(is_self_loop("/Same/", "/same/"));
    assert!(is_self_loop("/PATH", "/path/"));
}

#[test]
fn status_from_code_maps_valid_codes() {
    use axum::http::StatusCode;
    use skribo::public::redirects::status_from_code;
    assert_eq!(status_from_code(301), StatusCode::MOVED_PERMANENTLY);
    assert_eq!(status_from_code(302), StatusCode::FOUND);
    assert_eq!(status_from_code(307), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(status_from_code(308), StatusCode::PERMANENT_REDIRECT);
}

#[test]
fn status_from_code_defaults_to_301() {
    use axum::http::StatusCode;
    use skribo::public::redirects::status_from_code;
    assert_eq!(status_from_code(999), StatusCode::MOVED_PERMANENTLY);
    assert_eq!(status_from_code(303), StatusCode::MOVED_PERMANENTLY);
    assert_eq!(status_from_code(0), StatusCode::MOVED_PERMANENTLY);
}

#[test]
fn normalize_for_compare_adds_trailing_slash() {
    use skribo::public::redirects::normalize_for_compare;
    assert_eq!(normalize_for_compare("/path"), "/path/");
    assert_eq!(normalize_for_compare("/path/"), "/path/");
}

#[test]
fn normalize_for_compare_root_is_root() {
    use skribo::public::redirects::normalize_for_compare;
    assert_eq!(normalize_for_compare("/"), "/");
    assert_eq!(normalize_for_compare(""), "/");
}

// ── Auditoría: from_path same-site seguro (corrección alta) ──

#[tokio::test]
async fn test_create_redirect_rejects_from_path_without_slash() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("old-path/", "/new/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("from_path no es un path same-site seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_from_path_empty() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("", "/new/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("from_path no es un path same-site seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_from_path_protocol_relative() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("//evil.com/", "/new/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("from_path no es un path same-site seguro"));
}

#[tokio::test]
async fn test_create_redirect_rejects_from_path_authority_injection() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    for bad in ["/\\evil.com/", "/%2f%2fevil.com/", "/%252fevil.com/"] {
        let res = server
            .post("/api/admin/redirects")
            .json(&sample_redirect(bad, "/new/", Some(301)))
            .await;
        assert_eq!(res.status_code(), 400, "{bad} body: {}", res.text());
        let body: serde_json::Value = res.json();
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .contains("from_path no es un path same-site seguro"),
            "{bad} => {}",
            body["error"]
        );
    }
}

#[tokio::test]
async fn test_create_redirect_rejects_from_path_cr_lf_with_field_message() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/\r\n", "/new/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    let err = body["error"].as_str().unwrap();
    assert!(err.contains("from_path"), "error: {err}");
    assert!(err.contains("CR/LF"), "error: {err}");
}

#[tokio::test]
async fn test_create_redirect_cr_lf_message_identifies_to_path() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/old/", "/new\r\n", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    let err = body["error"].as_str().unwrap();
    assert!(err.contains("to_path"), "error: {err}");
    assert!(err.contains("CR/LF"), "error: {err}");
}

#[tokio::test]
async fn test_update_redirect_rejects_unsafe_from_path() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let create_res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/upd-from/", "/target/", Some(301)))
        .await;
    assert_eq!(create_res.status_code(), 201);
    let body: serde_json::Value = create_res.json();
    let id = body["id"].as_str().unwrap().to_string();

    let res = server
        .put(&format!("/api/admin/redirects/{id}"))
        .json(&sample_redirect("//evil.com/", "/target/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("from_path no es un path same-site seguro"));
}

#[tokio::test]
async fn test_update_redirect_not_found_returns_404() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .put("/api/admin/redirects/non-existent-id")
        .json(&sample_redirect("/old/", "/new/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
}

// ── Auditoría: clamp de paginación [1,100] / offset >= 0 ──

#[tokio::test]
async fn test_list_redirects_clamps_pagination() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/clamp-old/", "/clamp-new/", Some(301)))
        .await;

    // limit <= 0 -> 20, offset negativo -> 0
    let res = server
        .get("/api/admin/redirects")
        .add_query_param("limit", "0")
        .add_query_param("offset", "-3")
        .await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 20);
    assert_eq!(body["offset"], 0);

    let res = server
        .get("/api/admin/redirects")
        .add_query_param("limit", "-5")
        .await;
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 20);

    // limit > 100 -> 100 (valor efectivo reflejado)
    let res = server
        .get("/api/admin/redirects")
        .add_query_param("limit", "1000")
        .await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 100);
}

// ── Auditoría: política case-sensitivity ──
// Decisión fijada: paths case-sensitive en BD (UNIQUE) y lookup público;
// self-loop bloqueado case-insensitive siempre.

#[tokio::test]
async fn test_case_policy_origins_coexist_and_lookup_is_case_sensitive() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let upper = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/CaseA/", "/target-upper/", Some(301)))
        .await;
    assert_eq!(upper.status_code(), 201, "body: {}", upper.text());

    let lower = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/casea/", "/target-lower/", Some(301)))
        .await;
    assert_eq!(lower.status_code(), 201, "body: {}", lower.text());

    // Lookup exacto: cada variante va a su propio destino.
    let res = server.get("/CaseA/").await;
    assert_eq!(res.status_code(), 301, "body: {}", res.text());
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert_eq!(loc, "/target-upper/");

    let res = server.get("/casea/").await;
    assert_eq!(res.status_code(), 301, "body: {}", res.text());
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert_eq!(loc, "/target-lower/");

    // Variante con distinta capitalización no existe -> 404 (no lookup insensible).
    let res = server.get("/CASEA/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
}

#[tokio::test]
async fn test_case_policy_self_loop_case_insensitive_always_rejected() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/redirects")
        .json(&sample_redirect("/A/", "/a/", Some(301)))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("Self-loop"));
}

// --- RED tests for issue #90 (redirects-hits-pagination) ---

#[tokio::test]
async fn admin_api_redirects_list_returns_hits_in_items() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    // Create a redirect with explicit hits check.
    let payload = json!({
        "from_path": "/api-test/",
        "to_path": "/api-dest/",
        "status_code": 301,
    });
    let res = server.post("/api/admin/redirects").json(&payload).await;
    assert_eq!(res.status_code(), 201);

    // List and verify response structure (compat legacy intact).
    let res2 = server.get("/api/admin/redirects").await;
    assert_eq!(res2.status_code(), 200, "body: {}", res2.text());
    let body: serde_json::Value = res2.json();

    // Compat legacy: shape must be {items, total, limit, offset}
    assert!(body["items"].is_array());
    assert!(body["total"].is_number());
    assert!(body["limit"].is_number());
    assert!(body["offset"].is_number());

    // hits should appear in items (default 0)
    let first_item = &body["items"][0];
    assert!(
        first_item.get("hits").is_some(),
        "hits field must be present in API response: {first_item}"
    );
    assert_eq!(
        first_item["hits"].as_i64(),
        Some(0),
        "new redirect should have hits=0"
    );
}

#[tokio::test]
async fn admin_api_redirects_pagination_sql_only_page() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    // Create 3 redirects.
    for i in 0..3 {
        let payload = json!({
            "from_path": &format!("/from-{i}/"),
            "to_path": &format!("/to-{i}/"),
            "status_code": 301,
        });
        server.post("/api/admin/redirects").json(&payload).await;
    }

    // Request page 1 (limit=2, offset=0) -> should return 2 items.
    let res1 = server.get("/api/admin/redirects?limit=2&offset=0").await;
    assert_eq!(res1.status_code(), 200);
    let body1: serde_json::Value = res1.json();
    assert_eq!(body1["items"].as_array().unwrap().len(), 2);
    assert_eq!(body1["total"].as_i64().unwrap(), 3);

    // Request page 2 (limit=2, offset=2) -> should return 1 item.
    let res2 = server.get("/api/admin/redirects?limit=2&offset=2").await;
    assert_eq!(res2.status_code(), 200);
    let body2: serde_json::Value = res2.json();
    assert_eq!(body2["items"].as_array().unwrap().len(), 1);
    assert_eq!(body2["total"].as_i64().unwrap(), 3);

    // Legacy: limit<=0 -> 20, >100 -> 100, offset<0 -> 0
    let res0 = server.get("/api/admin/redirects?limit=0").await;
    assert_eq!(res0.status_code(), 200);
    let body0: serde_json::Value = res0.json();
    assert_eq!(
        body0["limit"].as_i64().unwrap(),
        20,
        "compat: limit=0 -> 20"
    );

    let neg = server.get("/api/admin/redirects?offset=-5").await;
    assert_eq!(neg.status_code(), 200);
    let body_neg: serde_json::Value = neg.json();
    assert_eq!(
        body_neg["offset"].as_i64().unwrap(),
        0,
        "compat: offset<0 -> 0"
    );
}
