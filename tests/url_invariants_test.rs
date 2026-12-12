//! Tests de integración para url-invariants (barra final + redirects + exenciones).
//! Un test por escenario BDD de la spec `url-invariants`.

use axum::http::StatusCode;
use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

async fn create_test_server() -> (TestServer, Arc<TempDir>, Database) {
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
            (
                "general.site_url",
                "https://skribo.example",
                false,
                "general",
                None,
            ),
            ("general.site_title", "Skribo Test", false, "general", None),
            (
                "general.site_description",
                "Sitio de prueba",
                false,
                "general",
                None,
            ),
        ])
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

async fn insert_redirect(db: &Database, from: &str, to: &str, status: i64) {
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO redirects (id, from_path, to_path, status_code) VALUES (?, ?, ?, ?)")
        .bind(id)
        .bind(from)
        .bind(to)
        .bind(status)
        .execute(&db.write_pool)
        .await
        .unwrap();
}

// ── Escenario: Trailing slash normalization ─────────────────────────────────

#[tokio::test]
async fn trailing_slash_normalization_redirects_301_preserving_query() {
    let (server, _dir, _db) = create_test_server().await;
    // /post/hola (sin barra) debe 301 a /post/hola/
    let res = server.get("/post/hola").await;
    assert_eq!(
        res.status_code(),
        StatusCode::MOVED_PERMANENTLY,
        "body: {}",
        res.text()
    );
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_eq!(loc, "/post/hola/");

    // preserva query string
    let res = server.get("/search?q=rust").await;
    assert_eq!(
        res.status_code(),
        StatusCode::MOVED_PERMANENTLY,
        "body: {}",
        res.text()
    );
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_eq!(loc, "/search/?q=rust");
}

// ── Escenario: Redirect lookup ──────────────────────────────────────────────

#[tokio::test]
async fn redirect_lookup_emits_status_and_target_from_table() {
    let (server, _dir, db) = create_test_server().await;
    insert_redirect(&db, "/vieja-ruta/", "/post/nueva/", 302).await;

    let res = server.get("/vieja-ruta/").await;
    assert_eq!(res.status_code(), StatusCode::FOUND, "body: {}", res.text());
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_eq!(loc, "/post/nueva/");

    // también resuelve cuando llega sin barra (normalización + lookup)
    let res = server.get("/vieja-ruta").await;
    // puede venir como 301 a la forma con barra y luego lookup, o lookup directo;
    // lo importante: termina en el destino correcto con un redirect.
    assert!(
        res.status_code().is_redirection(),
        "esperaba redirect, got {} body={}",
        res.status_code(),
        res.text()
    );
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    // Aceptamos redirección directa al destino o primero a /vieja-ruta/ (canonical).
    assert!(
        loc == "/post/nueva/" || loc == "/vieja-ruta/",
        "location inesperada: {loc}"
    );
}

// ── Escenario: MCP http_path custom exento de barra final ───────────────────

#[tokio::test]
async fn mcp_custom_http_path_is_exempt_from_trailing_slash() {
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
            (
                "general.site_url",
                "https://skribo.example",
                false,
                "general",
                None,
            ),
            ("general.site_title", "Skribo Test", false, "general", None),
            (
                "general.site_description",
                "Sitio de prueba",
                false,
                "general",
                None,
            ),
            ("mcp.http_path", "/mcp-alt", false, "mcp", None),
        ])
        .await
        .unwrap();
    settings.reload().await.unwrap();
    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);

    let res = server.get("/mcp-alt").await;
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_ne!(
        res.status_code(),
        StatusCode::MOVED_PERMANENTLY,
        "custom MCP path must not be normalized by trailing slash; location={loc} body={}",
        res.text()
    );
    assert_ne!(
        loc, "/mcp-alt/",
        "must not redirect to trailing-slashed MCP path"
    );
}

// ── Escenario: Exempted routes ──────────────────────────────────────────────

#[tokio::test]
async fn exempted_routes_api_admin_and_file_extensions_not_redirected() {
    let (server, _dir, _db) = create_test_server().await;
    // /api/* no debe redirigirse por barra final (aunque la ruta no exista,
    // la respuesta no debe ser un 301 de normalización a /api/unknown/).
    let res = server.get("/api/unknown").await;
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_ne!(
        loc, "/api/unknown/",
        "/api/* exento de normalización de barra final, location={loc}"
    );
    assert_ne!(
        res.status_code(),
        StatusCode::MOVED_PERMANENTLY,
        "/api/* no debe 301 de barra final"
    );

    // /admin* no debe redirigirse por el middleware de barra final público;
    // con setup completado y sin sesión, auth_middleware responde 302 a login
    // (ese redirect es de auth, no de normalización de barra final).
    let res = server.get("/admin").await;
    let status = res.status_code();
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    // No debe ser un redirect de normalización a "/admin/" ni nada similar raro;
    // debe ser el flujo de auth (302 a /auth/oidc/login) o 200.
    assert!(
        loc != "/admin/",
        "/admin no debe normalizarse por barra final, location={loc}"
    );
    assert!(
        status == StatusCode::FOUND || status == StatusCode::OK,
        "status inesperado para /admin: {status} loc={loc}"
    );
    if status == StatusCode::FOUND {
        assert_eq!(loc, "/auth/oidc/login");
    }

    // Ruta con extensión de fichero no se redirige por barra final
    let res = server.get("/sitemap.xml").await;
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_ne!(
        loc, "/sitemap.xml/",
        "sitemap.xml no debe redirigirse a versión con barra"
    );
}

// ── Escenario: Unredirectable resource ──────────────────────────────────────

#[tokio::test]
async fn unredirectable_resource_returns_rendered_404() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/no-existe/").await;
    assert_eq!(res.status_code(), StatusCode::NOT_FOUND);
    let body = res.text();
    assert!(
        body.contains("404") || body.to_lowercase().contains("no encontr"),
        "404 debe renderizar página, body: {body}"
    );
}
