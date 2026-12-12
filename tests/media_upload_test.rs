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

#[tokio::test]
async fn upload_respects_media_max_size_mb_413_and_no_write() {
    let (server, dir) = create_test_server_with(true).await;
    // set max_size_mb = 1
    let resp = server
        .put("/api/admin/settings")
        .json(&serde_json::json!({"media.max_size_mb": "1"}))
        .await;
    resp.assert_status_ok();

    // 2 MB payload (valid-ish PNG header not required to be valid image for size check;
    // but we must send a real multipart file field)
    let big = vec![0xABu8; 2 * 1024 * 1024];
    // build multipart with a png filename but bytes are big; size limit must trigger before/at read
    let boundary = "----skribo-big";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"big.png\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: image/png\r\n\r\n");
    body.extend_from_slice(&big);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    let ct = format!("multipart/form-data; boundary={}", boundary);

    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    assert_eq!(
        resp.status_code(),
        axum::http::StatusCode::PAYLOAD_TOO_LARGE,
        "expected 413, got {} body={}",
        resp.status_code(),
        resp.text()
    );

    // no rows in DB
    let db = skribo::db::Database::new(&dir.path().join("test.db"))
        .await
        .unwrap();
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "no debe persistir fila");

    // no files written under media dir (only the dir itself may exist)
    let media_dir = dir.path().join("media");
    let count = std::fs::read_dir(&media_dir)
        .map(|it| it.count())
        .unwrap_or(0);
    assert_eq!(count, 0, "no debe escribir ficheros en disco");
}

#[tokio::test]
async fn upload_over_2mb_axum_default_but_within_configured_limit_succeeds() {
    let (server, _dir) = create_test_server_with(true).await;
    // raise limit to 10 MB
    let resp = server
        .put("/api/admin/settings")
        .json(&serde_json::json!({"media.max_size_mb": "10"}))
        .await;
    resp.assert_status_ok();

    // generate a valid PNG > 2 MiB. Use a large noisy image.
    // 1400x1400 RGBA random-ish pixels compress poorly-ish; ensure > 2MB.
    let mut raw: image::ImageBuffer<image::Rgba<u8>, Vec<u8>> = image::ImageBuffer::new(1400, 1400);
    for (i, pixel) in raw.pixels_mut().enumerate() {
        let v = (i % 251) as u8;
        let w = ((i / 251) % 251) as u8;
        *pixel = image::Rgba([v, w, (v ^ w).wrapping_add(13), 255]);
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    // PNG compression will shrink it; to guarantee >2MB use uncompressed-ish by encoding as PNG
    // (PNG is deflated). If too small, fall back to a bigger dimension.
    image::DynamicImage::ImageRgba8(raw)
        .write_to(&mut buf, image::ImageFormat::Png)
        .unwrap();
    let png = buf.into_inner();
    assert!(
        png.len() > 2 * 1024 * 1024,
        "test precondition: png must be >2MB, got {} bytes",
        png.len()
    );

    let (ct, body) = png_multipart(&png);
    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    assert_eq!(
        resp.status_code(),
        axum::http::StatusCode::CREATED,
        "expected 201 for >2MB within limit, got {} body={}",
        resp.status_code(),
        resp.text()
    );
}

#[tokio::test]
async fn upload_same_content_twice_returns_single_row_and_single_file_set() {
    let (server, dir) = create_test_server_with(true).await;
    let png = make_png(800, 600);
    let (ct1, body1) = png_multipart(&png);
    let r1 = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct1)
        .bytes(Bytes::from(body1))
        .await;
    r1.assert_status(axum::http::StatusCode::CREATED);
    let j1: serde_json::Value = r1.json();

    let (ct2, body2) = png_multipart(&png);
    let r2 = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct2)
        .bytes(Bytes::from(body2))
        .await;
    // dedup may return 201 with existing or 200; accept either but must be same resource
    assert!(
        r2.status_code() == axum::http::StatusCode::CREATED
            || r2.status_code() == axum::http::StatusCode::OK,
        "status {}",
        r2.status_code()
    );
    let j2: serde_json::Value = r2.json();
    assert_eq!(j1["id"], j2["id"], "must return same existing resource");

    // only one row
    let db = skribo::db::Database::new(&dir.path().join("test.db"))
        .await
        .unwrap();
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(n, 1);

    // only one set of files on disk: count regular files under media dir
    fn count_files(p: &std::path::Path) -> usize {
        let mut n = 0;
        if let Ok(entries) = std::fs::read_dir(p) {
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    n += count_files(&path);
                } else if path.is_file() {
                    n += 1;
                }
            }
        }
        n
    }
    let media_dir = dir.path().join("media");
    let files = count_files(&media_dir);
    // 1 original + 2 variants (320,768 for 800px wide) = 3 files
    assert_eq!(files, 3, "only one set of files expected, got {files}");
}

#[tokio::test]
async fn upload_concurrent_same_content_single_row_no_orphans() {
    let (server, dir) = create_test_server_with(true).await;
    let png = make_png(800, 600);
    let (ct1, body1) = png_multipart(&png);
    let (ct2, body2) = png_multipart(&png);
    let f1 = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct1)
        .bytes(Bytes::from(body1));
    let f2 = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct2)
        .bytes(Bytes::from(body2));
    let (r1, r2) = tokio::join!(f1, f2);
    assert_eq!(
        r1.status_code(),
        axum::http::StatusCode::CREATED,
        "r1 {}",
        r1.text()
    );
    assert!(
        r2.status_code() == axum::http::StatusCode::CREATED
            || r2.status_code() == axum::http::StatusCode::OK,
        "r2 {}",
        r2.status_code()
    );
    let j1: serde_json::Value = r1.json();
    let j2: serde_json::Value = r2.json();
    assert_eq!(j1["id"], j2["id"]);
    let db = skribo::db::Database::new(&dir.path().join("test.db"))
        .await
        .unwrap();
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(n, 1, "exactly one row after concurrent dedup");
    fn count_files(p: &std::path::Path) -> usize {
        let mut n = 0;
        if let Ok(entries) = std::fs::read_dir(p) {
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    n += count_files(&path);
                } else if path.is_file() {
                    n += 1;
                }
            }
        }
        n
    }
    assert_eq!(
        count_files(&dir.path().join("media")),
        3,
        "exactly one file set, no orphans/temps"
    );
}

#[tokio::test]
async fn upload_corrupt_png_leaves_no_files_or_rows() {
    let (server, dir) = create_test_server_with(true).await;
    // valid PNG magic but corrupt body -> decode must fail before any write
    let mut corrupt = b"\x89PNG\r\n\x1a\n".to_vec();
    corrupt.extend_from_slice(b"garbage-garbage-garbage-not-a-real-png");
    let (ct, body) = png_multipart(&corrupt);
    let resp = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    assert_eq!(
        resp.status_code(),
        axum::http::StatusCode::BAD_REQUEST,
        "got {}",
        resp.status_code()
    );
    fn count_files(p: &std::path::Path) -> usize {
        let mut n = 0;
        if let Ok(entries) = std::fs::read_dir(p) {
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    n += count_files(&path);
                } else if path.is_file() {
                    n += 1;
                }
            }
        }
        n
    }
    assert_eq!(
        count_files(&dir.path().join("media")),
        0,
        "no orphan files after failure"
    );
    let db = skribo::db::Database::new(&dir.path().join("test.db"))
        .await
        .unwrap();
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn serve_media_nosniff_and_conditional_304() {
    let (server, _dir) = create_test_server_with(true).await;
    let (ct, body) = png_multipart(&make_png(100, 80));
    let r = server
        .post("/api/admin/media")
        .add_header("Content-Type", ct)
        .bytes(Bytes::from(body))
        .await;
    r.assert_status(axum::http::StatusCode::CREATED);
    let json: serde_json::Value = r.json();
    let url = json["url"].as_str().unwrap().to_string();

    let g = server.get(&url).await;
    g.assert_status_ok();
    assert_eq!(
        g.header("x-content-type-options").to_str().unwrap(),
        "nosniff",
        "200 debe llevar nosniff"
    );
    let cd = g
        .header("content-disposition")
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        cd.contains("inline"),
        "content-disposition inline esperado: {cd}"
    );
    let etag = g.header("etag").to_str().unwrap().to_string();
    let lastmod = g.header("last-modified").to_str().unwrap().to_string();

    let g2 = server
        .get(&url)
        .add_header("if-none-match", etag.clone())
        .await;
    assert_eq!(
        g2.status_code(),
        axum::http::StatusCode::NOT_MODIFIED,
        "If-None-Match -> 304"
    );
    assert_eq!(
        g2.header("x-content-type-options").to_str().unwrap(),
        "nosniff",
        "304 debe llevar nosniff"
    );

    let g3 = server
        .get(&url)
        .add_header("if-modified-since", lastmod)
        .await;
    assert_eq!(
        g3.status_code(),
        axum::http::StatusCode::NOT_MODIFIED,
        "If-Modified-Since -> 304"
    );
    assert_eq!(
        g3.header("x-content-type-options").to_str().unwrap(),
        "nosniff",
        "304 (IMS) debe llevar nosniff"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn serve_media_symlink_escape_404() {
    let (server, dir) = create_test_server().await;
    let media_dir = dir.path().join("media");
    std::fs::create_dir_all(&media_dir).unwrap();
    let outside = dir.path().join("secret.txt");
    std::fs::write(&outside, b"topsecret").unwrap();
    let link = media_dir.join("escape.txt");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    let r = server.get("/media/escape.txt").await;
    assert_eq!(
        r.status_code(),
        axum::http::StatusCode::NOT_FOUND,
        "symlink escape debe ser 404, got {}",
        r.status_code()
    );
}
