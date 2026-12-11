//! Tests para Setup Wizard (Grupo 2).
//! Cubre: middleware de redirección, servir SPA embebida, GET/POST /admin/setup, reset-auth.

use axum_test::TestServer;
use serde_json::json;
use skribo::{config::AppConfig, db::Database, web::create_router};
use sqlx::Row;
use std::sync::Arc;
use tempfile::TempDir;

const WIZARD_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn auth_cookie(server: &mut TestServer, settings: &skribo::config::settings::SettingsStore) {
    settings
        .set_many(&[
            (
                "auth.session_secret",
                WIZARD_SESSION_SECRET,
                true,
                "auth",
                None,
            ),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
        ])
        .await
        .unwrap();
    let value = skribo::api::auth::session_cookie_value("admin@example.com", WIZARD_SESSION_SECRET)
        .unwrap();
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
    let router = create_router(db, config, settings.clone()).await.unwrap();
    let server = TestServer::new(router);

    (server, dir, settings)
}

// ========================================================================
// T1 — Middleware setup_wizard_middleware
// ========================================================================

#[tokio::test]
async fn test_middleware_redirects_to_setup_when_not_completed() {
    let (server, _dir, _settings) = create_test_server().await;

    // BD vacía → setup no completado
    let response = server.get("/admin").await;
    assert_eq!(response.status_code(), 302);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(location, "/admin/setup");
}

#[tokio::test]
async fn test_middleware_allows_when_setup_completed() {
    let (mut server, _dir, settings) = create_test_server().await;

    // Marcar setup como completado en BD (usando el write_pool del settings store)
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    // Recargar settings para que el middleware vea el cambio
    settings.reload().await.unwrap();
    auth_cookie(&mut server, &settings).await;

    // Ahora /admin no debe redirigir (debe servir SPA o 200)
    let response = server.get("/admin").await;
    // No 302 a /admin/setup
    assert_ne!(response.status_code(), 302);
}

#[tokio::test]
async fn test_middleware_excludes_admin_setup_path() {
    let (server, _dir, _settings) = create_test_server().await;

    // /admin/setup no debe redirigir (evitar loop)
    let response = server.get("/admin/setup").await;
    assert_ne!(response.status_code(), 302);
}

#[tokio::test]
async fn test_middleware_excludes_admin_assets() {
    let (server, _dir, _settings) = create_test_server().await;

    // /admin/assets/* no debe redirigir
    let response = server.get("/admin/assets/some.js").await;
    assert_ne!(response.status_code(), 302);
}

// ========================================================================
// T2 — Servir SPA embebida (rust-embed)
// ========================================================================

#[tokio::test]
async fn test_get_admin_serves_index_html() {
    let (mut server, _dir, settings) = create_test_server().await;

    // Marcar setup completado para evitar redirect
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    settings.reload().await.unwrap();
    auth_cookie(&mut server, &settings).await;

    let response = server.get("/admin").await;
    assert_eq!(response.status_code(), 200);
    let body = response.text();
    assert!(body.contains("<html") || body.contains("<!DOCTYPE html"));
}

#[tokio::test]
async fn test_get_admin_setup_serves_index_html_when_not_completed() {
    let (server, _dir, _settings) = create_test_server().await;

    // Sin setup completado, /admin/setup debe servir index.html (200)
    let response = server.get("/admin/setup").await;
    assert_eq!(response.status_code(), 200);
    let body = response.text();
    assert!(body.contains("<html") || body.contains("<!DOCTYPE html"));
}

#[tokio::test]
async fn test_get_admin_setup_returns_404_when_completed() {
    let (server, _dir, settings) = create_test_server().await;

    // Marcar setup completado
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    settings.reload().await.unwrap();

    // /admin/setup debe dar 404
    let response = server.get("/admin/setup").await;
    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn test_get_admin_assets_serves_embedded_files() {
    let (server, _dir, settings) = create_test_server().await;

    // Marcar setup completado
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    settings.reload().await.unwrap();

    // Intentar acceder a un asset (puede 404 si no existe, pero no 302 redirect)
    let response = server.get("/admin/assets/index-DqlsGjEc.js").await;
    // No debe ser 302 a /admin/setup
    assert_ne!(response.status_code(), 302);
}

#[tokio::test]
async fn test_get_admin_unknown_route_serves_spa_fallback() {
    let (mut server, _dir, settings) = create_test_server().await;

    // Marcar setup completado
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    settings.reload().await.unwrap();
    auth_cookie(&mut server, &settings).await;

    // Ruta desconocida bajo /admin/* debe servir index.html (SPA fallback)
    let response = server.get("/admin/unknown/path").await;
    assert_eq!(response.status_code(), 200);
    let body = response.text();
    assert!(body.contains("<html") || body.contains("<!DOCTYPE html"));
}

// ========================================================================
// T3 — GET /admin/setup
// ========================================================================

#[tokio::test]
async fn test_get_admin_setup_200_when_not_completed() {
    let (server, _dir, _settings) = create_test_server().await;

    let response = server.get("/admin/setup").await;
    assert_eq!(response.status_code(), 200);
}

#[tokio::test]
async fn test_get_admin_setup_404_when_completed() {
    let (server, _dir, settings) = create_test_server().await;

    // Marcar setup completado
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    settings.reload().await.unwrap();

    let response = server.get("/admin/setup").await;
    assert_eq!(response.status_code(), 404);
}

// ========================================================================
// T4 — POST /admin/setup
// ========================================================================

#[tokio::test]
async fn test_post_admin_setup_valid_persists_all_settings() {
    let (server, _dir, settings) = create_test_server().await;

    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    // Con redirect:manual para capturar el 302 sin seguirlo
    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 302);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(location, "/auth/oidc/login");

    // Verificar en BD que todos los settings se persistieron correctamente
    // Usar read_pool del settings store
    let db_read_pool = &settings.read_pool;

    // general.author_name
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("general.author_name")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "Autor Prueba");

    // general.site_url
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("general.site_url")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "https://misitio.com");

    // general.site_title
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("general.site_title")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "Mi Sitio");

    // auth.oidc_issuer
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.oidc_issuer")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "https://auth.example.com");

    // auth.oidc_client_id
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.oidc_client_id")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "client123");

    // auth.oidc_client_secret (secreto)
    let row = sqlx::query("SELECT value, is_secret FROM settings WHERE key = ?")
        .bind("auth.oidc_client_secret")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "secret123");
    assert_eq!(row.get::<i64, _>("is_secret"), 1);

    // auth.admin_email
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.admin_email")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "admin@misitio.com");

    // auth.session_secret (secreto generado, 64 bytes base64 URL_SAFE_NO_PAD)
    let row = sqlx::query("SELECT value, is_secret FROM settings WHERE key = ?")
        .bind("auth.session_secret")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    let session_secret_b64 = row.get::<String, _>("value");
    assert_eq!(row.get::<i64, _>("is_secret"), 1);
    // Debe ser base64 URL_SAFE_NO_PAD decodificable a 64 bytes
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    let decoded = URL_SAFE_NO_PAD
        .decode(&session_secret_b64)
        .expect("base64 válido");
    assert_eq!(decoded.len(), 64, "session_secret debe ser 64 bytes");

    // auth.setup_completed = "true"
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.setup_completed")
        .fetch_one(db_read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("value"), "true");
}

/// Fix 4.5: el wizard debe persistir `auth.oidc_redirect_uri` derivado de
/// `site_url`; sin él, `GET /auth/oidc/login` devuelve 500
/// (`oidc_redirect_uri vacío`) tras completar el wizard.
#[tokio::test]
async fn test_post_admin_setup_persists_oidc_redirect_uri_derived_from_site_url() {
    let (server, _dir, settings) = create_test_server().await;

    let payload = json!({
        "site_url": "http://localhost:8799",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 302);

    let row = sqlx::query("SELECT value, category, is_secret FROM settings WHERE key = ?")
        .bind("auth.oidc_redirect_uri")
        .fetch_optional(&settings.read_pool)
        .await
        .unwrap();
    assert_eq!(
        row.as_ref().map(|r| r.get::<String, _>("value")),
        Some("http://localhost:8799/auth/oidc/callback".to_string()),
        "auth.oidc_redirect_uri debe persistirse derivado de site_url"
    );
    let row = row.expect("auth.oidc_redirect_uri debe existir tras el wizard");
    assert_eq!(row.get::<String, _>("category"), "auth");
    assert_eq!(row.get::<i64, _>("is_secret"), 0);
}

/// Fix 4.5: un `site_url` con barra final no debe duplicar la barra en el
/// `redirect_uri` derivado.
#[tokio::test]
async fn test_post_admin_setup_normalizes_trailing_slash_in_redirect_uri() {
    let (server, _dir, settings) = create_test_server().await;

    let payload = json!({
        "site_url": "https://misitio.com/",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 302);

    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.oidc_redirect_uri")
        .fetch_optional(&settings.read_pool)
        .await
        .unwrap();
    assert_eq!(
        row.map(|r| r.get::<String, _>("value")),
        Some("https://misitio.com/auth/oidc/callback".to_string()),
        "la barra final de site_url debe normalizarse (sin doble barra)"
    );
}

/// Fix 4.5.2: un `site_url` con espacios alrededor (y barra final) debe
/// normalizarse una sola vez: `Url::parse` acepta los espacios (WHATWG),
/// pero persistir el valor crudo generaría un `oidc_redirect_uri` con
/// espacios (URL inválida) y el 500 en login volvería.
#[tokio::test]
async fn test_post_admin_setup_normalizes_surrounding_whitespace_in_site_url() {
    let (server, _dir, settings) = create_test_server().await;

    let payload = json!({
        "site_url": "  http://localhost:8799/  ",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 302);

    // general.site_url canónica: sin espacios ni barra final
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("general.site_url")
        .fetch_one(&settings.read_pool)
        .await
        .unwrap();
    assert_eq!(
        row.get::<String, _>("value"),
        "http://localhost:8799",
        "general.site_url debe persistirse normalizada (sin espacios ni barra final)"
    );

    // auth.oidc_redirect_uri derivado del valor canónico y URL válida
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.oidc_redirect_uri")
        .fetch_one(&settings.read_pool)
        .await
        .unwrap();
    let redirect_uri = row.get::<String, _>("value");
    assert_eq!(
        redirect_uri, "http://localhost:8799/auth/oidc/callback",
        "redirect_uri debe derivarse del site_url canónico"
    );
    assert!(
        url::Url::parse(&redirect_uri).is_ok(),
        "redirect_uri derivado debe parsear como URL válida: {redirect_uri:?}"
    );
}

#[tokio::test]
async fn test_post_admin_setup_missing_field_returns_400() {
    let (server, _dir, _settings) = create_test_server().await;

    // Falta oidc_client_secret
    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "admin_email": "admin@misitio.com"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 400);

    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    let err = json["error"].as_str().unwrap().to_lowercase();
    // serde error: "missing field `oidc_client_secret`" → contiene el nombre o "json inválido"
    assert!(
        err.contains("oidc_client_secret")
            || err.contains("missing")
            || err.contains("json inválido")
            || err.contains("requerido"),
        "error debe mencionar campo faltante: {}",
        err
    );
}

#[tokio::test]
async fn test_post_admin_setup_invalid_url_returns_400() {
    let (server, _dir, _settings) = create_test_server().await;

    let payload = json!({
        "site_url": "no_es_url",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 400);

    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"].as_str().unwrap().contains("URL"));
}

#[tokio::test]
async fn test_post_admin_setup_invalid_email_returns_400() {
    let (server, _dir, _settings) = create_test_server().await;

    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "no_es_email"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 400);

    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"].as_str().unwrap().contains("email"));
}

#[tokio::test]
async fn test_post_admin_setup_unknown_field_returns_400() {
    let (server, _dir, _settings) = create_test_server().await;

    // Campo desconocido "extra" debe ser rechazado por deny_unknown_fields
    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com",
        "extra": "no_permitido"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 400);

    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    let err = json["error"].as_str().unwrap().to_lowercase();
    assert!(
        err.contains("unknown") || err.contains("desconocido") || err.contains("json inválido"),
        "error debe mencionar campo desconocido: {}",
        err
    );
}

#[tokio::test]
async fn test_post_admin_setup_already_completed_returns_409() {
    let (server, _dir, settings) = create_test_server().await;

    // Marcar setup como completado
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();

    settings.reload().await.unwrap();

    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 409);

    let json: serde_json::Value = response.json();
    assert_eq!(json["ok"], false);
    assert!(json["error"]
        .as_str()
        .unwrap()
        .contains("already completed"));
}

#[tokio::test]
async fn test_post_admin_setup_returns_302_redirect_on_success() {
    let (server, _dir, _settings) = create_test_server().await;

    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });

    // Con Accept: application/json (el handler ignora Accept y siempre devuelve 302)
    let response = server
        .post("/admin/setup")
        .add_header("Accept", "application/json")
        .json(&payload)
        .await;
    assert_eq!(response.status_code(), 302);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(location, "/auth/oidc/login");
}

// ========================================================================
// T5 — skribo reset-auth
// ========================================================================

#[tokio::test]
async fn test_reset_auth_removes_setup_completed_and_session_secret() {
    let (server, _dir, settings) = create_test_server().await;

    // Primero completar setup via POST
    let payload = json!({
        "site_url": "https://misitio.com",
        "site_title": "Mi Sitio",
        "author_name": "Autor Prueba",
        "oidc_issuer": "https://auth.example.com",
        "oidc_client_id": "client123",
        "oidc_client_secret": "secret123",
        "admin_email": "admin@misitio.com"
    });
    let response = server.post("/admin/setup").json(&payload).await;
    assert_eq!(response.status_code(), 302);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(location, "/auth/oidc/login");

    // Verificar que setup_completed existe
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.setup_completed")
        .fetch_optional(&settings.read_pool)
        .await
        .unwrap();
    assert!(row.is_some());
    assert_eq!(row.unwrap().get::<String, _>("value"), "true");

    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.session_secret")
        .fetch_optional(&settings.read_pool)
        .await
        .unwrap();
    assert!(row.is_some());

    // Ahora llamar a reset_auth via SettingsStore (simula CLI)
    settings
        .delete_keys(&["auth.setup_completed", "auth.session_secret"])
        .await
        .unwrap();

    // Verificar que se borraron
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.setup_completed")
        .fetch_optional(&settings.read_pool)
        .await
        .unwrap();
    assert!(
        row.is_none(),
        "auth.setup_completed debe haber sido borrado"
    );

    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind("auth.session_secret")
        .fetch_optional(&settings.read_pool)
        .await
        .unwrap();
    assert!(row.is_none(), "auth.session_secret debe haber sido borrado");

    // Recargar config
    settings.reload().await.unwrap();

    // Verificar que get_key devuelve None
    let setup_key = settings.get_key("auth.setup_completed").await.unwrap();
    assert!(setup_key.is_none());

    let secret_key = settings.get_key("auth.session_secret").await.unwrap();
    assert!(secret_key.is_none());

    // Verificar que middleware vuelve a redirigir a /admin/setup
    // (crear nuevo server con settings recargados)
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: _dir.path().join("test.db"),
        media_dir: _dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    let db = Database::new(&_dir.path().join("test.db")).await.unwrap();
    let new_settings = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    let router = create_router(db, config, new_settings).await.unwrap();
    let new_server = TestServer::new(router);

    let response = new_server.get("/admin").await;
    assert_eq!(response.status_code(), 302);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(location, "/admin/setup");
}

/// `reset-auth` corre en OTRO proceso: solo borra claves en BD, sin tocar el
/// `ArcSwap` del server en marcha. El siguiente acceso debe reflejarlo sin
/// reinicio (scenario "Reset-auth surte efecto en caliente sin reiniciar").
#[tokio::test]
async fn test_reset_auth_takes_effect_hot_without_restart_or_reload() {
    let (mut server, _dir, settings) = create_test_server().await;

    settings
        .set_many(&[
            ("auth.setup_completed", "true", false, "auth", None),
            (
                "auth.session_secret",
                WIZARD_SESSION_SECRET,
                true,
                "auth",
                None,
            ),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
        ])
        .await
        .unwrap();
    auth_cookie(&mut server, &settings).await;

    // GIVEN: server en marcha con sesión válida
    let response = server.get("/api/admin/me").await;
    assert_eq!(response.status_code(), 200);

    // WHEN: otro proceso ejecuta el efecto de `skribo reset-auth`
    // (DELETE directo en BD, SIN reload del ArcSwap de este proceso)
    for key in ["auth.setup_completed", "auth.session_secret"] {
        sqlx::query("DELETE FROM settings WHERE key = ?")
            .bind(key)
            .execute(&settings.write_pool)
            .await
            .unwrap();
    }
    // La caché sigue obsoleta a propósito: simula el server sin reiniciar.
    assert!(settings.get().auth.setup_completed);

    // THEN: siguiente acceso a /admin → 302 /admin/setup (no SPA ni login OIDC)
    let response = server.get("/admin").await;
    assert_eq!(response.status_code(), 302);
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(location, "/admin/setup");

    // AND: la cookie vieja ya no vale en la API
    let response = server.get("/api/admin/me").await;
    assert_eq!(response.status_code(), 401);

    // AND: el wizard vuelve a estar accesible
    let response = server.get("/admin/setup").await;
    assert_eq!(response.status_code(), 200);
}
