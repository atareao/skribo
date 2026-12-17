#!/usr/bin/env rust
//! Tests de caracterización (Phase 0) — Legacy Admin API
//! Captura el comportamiento ACTUAL de todos los endpoints admin.
//! Estos tests DEBEN pasar en GREEN antes de cualquier migración.

use axum_test::TestServer;
use serde_json::json;
use skribo::config::AppConfig;
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server() -> (
    TestServer,
    Arc<TempDir>,
    Database,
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
    settings
        .set_many(&[
            ("auth.setup_completed", "true", false, "auth", None),
            ("auth.session_secret", SESSION_SECRET, true, "auth", None),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
            (
                "general.site_url",
                "https://skribo.example",
                false,
                "general",
                None,
            ),
            ("general.site_title", "Skribo Test", false, "general", None),
        ])
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings.clone())
        .await
        .unwrap();
    let server = TestServer::new(router);
    (server, dir, db, settings)
}

fn auth_cookie(server: &mut TestServer, _settings: &skribo::config::settings::SettingsStore) {
    let value =
        skribo::api::auth::session_cookie_value("admin@example.com", SESSION_SECRET).unwrap();
    server.add_cookie(cookie::Cookie::new("skribo_session", value));
}

fn base_post_payload(slug: &str, post_type: &str) -> serde_json::Value {
    json!({
        "slug": slug,
        "post_type": post_type,
        "title": "Test Title",
        "summary": "Test summary",
        "content_md": "# Test\n\nContent",
        "status": "draft",
        "visibility": "public"
    })
}

#[tokio::test]
async fn legacy_admin_01_posts_crud_endpoints() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // CREATE
    let res = server
        .post("/api/admin/posts")
        .json(&base_post_payload("crud-create", "post"))
        .await;
    assert_eq!(res.status_code(), 201, "create: {}", res.text());
    let created: serde_json::Value = res.json();
    let id = created["id"].as_str().unwrap().to_string();
    assert!(uuid::Uuid::parse_str(&id).is_ok(), "id must be UUID v7");
    assert_eq!(created["slug"], "crud-create");
    assert_eq!(created["post_type"], "post");
    assert!(created["content_html"].as_str().unwrap().contains("<h1"));
    assert!(!created["content_html"]
        .as_str()
        .unwrap()
        .contains("<script"));

    // LIST (paginated)
    let res = server.get("/api/admin/posts?limit=2&offset=0").await;
    assert_eq!(res.status_code(), 200);
    let list: serde_json::Value = res.json();
    assert!(list["items"].is_array());
    assert_eq!(list["total"].as_i64().unwrap(), 1);
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["limit"], 2);
    assert_eq!(list["offset"], 0);

    // GET by ID
    let res = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(res.status_code(), 200);
    let got: serde_json::Value = res.json();
    assert_eq!(got["id"], id);
    assert_eq!(got["slug"], "crud-create");

    // UPDATE (recompiles content_html)
    let update = json!({
        "slug": "crud-create",
        "post_type": "post",
        "title": "Updated Title",
        "summary": "Updated summary",
        "content_md": "## Updated\n\n<script>bad()</script> safe",
        "status": "published",
        "visibility": "public"
    });
    let res = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&update)
        .await;
    assert_eq!(res.status_code(), 200, "update: {}", res.text());
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["title"], "Updated Title");
    assert_eq!(updated["status"], "published");
    assert!(updated["published_at"].as_str().is_some());
    let html = updated["content_html"].as_str().unwrap();
    // Markdown renderer adds heading IDs (e.g. <h2 id="updated">Updated</h2>)
    // and may wrap in TOC; check for content presence instead
    assert!(html.contains("Updated"), "html={html}");
    assert!(html.contains("<h2"), "html={html}");
    assert!(!html.contains("<script"));

    // DELETE
    let res = server.delete(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(res.status_code(), 200);

    // GET after delete -> 404
    let res = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn legacy_admin_02_posts_list_filters_post_type_and_status() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create posts of different types and statuses
    // post-draft: post type, draft status
    server
        .post("/api/admin/posts")
        .json(&base_post_payload("post-draft", "post"))
        .await;
    // post-pub: post type, published status (name implies published)
    let mut pub_post = base_post_payload("post-pub", "post");
    pub_post["status"] = json!("published");
    server.post("/api/admin/posts").json(&pub_post).await;
    let mut pub_page = base_post_payload("page-pub", "page");
    pub_page["status"] = json!("published");
    server.post("/api/admin/posts").json(&pub_page).await;
    // note-draft: note type, draft status
    let mut draft_note = base_post_payload("note-draft", "note");
    draft_note["status"] = json!("draft");
    server.post("/api/admin/posts").json(&draft_note).await;

    // Filter by post_type=post
    let res = server.get("/api/admin/posts?post_type=post").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    // post-draft + post-pub (now published) = 2 posts of type post
    assert_eq!(body["total"], 2);
    for item in body["items"].as_array().unwrap() {
        assert_eq!(item["post_type"], "post");
    }

    // Filter by status=published
    let res = server.get("/api/admin/posts?status=published").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 2);
    let slugs: Vec<String> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["slug"].as_str().unwrap().to_string())
        .collect();
    assert!(slugs.contains(&"page-pub".to_string()));
    assert!(slugs.contains(&"post-pub".to_string()));

    // Combined filter
    let res = server
        .get("/api/admin/posts?post_type=post&status=draft")
        .await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["slug"], "post-draft");
}

#[tokio::test]
async fn legacy_admin_03_posts_requires_auth() {
    let (server, _dir, _db, _settings) = create_test_server().await;
    // No auth cookie

    let res = server.get("/api/admin/posts").await;
    assert_eq!(res.status_code(), 401);

    let res = server
        .post("/api/admin/posts")
        .json(&base_post_payload("noauth", "post"))
        .await;
    assert_eq!(res.status_code(), 401);

    let res = server
        .put("/api/admin/posts/some-id")
        .json(&base_post_payload("noauth", "post"))
        .await;
    assert_eq!(res.status_code(), 401);

    let res = server.delete("/api/admin/posts/some-id").await;
    assert_eq!(res.status_code(), 401);
}

#[tokio::test]
async fn legacy_admin_04_posts_duplicate_slug_same_type_409() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res1 = server
        .post("/api/admin/posts")
        .json(&base_post_payload("dup-slug", "post"))
        .await;
    assert_eq!(res1.status_code(), 201);

    let res2 = server
        .post("/api/admin/posts")
        .json(&base_post_payload("dup-slug", "post"))
        .await;
    assert_eq!(res2.status_code(), 409, "body: {}", res2.text());
    let body: serde_json::Value = res2.json();
    assert!(body["error"].as_str().unwrap().contains("slug ya existe"));
}

#[tokio::test]
async fn legacy_admin_05_posts_put_nonexistent_404() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let missing_id = uuid::Uuid::now_v7().to_string();
    let res = server
        .put(&format!("/api/admin/posts/{missing_id}"))
        .json(&base_post_payload("no-existe", "post"))
        .await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn legacy_admin_06_redirects_crud_endpoints() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // CREATE
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/old-redirect/",
            "to_path": "/new-target/",
            "status_code": 307
        }))
        .await;
    assert_eq!(res.status_code(), 201);
    let created: serde_json::Value = res.json();
    let id = created["id"].as_str().unwrap();
    assert_eq!(created["from_path"], "/old-redirect/");
    assert_eq!(created["to_path"], "/new-target/");
    assert_eq!(created["status_code"], 307);

    // LIST
    let res = server.get("/api/admin/redirects?limit=10&offset=0").await;
    assert_eq!(res.status_code(), 200);
    let list: serde_json::Value = res.json();
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["id"], id);

    // GET
    let res = server.get(&format!("/api/admin/redirects/{id}")).await;
    assert_eq!(res.status_code(), 200);
    let got: serde_json::Value = res.json();
    assert_eq!(got["id"], id);

    // UPDATE
    let res = server
        .put(&format!("/api/admin/redirects/{id}"))
        .json(&json!({
            "from_path": "/old-redirect/",
            "to_path": "/updated-target/",
            "status_code": 308
        }))
        .await;
    assert_eq!(res.status_code(), 200);
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["to_path"], "/updated-target/");
    assert_eq!(updated["status_code"], 308);

    // DELETE
    let res = server.delete(&format!("/api/admin/redirects/{id}")).await;
    assert_eq!(res.status_code(), 200);

    // GET after delete -> 404
    let res = server.get(&format!("/api/admin/redirects/{id}")).await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn legacy_admin_07_redirects_validation_same_site_only() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // External URL rejected
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/old/",
            "to_path": "https://evil.com/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);
    let body: serde_json::Value = res.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("Destino no seguro"));

    // Protocol-relative rejected
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/old/",
            "to_path": "//evil.com/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);

    // Authority injection rejected
    for bad in ["/\\evil.com/", "/%2f%2fevil.com/", "/%252fevil.com/"] {
        let res = server
            .post("/api/admin/redirects")
            .json(&json!({
                "from_path": "/old/",
                "to_path": bad,
                "status_code": 301
            }))
            .await;
        assert_eq!(res.status_code(), 400, "bad={bad}");
    }

    // CR/LF rejected
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/old/",
            "to_path": "/new\r\n",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);

    // Valid relative paths accepted
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/old/",
            "to_path": "/foo/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 201);
}

#[tokio::test]
async fn legacy_admin_08_redirects_duplicate_from_path_409() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res1 = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/dup/",
            "to_path": "/target1/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res1.status_code(), 201);

    let res2 = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/dup/",
            "to_path": "/target2/",
            "status_code": 302
        }))
        .await;
    assert_eq!(res2.status_code(), 409);
    let body: serde_json::Value = res2.json();
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("from_path ya existe"));
}

#[tokio::test]
async fn legacy_admin_09_redirects_invalid_status_code_400() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/old/",
            "to_path": "/new/",
            "status_code": 303
        }))
        .await;
    assert_eq!(res.status_code(), 400);
    let body: serde_json::Value = res.json();
    assert!(body["error"].as_str().unwrap().contains("status_code inv"));
}

#[tokio::test]
async fn legacy_admin_10_redirects_pagination_clamping() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/clamp-old/",
            "to_path": "/clamp-new/",
            "status_code": 301
        }))
        .await;

    // limit <= 0 -> default 20
    let res = server.get("/api/admin/redirects?limit=0&offset=-3").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 20);
    assert_eq!(body["offset"], 0);

    // limit > 100 -> clamp to 100
    let res = server.get("/api/admin/redirects?limit=1000").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 100);
}

#[tokio::test]
async fn legacy_admin_11_media_upload_endpoint_exists() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Media upload endpoint exists
    let res = server.post("/api/admin/media").await;
    // May fail due to no file but endpoint exists
    assert!(
        res.status_code() == 201
            || res.status_code() == 400
            || res.status_code() == 413
            || res.status_code() == 422
    );
}

#[tokio::test]
async fn legacy_admin_12_settings_get_put() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // GET settings
    let res = server.get("/api/admin/settings").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert!(body.is_object());

    // PUT settings (non-secret)
    let res = server
        .put("/api/admin/settings")
        .json(&json!({
            "general.site_title": "New Title"
        }))
        .await;
    assert_eq!(res.status_code(), 200);

    // PUT secret (should be masked in GET)
    let res = server
        .put("/api/admin/settings")
        .json(&json!({
            "auth.session_secret": "new-secret-value"
        }))
        .await;
    assert_eq!(res.status_code(), 200);

    let res = server.get("/api/admin/settings").await;
    let body: serde_json::Value = res.json();
    // Secret should not be exposed in plain text
    let secret_val = body.get("auth.session_secret");
    assert!(
        secret_val.is_none()
            || secret_val.and_then(|v| v.as_str()).unwrap_or("") != "new-secret-value"
    );
}

#[tokio::test]
async fn legacy_admin_13_templates_crud() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // LIST templates
    let res = server.get("/api/admin/templates").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert!(body["items"].is_array(), "items should be an array");

    // CREATE template
    let res = server
        .post("/api/admin/templates")
        .json(&json!({
            "name": "test-template.html",
            "source": "<html><body>TEST {{ post.title }}</body></html>",
            "note": "Test template"
        }))
        .await;
    assert_eq!(res.status_code(), 201, "create body: {}", res.text());
    let created: serde_json::Value = res.json();
    // Real API returns template_name, not name
    assert_eq!(created["template_name"], "test-template.html");
    assert!(created["version"].is_number(), "version should be a number");

    // GET template
    let res = server.get("/api/admin/templates/test-template.html").await;
    assert_eq!(res.status_code(), 200);
    let got: serde_json::Value = res.json();
    assert_eq!(got["name"], "test-template.html");
    assert!(
        got["source"].as_str().unwrap().contains("TEST"),
        "source should contain TEST; got: {}",
        got["source"].as_str().unwrap_or("<missing>")
    );

    // UPDATE template
    let res = server
        .put("/api/admin/templates/test-template.html")
        .json(&json!({
            "source": "<html><body>UPDATED {{ post.title }}</body></html>",
            "note": "Updated"
        }))
        .await;
    assert_eq!(res.status_code(), 200);
    let updated: serde_json::Value = res.json();
    // Real API returns TemplateVersion; assert on template_name and version
    assert_eq!(updated["template_name"], "test-template.html");
    assert!(updated["version"].is_number());

    // DELETE template
    let res = server
        .delete("/api/admin/templates/test-template.html")
        .await;
    assert_eq!(res.status_code(), 200);
    let deleted: serde_json::Value = res.json();
    assert_eq!(deleted["ok"], true);

    // GET after delete -> 404
    let res = server.get("/api/admin/templates/test-template.html").await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn legacy_admin_14_search_endpoint() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create searchable posts
    for i in 1..=3 {
        let mut p = base_post_payload(&format!("search-{i}"), "post");
        p["content_md"] = json!(format!("# Search {i}\n\nContenido con termounico{i}"));
        p["status"] = json!("published");
        server.post("/api/admin/posts").json(&p).await;
    }

    // Search with query
    let res = server.get("/api/admin/search?q=termounico2").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["slug"], "search-2");
    assert!(body["items"][0]["rank"].is_number());

    // Empty query -> 400
    let res = server.get("/api/admin/search").await;
    assert_eq!(res.status_code(), 400);

    let res = server.get("/api/admin/search?q=").await;
    assert_eq!(res.status_code(), 400);

    // Invalid filters -> 400
    let res = server
        .get("/api/admin/search?q=test&post_type=noexiste")
        .await;
    assert_eq!(res.status_code(), 400);

    let res = server.get("/api/admin/search?q=test&status=noexiste").await;
    assert_eq!(res.status_code(), 400);
}

#[tokio::test]
#[ignore = "endpoint inexistente en la app; pendiente de decisión (ver PLAN/HANDOFF)"]
async fn legacy_admin_15_terms_crud() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // CREATE term
    let res = server
        .post("/api/admin/terms")
        .json(&json!({
            "slug": "test-term",
            "name": "Test Term",
            "taxonomy": "category"
        }))
        .await;
    assert_eq!(res.status_code(), 201);
    let created: serde_json::Value = res.json();
    let id = created["id"].as_str().unwrap();

    // LIST terms
    let res = server.get("/api/admin/terms").await;
    assert_eq!(res.status_code(), 200);
    let list: serde_json::Value = res.json();
    assert!(list["items"].is_array());

    // GET term
    let res = server.get(&format!("/api/admin/terms/{id}")).await;
    assert_eq!(res.status_code(), 200);

    // UPDATE term
    let res = server
        .put(&format!("/api/admin/terms/{id}"))
        .json(&json!({
            "name": "Updated Term",
            "taxonomy": "tag"
        }))
        .await;
    assert_eq!(res.status_code(), 200);

    // DELETE term
    let res = server.delete(&format!("/api/admin/terms/{id}")).await;
    assert_eq!(res.status_code(), 200);
}

#[tokio::test]
#[ignore = "endpoint inexistente en la app; pendiente de decisión (ver PLAN/HANDOFF)"]
async fn legacy_admin_16_import_endpoints_exist() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // WXR import endpoint exists (POST /api/admin/import/wxr)
    let res = server
        .post("/api/admin/import/wxr")
        .json(&json!({
            "wxr_content": "<rss></rss>"
        }))
        .await;
    // May fail due to invalid XML but endpoint exists
    assert!(res.status_code() == 200 || res.status_code() == 400 || res.status_code() == 422);

    // Persist import endpoint exists
    let res = server
        .post("/api/admin/import/persist")
        .json(&json!({
            "posts": []
        }))
        .await;
    assert!(res.status_code() == 200 || res.status_code() == 400);
}

#[tokio::test]
#[cfg(feature = "mcp")]
async fn legacy_admin_17_mcp_http_endpoint() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // MCP HTTP /mcp exists
    let res = server.get("/mcp").await;
    // Without Bearer token -> 401
    assert_eq!(res.status_code(), 401);
}
#[cfg(not(feature = "mcp"))]
#[tokio::test]
async fn legacy_admin_17_mcp_http_endpoint_no_feature() {
    // Without the mcp feature, /mcp route does not exist → 404
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);
    let res = server.get("/mcp").await;
    // Endpoint absent without the mcp feature
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn legacy_admin_18_admin_post_response_includes_1to1_meta() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create post with podcast meta
    let mut payload = base_post_payload("admin-podcast-meta", "podcast");
    payload["podcast"] = json!({
        "audio_url": "https://cdn.example/admin.mp3",
        "audio_type": "audio/mpeg",
        "duration_seconds": 1200,
        "episode_number": 10,
        "season_number": 3,
        "episode_type": "full",
        "explicit": false,
        "guid": "admin-guid-10"
    });
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();

    // Admin GET should include podcast meta
    let res = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert!(body["podcast"].is_object());
    assert_eq!(body["podcast"]["episode_number"], 10);
    assert_eq!(body["podcast"]["season_number"], 3);
    assert_eq!(body["podcast"]["guid"], "admin-guid-10");

    // Create post with software meta
    let mut payload2 = base_post_payload("admin-software-meta", "software");
    payload2["software"] = json!({
        "version": "3.0.0",
        "license": "Apache-2.0",
        "repository_url": "https://github.com/admin/software",
        "download_url": "https://example.com/admin.tar.gz",
        "changelog_md": "## 3.0.0\n\n- Major",
        "requirements_md": "Docker",
        "platform": "linux",
        "architecture": "aarch64"
    });
    let res = server.post("/api/admin/posts").json(&payload2).await;
    assert_eq!(res.status_code(), 201);
    let body2: serde_json::Value = res.json();
    let id2 = body2["id"].as_str().unwrap();

    let res = server.get(&format!("/api/admin/posts/{id2}")).await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert!(body["software"].is_object());
    assert_eq!(body["software"]["version"], "3.0.0");
    assert_eq!(body["software"]["license"], "Apache-2.0");
}
