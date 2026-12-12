//! Tests de integración: subida admin + servido público de media.

use axum_test::TestServer;
use bytes::Bytes;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server() -> (TestServer, Arc<TempDir>) {
    create_test_server_with(false).await
}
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

#[tokio::test]
async fn upload_png_201_and_served() {
    let (server, dir) = create_test_server_with(true).await;
    let png = make_png(800, 600);
    let (ct, body) = png_multipart(&png);
    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    resp.assert_status(axum::http::StatusCode::CREATED);
    let json: serde_json::Value = resp.json();
    assert_eq!(json["mime_type"], "image/png");
    assert_eq!(json["width"], 800);
    let url = json["url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/media/"));
    let get = server.get(&url).await;
    get.assert_status_ok();
    let ct_header = get.header("Content-Type").to_str().unwrap().to_string();
    assert!(ct_header.contains("image/png"), "ct={}", ct_header);
    assert!(get
        .header("Cache-Control")
        .to_str()
        .unwrap()
        .contains("immutable"));
    assert!(!get.header("ETag").to_str().unwrap().is_empty());
    let _ = dir;
}

#[tokio::test]
async fn upload_requires_auth_401() {
    let (server, _dir) = create_test_server_with(false).await;
    let png = make_png(10, 10);
    let (ct, body) = png_multipart(&png);
    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    // Sin sesión puede ser 401 o redirección a setup/login según middleware; exigimos no-201 y estado de auth
    let status = resp.status_code();
    assert!(
        status == 401 || status == 302 || status == 403,
        "status {}",
        status
    );
}

#[tokio::test]
async fn upload_zip_as_png_400() {
    let (server, _dir) = create_test_server_with(true).await;
    let (ct, body) = png_multipart(b"PK\x03\x04zipcontent");
    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    resp.assert_status(axum::http::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn media_traversal_and_missing_404() {
    let (server, _dir) = create_test_server().await;
    let r1 = server.get("/media/../Cargo.toml").await;
    r1.assert_status(axum::http::StatusCode::NOT_FOUND);
    let r2 = server.get("/media/2026/12/no-existe.png").await;
    r2.assert_status(axum::http::StatusCode::NOT_FOUND);
}
