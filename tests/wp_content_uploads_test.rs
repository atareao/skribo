//! Tests de integración: ruta pública legacy `/wp-content/uploads/*`.
//!
//! El contenido migrado de WordPress referencia URLs absolutas
//! `https://<site>/wp-content/uploads/...` (requisito duro: preservar URLs).
//! skribo debe servirlas desde el árbol legacy `<media_dir>/_data/` (layout
//! del volumen compartido con wprs).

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
    let router = create_router(db, config, settings).await.unwrap();
    let server = TestServer::new(router);
    (server, dir)
}

#[tokio::test]
async fn wp_content_uploads_serves_legacy_tree() {
    let (server, dir) = create_test_server().await;
    let legacy = dir.path().join("media/_data/2018/01");
    std::fs::create_dir_all(&legacy).unwrap();
    std::fs::write(legacy.join("foto.jpg"), b"jpeg-bytes").unwrap();

    let resp = server.get("/wp-content/uploads/2018/01/foto.jpg").await;
    resp.assert_status_ok();
    let body: Vec<u8> = resp.as_bytes().to_vec();
    assert_eq!(body, b"jpeg-bytes");
    let ct = resp.header("Content-Type").to_str().unwrap().to_string();
    assert!(ct.contains("image/jpeg"), "ct={}", ct);
}

#[tokio::test]
async fn wp_content_uploads_missing_404() {
    let (server, _dir) = create_test_server().await;
    let resp = server
        .get("/wp-content/uploads/2018/01/no-existe.jpg")
        .await;
    resp.assert_status(axum::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn wp_content_uploads_traversal_404() {
    let (server, _dir) = create_test_server().await;
    // El cliente normaliza `..` antes de enviar; igual que el test de
    // traversal de /media/, se usa destino con extensión para exercitar el
    // fallback 404 (la defensa real del handler es resolve_media_path, que
    // rechaza ParentDir — cubierta por los tests de /media/).
    let resp = server.get("/wp-content/uploads/../../Cargo.toml").await;
    resp.assert_status(axum::http::StatusCode::NOT_FOUND);
}
