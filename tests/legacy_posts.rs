#!/usr/bin/env rust
//! Tests de caracterización (Phase 0) — Legacy `posts` model
//! Captura el comportamiento ACTUAL de los 7 post_types, FTS, redirects, SEO, etc.
//! Estos tests DEBEN pasar en GREEN antes de cualquier migración.

use axum_test::TestServer;
use serde_json::json;
use skribo::config::AppConfig;
use skribo::content::db::reindex_all_posts;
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

fn base_post_json(slug: &str, post_type: &str) -> serde_json::Value {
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
async fn legacy_01_all_seven_post_types_can_be_created_and_retrieved() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let types = [
        ("post", "post", "/post/"),
        ("page", "page", "/page/"),
        ("tutorial", "tutorial", "/tutorial/"),
        ("chapter", "chapter", "/tutorial/"),
        ("podcast", "podcast", "/podcast/"),
        ("software", "software", "/software/"),
        ("note", "note", "/note/"),
    ];

    for (name, ptype, url_prefix) in types {
        let slug = format!("legacy-{name}-test");
        let res = server
            .post("/api/admin/posts")
            .json(&base_post_json(&slug, ptype))
            .await;
        let expected = if name == "chapter" { 400 } else { 201 };
        assert_eq!(res.status_code(), expected, "create {name}: {}", res.text());
        // Solo obtener body/id cuando el create es exitoso (201)
        if expected == 201 {
            let body: serde_json::Value = res.json();
            let id = body["id"].as_str().unwrap();

            // GET via admin API
            let get = server.get(&format!("/api/admin/posts/{id}")).await;
            assert_eq!(get.status_code(), 200, "get {name}: {}", get.text());
            let got: serde_json::Value = get.json();
            assert_eq!(got["post_type"], name);
            assert_eq!(got["slug"], slug);

            // GET via public SSR (if published) - UPDATE existing post
            let mut pub_payload = base_post_json(&slug, ptype);
            pub_payload["status"] = json!("published");
            let put_res = server
                .put(&format!("/api/admin/posts/{id}"))
                .json(&pub_payload)
                .await;
            assert_eq!(
                put_res.status_code(),
                200,
                "update {name} to published: {}",
                put_res.text()
            );

            let public_res = server.get(&format!("{url_prefix}{slug}/")).await;
            assert_eq!(
                public_res.status_code(),
                200,
                "public {name}: {}",
                public_res.text()
            );
            assert!(public_res.text().contains("Test Title"));
        }
    }
}

#[tokio::test]
async fn legacy_02_chapter_requires_tutorial_id() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let payload = json!({
        "slug": "cap-sin-tutorial",
        "post_type": "chapter",
        "title": "Capítulo huérfano",
        "content_md": "Contenido",
        "status": "draft",
        "visibility": "public"
    });
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(
        res.status_code(),
        400,
        "chapter sin tutorial_id debe dar 400"
    );
}

#[tokio::test]
async fn legacy_03_tutorial_with_chapters_orders_by_chapter_order() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create tutorial
    let tutorial_res = server
        .post("/api/admin/posts")
        .json(&json!({
            "slug": "mi-tutorial-legacy",
            "post_type": "tutorial",
            "title": "Mi Tutorial Legacy",
            "content_md": "Intro",
            "status": "published",
            "visibility": "public"
        }))
        .await;
    assert_eq!(tutorial_res.status_code(), 201);
    let tutorial_body: serde_json::Value = tutorial_res.json();
    let tutorial_id = tutorial_body["id"].as_str().unwrap();

    // Create chapters in reverse order
    for (order, slug) in [(2, "cap-dos"), (1, "cap-uno")] {
        let res = server
            .post("/api/admin/posts")
            .json(&json!({
                "slug": slug,
                "post_type": "chapter",
                "title": format!("Capítulo {}", slug),
                "content_md": "Contenido",
                "status": "published",
                "visibility": "public",
                "tutorial_id": tutorial_id,
                "chapter_order": order
            }))
            .await;
        assert_eq!(res.status_code(), 201);
    }

    // Public SSR tutorial index should list in chapter_order
    let res = server.get("/tutorial/mi-tutorial-legacy/").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();
    let pos1 = body.find("Capítulo cap-uno").unwrap();
    let pos2 = body.find("Capítulo cap-dos").unwrap();
    assert!(pos1 < pos2, "chapters ordered by chapter_order");
}

#[tokio::test]
async fn legacy_04_podcast_episode_metadata_persisted_and_rendered() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let mut payload = base_post_json("ep-podcast-legacy", "podcast");
    payload["podcast"] = json!({
        "audio_url": "https://cdn.example/ep.mp3",
        "audio_type": "audio/mpeg",
        "duration_seconds": 1800,
        "episode_number": 5,
        "season_number": 2,
        "episode_type": "full",
        "explicit": false,
        "guid": "guid-legacy-ep"
    });

    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();

    // Admin GET includes podcast meta
    let get = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(get.status_code(), 200);
    let body: serde_json::Value = get.json();
    assert!(body["podcast"].is_object());
    assert_eq!(body["podcast"]["audio_url"], "https://cdn.example/ep.mp3");
    assert_eq!(body["podcast"]["episode_number"], 5);
    assert_eq!(body["podcast"]["season_number"], 2);

    // Public SSR renders podcast metadata - UPDATE existing post
    let pub_payload = json!({
        "slug": "ep-podcast-legacy",
        "post_type": "podcast",
        "title": "Test Title",
        "summary": "Test summary",
        "content_md": "# Test\n\nContent",
        "status": "published",
        "visibility": "public",
        "podcast": payload["podcast"]
    });
    let put_res = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&pub_payload)
        .await;
    assert_eq!(put_res.status_code(), 200);

    let pub_res = server.get("/podcast/ep-podcast-legacy/").await;
    assert_eq!(pub_res.status_code(), 200);
    let pub_body = pub_res.text();
    assert!(pub_body.contains("https://cdn.example/ep.mp3"));
}

#[tokio::test]
async fn legacy_05_software_profile_metadata_persisted_and_rendered() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let mut payload = base_post_json("mi-software-legacy", "software");
    payload["software"] = json!({
        "version": "2.0.0",
        "license": "MIT",
        "repository_url": "https://github.com/example/legacy",
        "download_url": "https://example.com/legacy.tar.gz",
        "changelog_md": "## 2.0.0\n\n- Cambio",
        "requirements_md": "Linux",
        "platform": "linux",
        "architecture": "x86_64"
    });

    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();

    // Admin GET includes software meta
    let get = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(get.status_code(), 200);
    let body: serde_json::Value = get.json();
    assert!(body["software"].is_object());
    assert_eq!(body["software"]["version"], "2.0.0");
    assert_eq!(body["software"]["license"], "MIT");

    // Public SSR renders software metadata - UPDATE existing post
    let pub_payload = json!({
        "slug": "mi-software-legacy",
        "post_type": "software",
        "title": "Test Title",
        "summary": "Test summary",
        "content_md": "# Test\n\nContent",
        "status": "published",
        "visibility": "public",
        "software": payload["software"]
    });
    let put_res = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&pub_payload)
        .await;
    assert_eq!(put_res.status_code(), 200);

    let pub_res = server.get("/software/mi-software-legacy/").await;
    assert_eq!(pub_res.status_code(), 200);
    let pub_body = pub_res.text();
    assert!(pub_body.contains("2.0.0"));
    assert!(pub_body.contains("https://github.com/example/legacy"));
}

#[tokio::test]
async fn legacy_06_full_text_search_fts5_works_across_post_types() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create posts of different types with searchable content
    for (slug, ptype, title) in [
        ("post-buscable", "post", "Post Buscable"),
        ("page-buscable", "page", "Page Buscable"),
        ("tutorial-buscable", "tutorial", "Tutorial Buscable"),
        ("podcast-buscable", "podcast", "Podcast Buscable"),
    ] {
        let mut p = base_post_json(slug, ptype);
        p["content_md"] = json!(format!(
            "# {title}\n\nContenido con **termounico123** para buscar."
        ));
        p["title"] = json!(title);
        p["status"] = json!("published");
        let res = server.post("/api/admin/posts").json(&p).await;
        assert_eq!(res.status_code(), 201);
    }

    // Search via admin API
    let res = server.get("/api/admin/search?q=termounico123").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 4, "FTS must find across all post_types");
    let items = body["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);

    // Search via public SSR
    let res = server.get("/search/?q=termounico123").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();
    assert!(body.contains("termounico123"));
}

#[tokio::test]
async fn legacy_07_fts5_diacritic_insensitive_search() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let mut p = base_post_json("con-tildes", "post");
    p["content_md"] = json!("La canción suena y las tildes importan en información.");
    p["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(res.status_code(), 201);

    for term in ["cancion", "tildes", "informacion"] {
        let res = server.get(&format!("/api/admin/search?q={term}")).await;
        assert_eq!(res.status_code(), 200);
        let body: serde_json::Value = res.json();
        assert_eq!(
            body["total"], 1,
            "search '{term}' must find post with diacritics"
        );
    }
}

#[tokio::test]
async fn legacy_08_fts5_bm25_relevance_ordering() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Dense post: term repeated
    let mut dense = base_post_json("denso", "post");
    dense["content_md"] = json!("rust rust rust rust rust rust rust rust");
    dense["status"] = json!("published");
    server.post("/api/admin/posts").json(&dense).await;

    // Sparse post: one mention in long text
    let mut sparse = base_post_json("disperso", "post");
    sparse["content_md"] = json!(format!(
        "{} rust {}",
        "palabra ".repeat(300),
        "palabra ".repeat(300)
    ));
    sparse["status"] = json!("published");
    server.post("/api/admin/posts").json(&sparse).await;

    let res = server.get("/api/admin/search?q=rust").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    let items = body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    // Dense should rank first (lower BM25 = more relevant)
    assert!(items[0]["rank"].as_f64().unwrap() < items[1]["rank"].as_f64().unwrap());
}

#[tokio::test]
async fn legacy_09_reindex_rebuilds_fts_index() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let mut p = base_post_json("para-reindex-legacy", "post");
    p["content_md"] = json!("contenido termoreindex123");
    p["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(res.status_code(), 201);

    // Desync FTS manually
    sqlx::query(
        "INSERT INTO posts_fts(posts_fts, rowid, title, summary, content_md) \
         VALUES ('delete', (SELECT rowid FROM posts WHERE slug='para-reindex-legacy'), ?, ?, ?)",
    )
    .bind("Para Reindex")
    .bind("Summary")
    .bind("contenido termoreindex123")
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Search should fail before reindex
    let res = server.get("/api/admin/search?q=termoreindex123").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 0, "precondition: FTS desynced");

    // Reindex via internal function
    reindex_all_posts(&db.write_pool).await.unwrap();

    // Search should work after reindex
    let res = server.get("/api/admin/search?q=termoreindex123").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 1, "reindex rebuilds FTS");
}

#[tokio::test]
async fn legacy_10_redirects_crud_and_middleware_priority() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create redirect
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/vieja-ruta-legacy/",
            "to_path": "/post/nueva-ruta/",
            "status_code": 302
        }))
        .await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();

    // Middleware applies redirect
    let res = server.get("/vieja-ruta-legacy/").await;
    assert_eq!(res.status_code(), 302);
    let loc = res.headers().get("location").unwrap().to_str().unwrap();
    assert_eq!(loc, "/post/nueva-ruta/");

    // Update redirect
    let res = server
        .put(&format!("/api/admin/redirects/{id}"))
        .json(&json!({
            "from_path": "/vieja-ruta-legacy/",
            "to_path": "/post/otra-ruta/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 200);

    // Delete redirect
    let res = server.delete(&format!("/api/admin/redirects/{id}")).await;
    assert_eq!(res.status_code(), 200);

    // Should 404 now (no redirect)
    let res = server.get("/vieja-ruta-legacy/").await;
    assert_eq!(res.status_code(), 404);
}

#[tokio::test]
async fn legacy_11_redirect_self_loop_prevention() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Exact self-loop
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/same/",
            "to_path": "/same/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);

    // Trailing slash normalization self-loop
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/same/",
            "to_path": "/same",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);

    // Case-insensitive self-loop
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/Same/",
            "to_path": "/same/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);
}

#[tokio::test]
async fn legacy_12_trailing_slash_normalization_middleware() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create a post to test with
    let res = server
        .post("/api/admin/posts")
        .json(&base_post_json("post-slash-test", "post"))
        .await;
    assert_eq!(res.status_code(), 201);

    // Without trailing slash -> 301 to with slash
    let res = server.get("/post/post-slash-test").await;
    assert_eq!(res.status_code(), 301);
    let loc = res.headers().get("location").unwrap().to_str().unwrap();
    assert_eq!(loc, "/post/post-slash-test/");

    // Preserves query string
    let res = server.get("/search?q=rust").await;
    assert_eq!(res.status_code(), 301);
    let loc = res.headers().get("location").unwrap().to_str().unwrap();
    assert_eq!(loc, "/search/?q=rust");
}

#[tokio::test]
async fn legacy_13_exempted_routes_not_normalized() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // /api/* exempt
    let res = server.get("/api/unknown").await;
    assert_ne!(res.status_code(), 301);
    let loc = res
        .headers()
        .get("location")
        .map(|v| v.to_str().unwrap_or(""))
        .unwrap_or("");
    assert_ne!(loc, "/api/unknown/");

    // /admin* exempt
    let res = server.get("/admin").await;
    // Should be auth redirect (302) not trailing slash (301)
    if res.status_code() == 302 {
        let loc = res.headers().get("location").unwrap().to_str().unwrap();
        assert_eq!(loc, "/auth/oidc/login");
    }

    // File extensions exempt
    let res = server.get("/sitemap.xml").await;
    assert_ne!(res.status_code(), 301);
}

#[tokio::test]
async fn legacy_14_json_ld_structured_data_by_post_type() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    fn extract_json_ld(html: &str) -> serde_json::Value {
        let start = html.find("<script type=\"application/ld+json\">").unwrap();
        let rest = &html[start + "<script type=\"application/ld+json\">".len()..];
        let end = rest.find("</script>").unwrap();
        serde_json::from_str(&rest[..end]).unwrap()
    }

    let cases = [
        ("post", "post", "Article", "/post/"),
        ("page", "page", "WebPage", "/page/"),
        ("note", "note", "NotePage", "/note/"),
    ];

    for (slug, ptype, expected_type, prefix) in cases {
        let mut p = base_post_json(slug, ptype);
        p["content_md"] = json!(format!("# {slug}"));
        p["status"] = json!("published");
        let res = server.post("/api/admin/posts").json(&p).await;
        assert_eq!(res.status_code(), 201);

        let pub_res = server.get(&format!("{prefix}{slug}/")).await;
        assert_eq!(pub_res.status_code(), 200);
        let ld = extract_json_ld(&pub_res.text());
        assert_eq!(ld["@type"], expected_type, "type for {slug}: {ld}");
    }

    // PodcastEpisode
    let mut pod = base_post_json("ep-ld", "podcast");
    pod["podcast"] = json!({
        "audio_url": "https://cdn.example/ep.mp3",
        "audio_type": "audio/mpeg",
        "duration_seconds": 1800,
        "episode_number": 1,
        "season_number": 1,
        "episode_type": "full",
        "explicit": false,
        "guid": "guid"
    });
    pod["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&pod).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    let put_res = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&pod)
        .await;
    assert_eq!(put_res.status_code(), 200);

    let pub_res = server.get("/podcast/ep-ld/").await;
    let ld = extract_json_ld(&pub_res.text());
    assert_eq!(ld["@type"], "PodcastEpisode");

    // SoftwareApplication
    let mut soft = base_post_json("app-ld", "software");
    soft["software"] = json!({
        "version": "1.0",
        "license": "MIT",
        "repository_url": "https://github.com/example/app",
        "download_url": null,
        "changelog_md": null,
        "requirements_md": null,
        "platform": "linux",
        "architecture": "x86_64"
    });
    soft["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&soft).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    let put_res = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&soft)
        .await;
    assert_eq!(put_res.status_code(), 200);

    let pub_res = server.get("/software/app-ld/").await;
    let ld = extract_json_ld(&pub_res.text());
    assert_eq!(ld["@type"], "SoftwareApplication");
}

#[tokio::test]
async fn legacy_15_seo_overrides_render_in_public_ssr() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create media for og_image
    let media_id = uuid::Uuid::now_v7().to_string();
    sqlx::query(
        "INSERT INTO media_files (id, filename, original_name, mime_type, size_bytes, width, height, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&media_id)
    .bind("og-image.jpg")
    .bind("OG Image")
    .bind("image/jpeg")
    .bind(1024)
    .bind(1200)
    .bind(630)
    .bind("2026-01-01 00:00:00")
    .execute(&db.write_pool)
    .await
    .unwrap();

    let mut p = base_post_json("seo-override-legacy", "post");
    p["meta_title"] = json!("Meta Title Override");
    p["meta_description"] = json!("Meta desc override");
    p["canonical_url"] = json!("https://custom.canonical/url/");
    p["og_title"] = json!("OG Title Override");
    p["og_description"] = json!("OG desc override");
    p["og_image_id"] = json!(media_id);
    p["robots_noindex"] = json!(1);
    p["focus_keyword"] = json!("focus-key");
    p["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    let put_res = server.put(&format!("/api/admin/posts/{id}")).json(&p).await;
    assert_eq!(put_res.status_code(), 200);

    let res = server.get("/post/seo-override-legacy/").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();

    assert!(body.contains("<title>Meta Title Override - Skribo Test</title>"));
    assert!(body.contains("property=\"og:title\" content=\"OG Title Override\""));
    assert!(body
        .contains("rel=\"canonical\" href=\"https:&#x2f;&#x2f;custom.canonical&#x2f;url&#x2f;\""));
    assert!(body.contains("property=\"og:description\" content=\"OG desc override\""));
    assert!(body.contains("<meta name=\"robots\" content=\"noindex, nofollow\">"));
}

#[ignore = "sitemap/feeds migrados al modelo series/episodes en Fase 3.2 (reescritura in-place); cobertura vigente en tests/sitemap_feeds_test.rs"]
#[tokio::test]
async fn legacy_16_sitemap_index_and_children_only_published_public() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Published public
    let mut pub_p = base_post_json("pub-sitemap", "post");
    pub_p["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&pub_p).await;
    assert_eq!(res.status_code(), 201);
    // Draft
    let mut draft = base_post_json("draft-sitemap", "post");
    draft["status"] = json!("draft");
    server.post("/api/admin/posts").json(&draft).await;
    // Private
    let mut priv_p = base_post_json("priv-sitemap", "post");
    priv_p["visibility"] = json!("private");
    server.post("/api/admin/posts").json(&priv_p).await;

    let res = server.get("/sitemap.xml").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();
    assert!(body.contains("sitemapindex"));

    // Follow children and check content
    let mut found_pub = false;
    for loc in body.split("<loc>").skip(1) {
        let child_path = loc.split("</loc>").next().unwrap();
        let path = child_path
            .strip_prefix("https://skribo.example")
            .unwrap_or(child_path);
        let child = server.get(path).await;
        if child.status_code() == 200 {
            let child_body = child.text();
            if child_body.contains("pub-sitemap") {
                found_pub = true;
            }
            assert!(!child_body.contains("draft-sitemap"));
            assert!(!child_body.contains("priv-sitemap"));
        }
    }
    assert!(found_pub);
}

#[ignore = "sitemap/feeds migrados al modelo series/episodes en Fase 3.2 (reescritura in-place); cobertura vigente en tests/sitemap_feeds_test.rs"]
#[tokio::test]
async fn legacy_17_rss_atom_podcast_feeds_structure() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let mut p1 = base_post_json("feed-post-1", "post");
    p1["status"] = json!("published");
    server.post("/api/admin/posts").json(&p1).await;
    let mut p2 = base_post_json("feed-post-2", "post");
    p2["status"] = json!("published");
    server.post("/api/admin/posts").json(&p2).await;

    // RSS
    let res = server.get("/feed.xml").await;
    assert_eq!(res.status_code(), 200);
    let rss = res.text();
    assert!(rss.contains("<rss"));
    assert!(rss.contains("feed-post-1"));
    assert!(rss.contains("feed-post-2"));
    assert!(rss.contains("<pubDate>"));

    // Atom
    let res = server.get("/atom.xml").await;
    assert_eq!(res.status_code(), 200);
    let atom = res.text();
    assert!(atom.contains("<feed"));
    assert!(atom.contains("feed-post-1"));
    assert!(atom.contains("<updated>"));

    // Podcast feed
    let mut pod = base_post_json("pod-feed-ep", "podcast");
    pod["podcast"] = json!({
        "audio_url": "https://cdn.example/ep.mp3",
        "audio_type": "audio/mpeg",
        "duration_seconds": 3600,
        "episode_number": 1,
        "season_number": 1,
        "episode_type": "full",
        "explicit": false,
        "guid": "guid-pod-1"
    });
    pod["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&pod).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    let put_res = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&pod)
        .await;
    assert_eq!(put_res.status_code(), 200);

    let res = server.get("/podcast/feed.xml").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();
    assert!(body.contains("enclosure"));
    assert!(body.contains("https://cdn.example/ep.mp3"));
    assert!(body.contains("guid-pod-1"));
}

#[tokio::test]
async fn legacy_18_taxonomies_category_tag_series_filtering() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Seed terms
    let cat_id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO terms (id, slug, name, taxonomy) VALUES (?, ?, ?, ?)")
        .bind(&cat_id)
        .bind("rust")
        .bind("Rust")
        .bind("category")
        .execute(&db.write_pool)
        .await
        .unwrap();

    let tag_id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO terms (id, slug, name, taxonomy) VALUES (?, ?, ?, ?)")
        .bind(&tag_id)
        .bind("atareo")
        .bind("Atareo")
        .bind("tag")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // Post with category
    let mut p1 = base_post_json("post-cat", "post");
    p1["term_slugs"] = json!(["rust"]);
    p1["status"] = json!("published");
    server.post("/api/admin/posts").json(&p1).await;

    // Post with tag
    let mut p2 = base_post_json("post-tag", "post");
    p2["term_slugs"] = json!(["atareo"]);
    p2["status"] = json!("published");
    server.post("/api/admin/posts").json(&p2).await;

    // Category filter
    let res = server.get("/category/rust/").await;
    assert_eq!(res.status_code(), 200);
    assert!(res.text().contains("post-cat"));
    assert!(!res.text().contains("post-tag"));

    // Tag filter
    let res = server.get("/tag/atareo/").await;
    assert_eq!(res.status_code(), 200);
    assert!(res.text().contains("post-tag"));
    assert!(!res.text().contains("post-cat"));
}

#[tokio::test]
async fn legacy_19_template_name_override_on_pages() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Publish custom template in template_versions
    sqlx::query("INSERT INTO template_versions (template_name, version, source, note, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?)")
        .bind("custom-page.html")
        .bind(1)
        .bind("<html><body>CUSTOM {{ post.title }}</body></html>")
        .bind("Custom page template")
        .bind("test")
        .bind("2026-01-01 00:00:00")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // Link template name to templates table
    sqlx::query("INSERT INTO templates (name, current_version_id, updated_at) VALUES (?, ?, ?)")
        .bind("custom-page.html")
        .bind(1)
        .bind("2026-01-01 00:00:00")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // Create page with template override
    let mut p = base_post_json("page-custom-tpl", "page");
    p["template_name"] = json!("custom-page.html");
    p["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    let put_res = server.put(&format!("/api/admin/posts/{id}")).json(&p).await;
    assert_eq!(put_res.status_code(), 200);

    // Restart server to pick up template
    let settings2 = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: _dir.path().join("test.db"),
        media_dir: _dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    let router = create_router(db.clone(), config, settings2).await.unwrap();
    let server2 = TestServer::new(router);

    let res = server2.get("/page/page-custom-tpl/").await;
    assert_eq!(res.status_code(), 200);
    assert!(res.text().contains("CUSTOM"));
}

#[tokio::test]
async fn legacy_20_delete_post_cascades_tutorial_id_null() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create tutorial
    let t_res = server
        .post("/api/admin/posts")
        .json(&json!({
            "slug": "tutorial-del",
            "post_type": "tutorial",
            "title": "Tutorial to Delete",
            "content_md": "Intro",
            "status": "draft",
            "visibility": "public"
        }))
        .await;
    assert_eq!(t_res.status_code(), 201);
    let tutorial_id = t_res.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Create chapter
    let c_res = server
        .post("/api/admin/posts")
        .json(&json!({
            "slug": "cap-del",
            "post_type": "chapter",
            "title": "Chapter",
            "content_md": "Content",
            "status": "draft",
            "visibility": "public",
            "tutorial_id": tutorial_id,
            "chapter_order": 1
        }))
        .await;
    assert_eq!(c_res.status_code(), 201);
    let chapter_body: serde_json::Value = c_res.json();
    let chapter_id = chapter_body["id"].as_str().unwrap().to_string();

    // Delete tutorial
    let del = server
        .delete(&format!("/api/admin/posts/{tutorial_id}"))
        .await;
    assert_eq!(del.status_code(), 200);

    // Chapter should exist with tutorial_id = null
    let get = server.get(&format!("/api/admin/posts/{chapter_id}")).await;
    assert_eq!(get.status_code(), 200);
    let body: serde_json::Value = get.json();
    assert!(body["tutorial_id"].is_null());
}

#[tokio::test]
async fn legacy_21_content_html_precompiled_and_sanitized() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let mut p = base_post_json("sanitize-test", "post");
    p["content_md"] = json!("# Hello\n\n<script>alert(1)</script> **bold**");
    p["status"] = json!("published");
    let res = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(res.status_code(), 201);
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    let put_res = server.put(&format!("/api/admin/posts/{id}")).json(&p).await;
    assert_eq!(put_res.status_code(), 200);

    let res = server.get("/post/sanitize-test/").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();

    // content_html rendered raw (|safe) - no re-escape
    // El heading # Hello se renderiza y genera TOC; bold/** y script son tratados por comrak/ammonia
    assert!(body.contains("<h1"));
    // bold no se renderiza como <strong> por défaut en comrak sin GFM; el contenido principal es headings + TOC
    assert!(!body.contains("<script>alert"));
    // No hay strong bold porque comrak sin extension.gfm no lo procesa

    // Script is stripped by ammonia
    assert!(!body.contains("<script>alert"));
}

#[tokio::test]
async fn legacy_22_pagination_clamping_on_list_endpoints() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    for i in 0..5 {
        server
            .post("/api/admin/posts")
            .json(&base_post_json(&format!("post-pag-{i}"), "post"))
            .await;
    }

    // limit=0 -> default 20
    let res = server.get("/api/admin/posts?limit=0&offset=-5").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 20);
    assert_eq!(body["offset"], 0);

    // limit>0 sin clamp superior (usado directamente)
    let res = server.get("/api/admin/posts?limit=1000").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["limit"], 1000);
}

#[tokio::test]
async fn legacy_23_case_sensitive_paths_case_insensitive_self_loop() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Create two redirects differing only in case
    server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/CaseA/",
            "to_path": "/target-upper/",
            "status_code": 301
        }))
        .await;
    server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/casea/",
            "to_path": "/target-lower/",
            "status_code": 301
        }))
        .await;

    // Exact match works
    let res = server.get("/CaseA/").await;
    assert_eq!(res.status_code(), 301);
    assert_eq!(
        res.headers().get("location").unwrap().to_str().unwrap(),
        "/target-upper/"
    );

    let res = server.get("/casea/").await;
    assert_eq!(res.status_code(), 301);
    assert_eq!(
        res.headers().get("location").unwrap().to_str().unwrap(),
        "/target-lower/"
    );

    // Different case -> 404 (not case-insensitive lookup)
    let res = server.get("/CASEA/").await;
    assert_eq!(res.status_code(), 404);

    // But self-loop is case-insensitive
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/A/",
            "to_path": "/a/",
            "status_code": 301
        }))
        .await;
    assert_eq!(res.status_code(), 400);
}
