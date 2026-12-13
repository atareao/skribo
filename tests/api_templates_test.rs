//! Tests de integración para la API admin de plantillas.

use axum_test::TestServer;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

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
    let session =
        skribo::api::auth::session_cookie_value("admin@example.com", TEST_SESSION_SECRET).unwrap();
    let db_clone = db.clone();
    let router = create_router(db, config, settings).await.unwrap();
    let mut server = TestServer::new(router);
    server.add_cookie(cookie::Cookie::new("skribo_session", session));

    (server, dir, db_clone)
}

#[tokio::test]
async fn test_list_templates_returns_ten_embedded_without_override() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/admin/templates").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    let items = json["items"].as_array().unwrap();
    assert_eq!(items.len(), 10);
    for item in items {
        assert_eq!(item["has_override"], false, "{item}");
        assert!(item["current_version"].is_null(), "{item}");
        assert!(item["name"].as_str().unwrap().ends_with(".html"));
    }
    assert!(items.iter().any(|i| i["name"] == "base.html"));
    assert!(items.iter().any(|i| i["name"] == "detail.html"));
}

#[tokio::test]
async fn test_get_template_detail_returns_embedded_source() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/admin/templates/home.html").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    assert_eq!(json["name"], "home.html");
    assert!(json["source"].as_str().unwrap().contains("site_name"));
    assert_eq!(json["source"], json["original_source"]);
    assert!(json["current_version"].is_null());
    assert_eq!(json["is_modified"], false);
}

#[tokio::test]
async fn test_unknown_template_name_is_404_everywhere() {
    let (server, _dir, _db) = create_test_server().await;

    server
        .get("/api/admin/templates/evil.html")
        .await
        .assert_status_not_found();
    server
        .put("/api/admin/templates/evil.html")
        .json(&serde_json::json!({ "source": "x" }))
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/preview")
        .json(&serde_json::json!({ "source": "x" }))
        .await
        .assert_status_not_found();
    server
        .get("/api/admin/templates/evil.html/versions")
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/reset")
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/versions/1/restore")
        .await
        .assert_status_not_found();
}

#[tokio::test]
async fn test_put_invalid_source_is_400_and_does_not_persist() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .put("/api/admin/templates/home.html")
        .json(&serde_json::json!({ "source": "{{ roto" }))
        .await;
    response.assert_status_bad_request();
    let json: serde_json::Value = response.json();
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("home.html"),
        "error inesperado: {json}"
    );

    // Sin nueva versión y detalle intacto (sigue el embebido).
    let versions = server.get("/api/admin/templates/home.html/versions").await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    assert_eq!(vjson["items"].as_array().unwrap().len(), 0);

    let detail = server.get("/api/admin/templates/home.html").await;
    detail.assert_status_ok();
    let djson: serde_json::Value = detail.json();
    assert!(djson["current_version"].is_null());
    assert_eq!(djson["is_modified"], false);
}

#[tokio::test]
async fn test_put_valid_source_publishes_and_applies_to_public_home() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .put("/api/admin/templates/home.html")
        .json(&serde_json::json!({ "source": "HOLA {{ site_name }}", "note": "v1" }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["version"], 1);
    assert_eq!(json["template_name"], "home.html");

    let detail = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["source"], "HOLA {{ site_name }}");
    assert_eq!(djson["current_version"], 1);
    assert_eq!(djson["is_modified"], true);

    // El render público usa el override sin reiniciar.
    let home = server.get("/").await;
    home.assert_status_ok();
    assert!(home.text().contains("HOLA Mi sitio Skribo"));
}

#[tokio::test]
async fn test_preview_renders_without_persisting() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "PREV {{ post.title }}" }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert!(json["html"].as_str().unwrap().contains("PREV"));
    assert!(json["html"].as_str().unwrap().contains("Título de ejemplo"));

    // Nada persistido y render público intacto.
    let versions = server
        .get("/api/admin/templates/detail.html/versions")
        .await;
    let vjson: serde_json::Value = versions.json();
    assert_eq!(vjson["items"].as_array().unwrap().len(), 0);

    let detail = server.get("/api/admin/templates/detail.html").await;
    let djson: serde_json::Value = detail.json();
    assert!(djson["current_version"].is_null());
}

#[tokio::test]
async fn test_preview_with_broken_source_is_validation_error_not_500() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "{% if %}roto" }))
        .await;
    response.assert_status_bad_request();
}

#[tokio::test]
async fn test_preview_with_real_slug_uses_real_content() {
    let (server, _dir, db) = create_test_server().await;

    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at) \
         VALUES ('post-real-1', 'hola-real', 'post', 'Titulo Real', 'Resumen', '# Hola', '<p>Real</p>', 'published', 'public', datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "REAL:{{ post.title }}", "slug": "hola-real" }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["html"], "REAL:Titulo Real");
}

#[tokio::test]
async fn test_versions_restore_and_reset_sequence() {
    let (server, _dir, _db) = create_test_server().await;

    for source in ["V1 {{ site_name }}", "V2 {{ site_name }}"] {
        server
            .put("/api/admin/templates/home.html")
            .json(&serde_json::json!({ "source": source }))
            .await
            .assert_status_ok();
    }

    // Restore v1 -> nueva versión 3 con el source de v1.
    let restored = server
        .post("/api/admin/templates/home.html/versions/1/restore")
        .await;
    restored.assert_status_ok();
    let rjson: serde_json::Value = restored.json();
    assert_eq!(rjson["version"], 3);
    assert_eq!(rjson["source"], "V1 {{ site_name }}");

    // Reset -> versión 4 con el embebido y nota «reset al original».
    let reset = server.post("/api/admin/templates/home.html/reset").await;
    reset.assert_status_ok();
    let reset_json: serde_json::Value = reset.json();
    assert_eq!(reset_json["version"], 4);
    assert_eq!(reset_json["note"], "reset al original");
    assert!(reset_json["source"].as_str().unwrap().contains("site_name"));

    let versions = server.get("/api/admin/templates/home.html/versions").await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    let items = vjson["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    let versions_desc: Vec<i64> = items
        .iter()
        .map(|i| i["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions_desc, vec![4, 3, 2, 1]);

    let detail = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["current_version"], 4);
    assert_eq!(djson["is_modified"], false);
    assert_eq!(djson["source"], djson["original_source"]);
}

#[tokio::test]
async fn test_restore_unknown_version_is_404() {
    let (server, _dir, _db) = create_test_server().await;

    server
        .post("/api/admin/templates/home.html/versions/99/restore")
        .await
        .assert_status_not_found();
}

#[tokio::test]
async fn test_unknown_name_restore_is_404() {
    let (server, _dir, _db) = create_test_server().await;

    server
        .post("/api/admin/templates/evil.html/versions/1/restore")
        .await
        .assert_status_not_found();
}

#[tokio::test]
async fn test_restore_invalid_historical_source_is_400_and_does_not_publish() {
    let (server, _dir, db) = create_test_server().await;

    // v1 válida publicada por API (queda vigente).
    let put = server
        .put("/api/admin/templates/detail.html")
        .json(&serde_json::json!({ "source": "V1 {{ post.title }}" }))
        .await;
    put.assert_status_ok();
    let put_json: serde_json::Value = put.json();
    assert_eq!(put_json["version"], 1);

    // Inyecta una versión v2 histórica CORRUPTA directamente en BD (sin pasar
    // por la API ni marcarla vigente). Simula un source histórico que no compila
    // contra el entorno candidato actual.
    sqlx::query(
        "INSERT INTO template_versions (template_name, version, source, note) \
         VALUES ('detail.html', 2, '{{ roto', 'corrupta')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Restaurar v2 debe fallar con 400 (validación previa) y NO publicar v3.
    let restore = server
        .post("/api/admin/templates/detail.html/versions/2/restore")
        .await;
    restore.assert_status_bad_request();
    let err: serde_json::Value = restore.json();
    let msg = err["error"].as_str().unwrap_or_default();
    assert!(msg.contains("detail.html"), "error inesperado: {err}");
    assert!(
        msg.contains("v2") || msg.to_lowercase().contains("compila"),
        "error inesperado: {err}"
    );

    // DB intacta: no se creó v3, siguen 2 versiones (v1 válida + v2 corrupta inyectada).
    let versions = server
        .get("/api/admin/templates/detail.html/versions")
        .await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    let items = vjson["items"].as_array().unwrap();
    assert_eq!(
        items.len(),
        2,
        "no debe publicarse una versión nueva: {vjson}"
    );
    let versions_desc: Vec<i64> = items
        .iter()
        .map(|i| i["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions_desc, vec![2, 1]);

    // Vigente intacto: sigue siendo v1.
    let detail = server.get("/api/admin/templates/detail.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["current_version"], 1);
    assert_eq!(djson["source"], "V1 {{ post.title }}");

    // Runtime intacto: el público sigue renderizando con v1 (no fallback embebido).
    // Usamos preview con slug real para observar el render efectivo de detail.html.
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at) \
         VALUES ('post-rt-1', 'hola-rt', 'post', 'Titulo RT', 'Resumen', '# Hola', '<p>RT</p>', 'published', 'public', datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    let preview = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "V1 {{ post.title }}", "slug": "hola-rt" }))
        .await;
    preview.assert_status_ok();
    let pjson: serde_json::Value = preview.json();
    assert_eq!(pjson["html"], "V1 Titulo RT");
}

#[tokio::test]
async fn test_preview_reflects_candidate_base_when_extending_template() {
    let (server, _dir, _db) = create_test_server().await;

    // Publica una base.html válida con un marcador. La validación usa el entorno
    // candidato completo (embebidos + overrides vigentes), así que es aceptada.
    let new_base = r#"<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><title>{{ full_title }}</title></head><body>BASE_MARKER{% block content %}{% endblock %}</body></html>"#;
    let put = server
        .put("/api/admin/templates/base.html")
        .json(&serde_json::json!({ "source": new_base }))
        .await;
    put.assert_status_ok();

    // Previsualizar detail.html (que extiende base.html) con su source original
    // debe reflejar el override vigente de base.html (entorno candidato completo).
    let detail_source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/templates/detail.html"
    ))
    .unwrap();
    let preview = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": detail_source }))
        .await;
    preview.assert_status_ok();
    let json: serde_json::Value = preview.json();
    let html = json["html"].as_str().unwrap_or_default();
    assert!(
        html.contains("BASE_MARKER"),
        "debe reflejar base vigente: {html}"
    );
    assert!(
        html.contains("Título de ejemplo"),
        "debe renderizar contenido: {html}"
    );
}
