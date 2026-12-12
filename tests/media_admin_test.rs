//! Tests de integración: CRUD admin de media + imagen destacada en posts.

use axum_test::TestServer;
use bytes::Bytes;
use serde_json::{json, Value};
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server_with(auth: bool) -> (TestServer, Arc<TempDir>) {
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
    let router = create_router(db, config, settings).await.unwrap();
    let mut server = TestServer::new(router);
    if auth {
        let session =
            skribo::api::auth::session_cookie_value("admin@example.com", TEST_SESSION_SECRET)
                .unwrap();
        server.add_cookie(cookie::Cookie::new("skribo_session", session));
    }
    (server, dir)
}

fn make_png(w: u32, h: u32) -> Vec<u8> {
    use image::{ImageBuffer, Rgba};
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(w, h, Rgba([10, 20, 30, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

fn png_multipart(bytes: &[u8]) -> (String, Vec<u8>) {
    let boundary = "----skribo-test-boundary";
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"test.png\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: image/png\r\n\r\n");
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"alt_text\"\r\n\r\n");
    body.extend_from_slice(b"hola\r\n");
    body.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    (format!("multipart/form-data; boundary={}", boundary), body)
}

async fn upload_png(server: &TestServer) -> Value {
    let png = make_png(800, 600);
    let (ct, body) = png_multipart(&png);
    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    resp.assert_status(axum::http::StatusCode::CREATED);
    resp.json()
}

fn sample_post_with_featured(slug: &str, featured_id: &str, published: bool) -> Value {
    json!({
        "slug": slug,
        "post_type": "post",
        "title": "Post con destacada",
        "summary": "Resumen",
        "content_md": "# Hola\n\nTexto.",
        "status": if published { "published" } else { "draft" },
        "visibility": "public",
        "featured_media_id": featured_id,
    })
}

#[tokio::test]
async fn list_media_echoes_effective_pagination_and_urls() {
    let (server, _dir) = create_test_server_with(true).await;
    let uploaded = upload_png(&server).await;

    let resp = server.get("/api/admin/media?limit=0&offset=-5").await;
    resp.assert_status_ok();
    let body: Value = resp.json();
    assert_eq!(body["limit"], 20, "limit<=0 debe ecoar 20: {body}");
    assert_eq!(body["offset"], 0, "offset<0 debe ecoar 0: {body}");
    assert!(body["total"].as_i64().unwrap_or(0) >= 1);
    let items = body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item["id"], uploaded["id"]);
    let url = item["url"].as_str().expect("url");
    assert!(url.starts_with("/media/"), "url={url}");
    let variants = item["variants"].as_array().expect("variants");
    assert!(!variants.is_empty(), "debe haber variantes");
    for v in variants {
        let vurl = v["url"].as_str().expect("variant url");
        assert!(vurl.starts_with("/media/"), "variant url={vurl}");
    }
}

#[tokio::test]
async fn get_media_by_id_and_404() {
    let (server, _dir) = create_test_server_with(true).await;
    let uploaded = upload_png(&server).await;
    let id = uploaded["id"].as_str().unwrap().to_string();

    let resp = server.get(&format!("/api/admin/media/{id}")).await;
    resp.assert_status_ok();
    assert_eq!(resp.json::<Value>()["id"], id);

    let missing = server.get("/api/admin/media/no-existe").await;
    missing.assert_status(axum::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn patch_media_updates_alt_and_caption() {
    let (server, _dir) = create_test_server_with(true).await;
    let uploaded = upload_png(&server).await;
    let id = uploaded["id"].as_str().unwrap().to_string();

    let resp = server
        .patch(&format!("/api/admin/media/{id}"))
        .json(&json!({"alt_text": "nuevo alt", "caption": "mi pie"}))
        .await;
    resp.assert_status_ok();
    let body: Value = resp.json();
    assert_eq!(body["alt_text"], "nuevo alt");
    assert_eq!(body["caption"], "mi pie");

    let got = server.get(&format!("/api/admin/media/{id}")).await;
    got.assert_status_ok();
    assert_eq!(got.json::<Value>()["alt_text"], "nuevo alt");
}

#[tokio::test]
async fn media_not_found_patch_and_delete_404() {
    let (server, _dir) = create_test_server_with(true).await;
    let patch = server
        .patch("/api/admin/media/no-existe")
        .json(&json!({"alt_text": "x"}))
        .await;
    patch.assert_status(axum::http::StatusCode::NOT_FOUND);
    let del = server.delete("/api/admin/media/no-existe").await;
    del.assert_status(axum::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_media_requires_auth_401() {
    let (server, _dir) = create_test_server_with(false).await;
    let resp = server.get("/api/admin/media").await;
    resp.assert_status(axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn delete_media_removes_files_row_and_nulls_featured() {
    let (server, dir) = create_test_server_with(true).await;
    let uploaded = upload_png(&server).await;
    let media_id = uploaded["id"].as_str().unwrap().to_string();
    let filename = uploaded["filename"].as_str().unwrap().to_string();
    let media_dir = dir.path().join("media");
    assert!(media_dir.join(&filename).exists());
    let variant_paths: Vec<String> = uploaded["variants"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["path"].as_str().map(str::to_string))
        .collect();
    assert!(!variant_paths.is_empty());

    // Post que la referencia como destacada.
    let created = server
        .post("/api/admin/posts")
        .json(&sample_post_with_featured(
            "con-destacada",
            &media_id,
            false,
        ))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let post_id = created.json::<Value>()["id"].as_str().unwrap().to_string();

    let del = server.delete(&format!("/api/admin/media/{media_id}")).await;
    assert!(
        del.status_code() == 204 || del.status_code() == 200,
        "status {}",
        del.status_code()
    );

    // Ficheros fuera del disco.
    assert!(
        !media_dir.join(&filename).exists(),
        "original debe borrarse"
    );
    for p in &variant_paths {
        assert!(!media_dir.join(p).exists(), "variante {p} debe borrarse");
    }
    // Fila fuera.
    let got = server.get(&format!("/api/admin/media/{media_id}")).await;
    got.assert_status(axum::http::StatusCode::NOT_FOUND);
    // La destacada del post queda NULL (FK ON DELETE SET NULL).
    let post = server.get(&format!("/api/admin/posts/{post_id}")).await;
    post.assert_status_ok();
    let post_body: Value = post.json();
    assert!(
        post_body.get("featured_media_id").is_none() || post_body["featured_media_id"].is_null(),
        "featured_media_id debe ser null/ausente: {post_body}"
    );
    assert!(post_body.get("featured_image_url").is_none());
}

#[tokio::test]
async fn featured_valid_persists_and_resolves_url() {
    let (server, _dir) = create_test_server_with(true).await;
    let uploaded = upload_png(&server).await;
    let media_id = uploaded["id"].as_str().unwrap().to_string();
    let media_url = uploaded["url"].as_str().unwrap().to_string();

    let created = server
        .post("/api/admin/posts")
        .json(&sample_post_with_featured(
            "destacada-valida",
            &media_id,
            false,
        ))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let post_id = created.json::<Value>()["id"].as_str().unwrap().to_string();

    let got = server.get(&format!("/api/admin/posts/{post_id}")).await;
    got.assert_status_ok();
    let body: Value = got.json();
    assert_eq!(body["featured_media_id"], media_id);
    assert_eq!(body["featured_image_url"], media_url);
}

#[tokio::test]
async fn featured_nonexistent_rejected_on_create_and_update() {
    let (server, _dir) = create_test_server_with(true).await;

    let created = server
        .post("/api/admin/posts")
        .json(&sample_post_with_featured(
            "destacada-falsa",
            "no-existe",
            false,
        ))
        .await;
    assert!(
        created.status_code() == 400 || created.status_code() == 404,
        "status {} body {}",
        created.status_code(),
        created.text()
    );

    // Y en update sobre un post válido.
    let ok = server
        .post("/api/admin/posts")
        .json(&json!({
            "slug": "sin-destacada",
            "post_type": "post",
            "title": "Sin destacada",
            "content_md": "texto",
            "status": "draft",
            "visibility": "public",
        }))
        .await;
    assert_eq!(ok.status_code(), 201, "body: {}", ok.text());
    let post_id = ok.json::<Value>()["id"].as_str().unwrap().to_string();
    let updated = server
        .put(&format!("/api/admin/posts/{post_id}"))
        .json(&sample_post_with_featured(
            "sin-destacada",
            "no-existe",
            false,
        ))
        .await;
    assert!(
        updated.status_code() == 400 || updated.status_code() == 404,
        "status {} body {}",
        updated.status_code(),
        updated.text()
    );
}

#[tokio::test]
async fn featured_appears_as_og_image_and_jsonld_public() {
    let (server, _dir) = create_test_server_with(true).await;
    let uploaded = upload_png(&server).await;
    let media_id = uploaded["id"].as_str().unwrap().to_string();
    let media_url = uploaded["url"].as_str().unwrap().to_string();

    let created = server
        .post("/api/admin/posts")
        .json(&sample_post_with_featured(
            "destacada-publica",
            &media_id,
            true,
        ))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());

    let page = server.get("/post/destacada-publica/").await;
    page.assert_status_ok();
    let html = page.text();
    assert!(html.contains("og:image"), "debe incluir og:image:\n{html}");
    assert!(
        html.contains(&media_url),
        "og:image debe apuntar a la destacada {media_url}:\n{html}"
    );
    assert!(
        html.contains("\"image\""),
        "el JSON-LD debe incluir image:\n{html}"
    );
}
